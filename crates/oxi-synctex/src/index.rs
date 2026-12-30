//! Lettore nativo dei file `.synctex(.gz)`: niente processo `synctex`
//! per ogni salto (che rileggeva e decomprimeva tutto il file a ogni
//! richiesta) e funziona anche senza TeX Live (Tectonic, installazioni
//! minime).
//!
//! L'indice è compatto: per ogni pagina si tengono solo i punti in cui
//! cambia la coppia (riga sorgente, riga visiva), e per il salto in avanti
//! solo la prima occorrenza di ogni riga sorgente.

use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Read};
use std::path::{Component, Path, PathBuf};

/// Scaled point per big point (65536 * 72.27 / 72).
const SP_PER_BP: f64 = 65_781.76;

/// Limiti per non esaurire memoria su file malformati.
const MAX_PAGES: usize = 100_000;
const MAX_RECORDS: usize = 2_000_000;
const MAX_BOXES: usize = 2_000_000;
const MAX_LINE_BYTES: usize = 8 * 1024 * 1024;
const MAX_DECOMPRESSED_BYTES: u64 = 256 * 1024 * 1024;

/// Record letto dal file, con l'estensione del suo box (se ne ha una).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Record {
    tag: u32,
    line: u32,
    h: i32,
    v: i32,
    extent: Extent,
}

/// Rettangolo di un box: verticale (v - altezza, v + profondità) e
/// orizzontale. Un clic dentro il box sceglie quella riga visiva; nelle
/// pagine a più colonne conta anche l'orizzontale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Extent {
    top: i32,
    bottom: i32,
    left: i32,
    right: i32,
}

/// Punto conservato: 20 byte, il box sta una volta sola in [`Page::boxes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Point {
    /// Tag del file nei 31 bit alti; bit basso: punto «debole», cioè con la
    /// stessa riga del box che lo contiene. In pdfTeX/XeTeX/LuaTeX ogni riga
    /// visiva comincia con un record che porta la riga di *fine* paragrafo,
    /// non quella del testo: si usa solo se non c'è altro.
    tag_weak: u32,
    line: u32,
    h: i32,
    v: i32,
    extent: u32,
}

impl Point {
    fn tag(&self) -> u32 {
        self.tag_weak >> 1
    }

    fn weak(&self) -> bool {
        self.tag_weak & 1 == 1
    }
}

#[derive(Debug, Default)]
struct Page {
    /// Punti in ordine di lettura.
    points: Vec<Point>,
    boxes: Vec<Extent>,
}

impl Page {
    /// Box del punto, allargato fino a comprenderlo.
    fn extent(&self, point: &Point) -> Extent {
        let outer = self.boxes[point.extent as usize];
        Extent {
            top: outer.top.min(point.v),
            bottom: outer.bottom.max(point.v),
            left: outer.left.min(point.h),
            right: outer.right.max(point.h),
        }
    }
}

/// Prima occorrenza di ogni riga: tag → riga → (pagina 1-based, h, v).
#[derive(Debug, Default)]
struct FirstSpots {
    lines: HashMap<u32, BTreeMap<u32, (u32, i32, i32)>>,
    /// Ultima coppia (tag, riga) vista: i record consecutivi la ripetono
    /// quasi sempre e si risparmiano due ricerche per record.
    last: Option<(u32, u32)>,
}

impl FirstSpots {
    fn add(&mut self, tag: u32, line: u32, spot: (u32, i32, i32)) {
        if self.last == Some((tag, line)) {
            return;
        }
        self.last = Some((tag, line));
        self.lines
            .entry(tag)
            .or_default()
            .entry(line)
            .or_insert(spot);
    }
}

/// Posizione nel PDF: pagina 1-based e coordinate in punti PDF
/// dall'angolo in alto a sinistra (come l'uscita di `synctex view`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdfSpot {
    pub page: usize,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Default)]
pub struct SyncIndex {
    inputs: HashMap<u32, PathBuf>,
    /// File del progetto (sotto la cartella del synctex): nei clic hanno la
    /// precedenza su quelli della distribuzione TeX (pgf, classi...).
    local: std::collections::HashSet<u32>,
    /// Pagine (indice 0 = pagina 1).
    pages: Vec<Page>,
    /// Righe con del testo.
    first: FirstSpots,
    /// Righe che compaiono solo come fine paragrafo (riga vuota, `\item`
    /// successivo): prima occorrenza, come `synctex view`.
    weak: FirstSpots,
    /// Come `first`, dai soli box: usata quando una riga non ha glifi.
    first_box: FirstSpots,
    unit: f64,
    magnification: f64,
    x_offset: f64,
    y_offset: f64,
}

impl SyncIndex {
    /// Legge un file `.synctex` o `.synctex.gz`.
    pub fn load(path: &Path) -> std::io::Result<Self> {
        let file = std::fs::File::open(path)?;
        let gz = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("gz"));
        let base = path.parent().unwrap_or(Path::new("."));
        if gz {
            Self::parse(flate2::read::GzDecoder::new(file), base)
        } else {
            Self::parse(file, base)
        }
    }

    /// Analizza il contenuto; i percorsi relativi di `Input:` si
    /// risolvono rispetto a `base` (la cartella del file synctex).
    pub fn parse(reader: impl Read, base: &Path) -> std::io::Result<Self> {
        let mut index = Self {
            unit: 1.0,
            magnification: 1000.0,
            ..Self::default()
        };
        let mut reader =
            BufReader::with_capacity(256 * 1024, reader.take(MAX_DECOMPRESSED_BYTES + 1));
        // Riga spezzata fra due letture; le altre si leggono sul posto.
        let mut carry: Vec<u8> = Vec::new();
        let mut carry_overflow = false;
        let mut total: u64 = 0;
        let mut parser = Parser::default();
        loop {
            let buffer = reader.fill_buf()?;
            if buffer.is_empty() {
                break;
            }
            total = total.saturating_add(buffer.len() as u64);
            if total > MAX_DECOMPRESSED_BYTES {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "file synctex troppo grande",
                ));
            }
            let read = buffer.len();
            let mut rest = buffer;
            while let Some(end) = memchr::memchr(b'\n', rest) {
                let line = &rest[..end];
                if carry_overflow {
                    // Riga troppo lunga già scartata: si aspetta il newline.
                    carry.clear();
                    carry_overflow = false;
                } else if carry.is_empty() {
                    if line.len() <= MAX_LINE_BYTES {
                        index.read_line(line, base, &mut parser);
                    }
                } else if carry.len().saturating_add(line.len()) <= MAX_LINE_BYTES {
                    carry.extend_from_slice(line);
                    index.read_line(&carry, base, &mut parser);
                    carry.clear();
                } else {
                    // Oltre il limite: si scarta la riga intera.
                    carry.clear();
                }
                rest = &rest[end + 1..];
            }
            if !rest.is_empty() && !carry_overflow {
                let room = MAX_LINE_BYTES.saturating_sub(carry.len());
                if rest.len() <= room {
                    carry.extend_from_slice(rest);
                } else {
                    // Riga senza newline oltre il limite: scartata.
                    carry.clear();
                    carry_overflow = true;
                }
            }
            reader.consume(read);
        }
        if !carry.is_empty() && !carry_overflow {
            index.read_line(&carry, base, &mut parser);
        }
        for page in &mut index.pages {
            page.points.shrink_to_fit();
            page.boxes.shrink_to_fit();
        }
        Ok(index)
    }

    fn read_line(&mut self, raw: &[u8], base: &Path, parser: &mut Parser) {
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        let Some((&kind, rest)) = raw.split_first() else {
            return;
        };
        match kind {
            b'{' => {
                let page = parse_int(rest).unwrap_or(0);
                if (1..=MAX_PAGES as i64).contains(&page) {
                    parser.page = page as u32;
                    if parser.page as usize > self.pages.len() {
                        self.pages.resize_with(parser.page as usize, Page::default);
                    }
                } else {
                    // Pagina fuori limite: i record successivi si scartano.
                    parser.page = 0;
                }
            }
            b'}' => {
                parser.page = 0;
                parser.boxes.clear();
                parser.page_line = None;
            }
            b'x' | b'k' | b'g' | b'$' => {
                if let Some(record) = parser.take_record(rest) {
                    let place = (record.tag, record.line);
                    let outer = parser.boxes.last_mut();
                    let weak = outer.as_ref().is_some_and(|outer| {
                        place == (outer.record.tag, outer.record.line)
                            || parser.page_line == Some(place)
                    });
                    self.add_point(parser.page, record, weak, outer);
                }
            }
            b'(' | b'[' => {
                if let Some(record) = parser.take_record(rest) {
                    if kind == b'[' && parser.boxes.is_empty() {
                        parser.page_line = Some((record.tag, record.line));
                    }
                    if parser.boxes.len() < MAX_BOXES {
                        parser.boxes.push(OpenBox {
                            record,
                            stored: None,
                        });
                    }
                    self.add_box(parser.page, record);
                }
            }
            b')' | b']' => {
                parser.boxes.pop();
            }
            b'h' | b'v' => {
                if let Some(record) = parser.take_record(rest) {
                    self.add_box(parser.page, record);
                }
            }
            b'I' => {
                if let Some(spec) = raw.strip_prefix(b"Input:") {
                    self.add_input(spec, base);
                }
            }
            b'U' => {
                if let Some(value) = raw.strip_prefix(b"Unit:") {
                    self.unit = parse_float(value).unwrap_or(1.0);
                }
            }
            b'M' => {
                if let Some(value) = raw.strip_prefix(b"Magnification:") {
                    self.magnification = parse_float(value).unwrap_or(1000.0);
                }
            }
            b'X' => {
                if let Some(value) = raw.strip_prefix(b"X Offset:") {
                    self.x_offset = parse_float(value).unwrap_or(0.0);
                }
            }
            b'Y' => {
                if let Some(value) = raw.strip_prefix(b"Y Offset:") {
                    self.y_offset = parse_float(value).unwrap_or(0.0);
                }
            }
            _ => {}
        }
    }

    fn add_input(&mut self, spec: &[u8], base: &Path) {
        let spec = String::from_utf8_lossy(spec);
        let Some((tag, path)) = spec.split_once(':') else {
            return;
        };
        let Ok(tag) = tag.trim().parse::<u32>() else {
            return;
        };
        let path = PathBuf::from(path.trim());
        let path = if path.is_absolute() {
            path
        } else {
            base.join(path)
        };
        let path = normalize(&path);
        if path.starts_with(normalize(base)) {
            self.local.insert(tag);
        }
        self.inputs.insert(tag, path);
    }

    fn add_box(&mut self, page: u32, record: Record) {
        if page != 0 && record.line != 0 {
            self.first_box
                .add(record.tag, record.line, (page, record.h, record.v));
        }
    }

    fn add_point(&mut self, page: u32, record: Record, weak: bool, outer: Option<&mut OpenBox>) {
        if page == 0 || record.line == 0 {
            return;
        }
        let spots = if weak {
            &mut self.weak
        } else {
            &mut self.first
        };
        spots.add(record.tag, record.line, (page, record.h, record.v));
        let page = &mut self.pages[page as usize - 1];
        let tag_weak = record.tag << 1 | u32::from(weak);
        // Un punto per tratto: stessa riga sorgente sulla stessa riga visiva.
        if page.points.last().is_some_and(|last| {
            last.tag_weak == tag_weak && last.line == record.line && last.v == record.v
        }) {
            return;
        }
        let mut store = |extent: Extent| -> Option<u32> {
            if page.boxes.len() >= MAX_BOXES {
                return None;
            }
            page.boxes.push(extent);
            Some(page.boxes.len() as u32 - 1)
        };
        let extent = match outer {
            Some(outer) => match outer.stored {
                Some(stored) => stored,
                None => {
                    let Some(stored) = store(outer.record.extent) else {
                        return;
                    };
                    outer.stored = Some(stored);
                    stored
                }
            },
            None => {
                let Some(stored) = store(record.extent) else {
                    return;
                };
                stored
            }
        };
        page.points.push(Point {
            tag_weak,
            line: record.line,
            h: record.h,
            v: record.v,
            extent,
        });
    }

    fn sp_to_bp(&self, value: i32, offset: f64) -> f32 {
        ((f64::from(value) * self.unit + offset) * self.magnification / 1000.0 / SP_PER_BP) as f32
    }

    fn bp_to_sp(&self, value: f32, offset: f64) -> i32 {
        let sp = f64::from(value) * SP_PER_BP * 1000.0 / self.magnification;
        ((sp - offset) / self.unit.max(f64::MIN_POSITIVE)).round() as i32
    }

    /// Tag del file sorgente: percorso uguale dopo la normalizzazione,
    /// altrimenti stesso nome se unico.
    fn tag_for(&self, source: &Path) -> Option<u32> {
        let wanted = normalize(source);
        // Prima il confronto puro su tutti gli input; `canonicalize` (una
        // syscall per input) solo se nessuno coincide.
        if let Some((tag, _)) = self.inputs.iter().find(|(_, input)| **input == wanted) {
            return Some(*tag);
        }
        let canonical = std::fs::canonicalize(source).ok();
        if let Some((tag, _)) = self.inputs.iter().find(|(_, input)| {
            canonical.as_ref().is_some_and(|canonical| {
                std::fs::canonicalize(input).ok().as_ref() == Some(canonical)
            })
        }) {
            return Some(*tag);
        }
        let name = source.file_name()?;
        let mut same_name = self
            .inputs
            .iter()
            .filter(|(_, input)| input.file_name() == Some(name));
        let (tag, _) = same_name.next()?;
        same_name.next().is_none().then_some(*tag)
    }

    /// Sorgente → PDF. Se la riga non ha nulla nel PDF (vuota, commento)
    /// usa la prima riga successiva che c'è, poi la precedente.
    pub fn forward(&self, source: &Path, line: usize) -> Option<PdfSpot> {
        let tag = self.tag_for(source)?;
        let line = u32::try_from(line).ok()?;
        let maps = [&self.first, &self.weak, &self.first_box];
        // Riga esatta: testo, poi fine paragrafo, poi box.
        let exact = maps.iter().find_map(|map| {
            map.lines
                .get(&tag)
                .and_then(|lines| lines.get(&line))
                .copied()
        });
        // Altrimenti la riga più vicina che ha qualcosa nel PDF, di
        // qualunque tipo: il contenuto di un ambiente (multicols, tabelle)
        // è spesso attribuito solo alla riga che lo chiude.
        let nearest = |following: bool| {
            maps.iter()
                .filter_map(|map| {
                    let lines = map.lines.get(&tag)?;
                    if following {
                        lines.range(line..).next()
                    } else {
                        lines.range(..line).next_back()
                    }
                    .map(|(&found, &hit)| (found, hit))
                })
                // A parità di riga vince la prima mappa (testo).
                .reduce(|best, next| {
                    let closer = if following {
                        next.0 < best.0
                    } else {
                        next.0 > best.0
                    };
                    if closer { next } else { best }
                })
                .map(|(_, hit)| hit)
        };
        let (page, h, v) = exact.or_else(|| nearest(true)).or_else(|| nearest(false))?;
        Some(PdfSpot {
            page: page as usize,
            x: self.sp_to_bp(h, self.x_offset),
            y: self.sp_to_bp(v, self.y_offset),
        })
    }

    /// PDF → sorgente: pagina 1-based, punto in punti PDF dall'alto a
    /// sinistra. Sceglie la riga visiva più vicina in verticale e, su di
    /// essa, l'ultimo tratto che inizia prima del punto.
    pub fn backward(&self, page: usize, x: f32, y: f32) -> Option<(PathBuf, usize)> {
        let page = self.pages.get(page.checked_sub(1)?)?;
        let points = &page.points;
        let h = self.bp_to_sp(x, self.x_offset);
        let v = self.bp_to_sp(y, self.y_offset);
        // Prima i file del progetto, se la pagina ne ha.
        let local = points.iter().any(|point| self.local.contains(&point.tag()));
        let candidates = || {
            points
                .iter()
                .filter(move |point| !local || self.local.contains(&point.tag()))
        };
        // Riga visiva (box) che contiene il punto, altrimenti la più vicina:
        // distanza dai bordi in verticale e in orizzontale (colonne).
        let outside = |low: i32, high: i32, at: i32| {
            if at < low {
                i64::from(low) - i64::from(at)
            } else if at > high {
                i64::from(at) - i64::from(high)
            } else {
                0
            }
        };
        let chosen = candidates().min_by_key(|point| {
            let area = page.extent(point);
            (
                outside(area.top, area.bottom, v) + outside(area.left, area.right, h),
                i64::from(point.v).abs_diff(i64::from(v)),
            )
        })?;
        let row = page.extent(chosen);
        let same_box = |point: &&Point| {
            let area = page.extent(point);
            point.v == chosen.v && area.left == row.left && area.right == row.right
        };
        // Sulla riga visiva contano i record del testo; quelli «deboli»
        // (riga di fine paragrafo) solo se la riga non ha altro.
        let strong = candidates().filter(same_box).any(|point| !point.weak());
        let on_row = || {
            candidates()
                .filter(same_box)
                .filter(move |point| !strong || !point.weak())
        };
        let best = on_row()
            .filter(|point| point.h <= h)
            .max_by_key(|point| point.h)
            .or_else(|| on_row().min_by_key(|point| point.h))?;
        let file = self.inputs.get(&best.tag())?.clone();
        Some((file, best.line as usize))
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub fn stored_points(&self) -> usize {
        self.pages.iter().map(|page| page.points.len()).sum()
    }
}

/// Stato della lettura fra una riga e l'altra.
#[derive(Debug, Default)]
struct Parser {
    page: u32,
    /// Box aperti, per riconoscere i record «deboli».
    boxes: Vec<OpenBox>,
    /// Riga del box esterno della pagina (dove è scattata la composizione):
    /// LuaTeX la assegna anche a crenature e glifi di paragrafi di altre
    /// righe.
    page_line: Option<(u32, u32)>,
    /// Record letti finora, per fermarsi sui file abnormi.
    records: usize,
}

impl Parser {
    /// Record entro il limite; oltre si scarta il resto del file.
    fn take_record(&mut self, rest: &[u8]) -> Option<Record> {
        if self.records >= MAX_RECORDS {
            return None;
        }
        let record = parse_record(rest)?;
        self.records += 1;
        Some(record)
    }
}

#[derive(Debug)]
struct OpenBox {
    record: Record,
    /// Posizione in [`Page::boxes`], dal primo punto che contiene.
    stored: Option<u32>,
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    let mut depth = 0usize;
    let mut absolute = false;
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if depth > 0 {
                    out.pop();
                    depth -= 1;
                } else if !absolute {
                    // Relativo: i `..` in eccesso restano in testa.
                    out.push("..");
                }
                // Assoluto: `..` sopra la radice si ignora.
            }
            Component::Prefix(_) | Component::RootDir => {
                absolute = true;
                depth = 0;
                out.push(component);
            }
            Component::Normal(_) => {
                out.push(component);
                depth += 1;
            }
        }
    }
    out
}

fn parse_int(bytes: &[u8]) -> Option<i64> {
    std::str::from_utf8(bytes).ok()?.trim().parse().ok()
}

fn parse_float(bytes: &[u8]) -> Option<f64> {
    let text = std::str::from_utf8(bytes).ok()?.trim();
    // `X Offset:0` o con unità esplicita come `0.0pt` nelle versioni vecchie.
    let number = text.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    number.parse().ok()
}

/// Intero a inizio `bytes` e ciò che lo segue; `None` se non ce n'è uno.
fn take_int(bytes: &[u8]) -> Option<(i64, &[u8])> {
    let (negative, digits) = match bytes.first()? {
        b'-' => (true, &bytes[1..]),
        b'+' => (false, &bytes[1..]),
        _ => (false, bytes),
    };
    let mut value = 0i64;
    let mut len = 0usize;
    while let Some(digit) = digits.get(len).filter(|byte| byte.is_ascii_digit()) {
        value = value
            .checked_mul(10)?
            .checked_add(i64::from(digit - b'0'))?;
        len += 1;
    }
    (len > 0).then(|| (if negative { -value } else { value }, &digits[len..]))
}

/// `tag,line[,column]:h,v[:W,H,D]`.
fn parse_record(rest: &[u8]) -> Option<Record> {
    let (tag, rest) = take_int(rest)?;
    let (line, rest) = take_int(rest.strip_prefix(b",")?)?;
    // Colonna facoltativa: non serve.
    let rest = match rest.first()? {
        b':' => &rest[1..],
        b',' => &rest[memchr::memchr(b':', rest)? + 1..],
        _ => return None,
    };
    let (h, rest) = take_int(rest)?;
    let (v, rest) = take_int(rest.strip_prefix(b",")?)?;
    let (h, v) = (i32::try_from(h).ok()?, i32::try_from(v).ok()?);
    // Box: larghezza, altezza, profondità.
    let mut size = [0i32; 3];
    if let Some(mut rest) = rest.strip_prefix(b":") {
        for slot in &mut size {
            let Some((value, after)) = take_int(rest) else {
                break;
            };
            *slot = i32::try_from(value.max(0)).unwrap_or(0);
            match after.strip_prefix(b",") {
                Some(next) => rest = next,
                None => break,
            }
        }
    }
    Some(Record {
        // Un bit del punto conservato serve ad altro.
        tag: u32::try_from(tag)
            .ok()
            .filter(|tag| *tag <= u32::MAX >> 1)?,
        line: u32::try_from(line).ok()?,
        h,
        v,
        extent: Extent {
            top: v.saturating_sub(size[1]),
            bottom: v.saturating_add(size[2]),
            left: h,
            right: h.saturating_add(size[0]),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Estratto nel formato reale di pdfTeX (verificato su TeX Live 2026):
    /// ogni riga visiva comincia con un `x` che porta la riga di *fine*
    /// paragrafo (15, 17), come il box che la contiene; il box esterno della
    /// pagina ha la riga dove è scattata la composizione (40).
    const SAMPLE: &str = "SyncTeX Version:1\n\
Input:1:/lavoro/./main.tex\n\
Input:2:/lavoro/capitoli/intro.tex\n\
Output:pdf\n\
Magnification:1000\n\
Unit:1\n\
X Offset:0\n\
Y Offset:0\n\
Content:\n\
!300\n\
{1\n\
[1,40:4736286,4736286:25510464,41484288,0\n\
(1,15:4736286,5980000:25510464,498346,139537\n\
x1,15:4736286,5980000\n\
x1,13:5300000,5980000\n\
g1,13:6000000,5980000\n\
k1,40:6500000,5980000:-20000\n\
k1,14:9000000,5980000:65536\n\
g1,14:9500000,5980000\n\
)\n\
(1,15:4736286,7000000:25510464,498346,139537\n\
x1,15:4736286,7000000\n\
g1,14:5200000,7000000\n\
k1,15:20000000,7000000:500000\n\
g1,15:20000000,7000000\n\
)\n\
(1,17:4736286,8000000:25510464,498346,139537\n\
x1,17:4736286,8000000\n\
g1,16:5200000,8000000\n\
)\n\
]\n\
}1\n\
!120\n\
{2\n\
[1,40:4736286,4736286:25510464,41484288,0\n\
(2,5:4736286,5980000:25510464,498346,139537\n\
x2,5:4736286,5980000\n\
x2,3:5000000,5980000\n\
g2,4:7000000,5980000\n\
)\n\
h1,21:4736286,9000000:1000000,500000,0\n\
]\n\
}2\n\
Postamble:\n\
Count:30\n";

    fn index() -> SyncIndex {
        SyncIndex::parse(SAMPLE.as_bytes(), Path::new("/lavoro")).unwrap()
    }

    #[test]
    fn forward_finds_the_page_and_baseline_of_a_line() {
        let index = index();
        let main = Path::new("/lavoro/main.tex");
        let hit = index.forward(main, 13).unwrap();
        assert_eq!(hit.page, 1);
        assert!((hit.x - 5_300_000.0 / SP_PER_BP as f32).abs() < 0.01);
        assert!((hit.y - 5_980_000.0 / SP_PER_BP as f32).abs() < 0.01);
        // Il testo della riga 14 comincia sulla prima riga visiva.
        assert!((index.forward(main, 14).unwrap().y - 5_980_000.0 / SP_PER_BP as f32).abs() < 0.01);
        // Riga vuota di fine paragrafo: dove il paragrafo comincia.
        assert_eq!(index.forward(main, 15).unwrap().page, 1);
        let included = index
            .forward(Path::new("/lavoro/capitoli/intro.tex"), 4)
            .unwrap();
        assert_eq!(included.page, 2);
        // Riga senza glifi: si usa il box, altrimenti la riga successiva
        // più vicina che ha qualcosa nel PDF (come `synctex view`).
        assert_eq!(index.forward(main, 21).unwrap().page, 2);
        assert_eq!(index.forward(main, 18).unwrap().page, 2);
        assert!(index.forward(Path::new("/altrove/x.tex"), 1).is_none());
    }

    #[test]
    fn backward_picks_the_run_under_the_click() {
        let index = index();
        let bp = |sp: f64| (sp / SP_PER_BP) as f32;
        let main = PathBuf::from("/lavoro/main.tex");
        // Prima riga visiva, dopo il kern della riga 14.
        assert_eq!(
            index.backward(1, bp(9_600_000.0), bp(5_900_000.0)),
            Some((main.clone(), 14))
        );
        // Inizio della riga visiva: il testo (13), non la fine paragrafo
        // (15) né la riga della composizione di pagina (40).
        assert_eq!(
            index.backward(1, bp(4_800_000.0), bp(5_900_000.0)),
            Some((main.clone(), 13))
        );
        assert_eq!(
            index.backward(1, bp(6_600_000.0), bp(5_900_000.0)),
            Some((main.clone(), 13))
        );
        // Seconda e terza riga visiva.
        assert_eq!(
            index.backward(1, bp(6_000_000.0), bp(6_950_000.0)),
            Some((main.clone(), 14))
        );
        assert_eq!(
            index.backward(1, bp(6_000_000.0), bp(8_050_000.0)),
            Some((main, 16))
        );
        let (file, line) = index.backward(2, bp(8_000_000.0), bp(5_900_000.0)).unwrap();
        assert_eq!(
            (file, line),
            (PathBuf::from("/lavoro/capitoli/intro.tex"), 4)
        );
        assert!(index.backward(3, 1.0, 1.0).is_none());
    }

    #[test]
    fn compressed_files_and_compact_storage() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("oxi-synctex-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("main.synctex.gz");
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(SAMPLE.as_bytes()).unwrap();
        std::fs::write(&path, encoder.finish().unwrap()).unwrap();
        let index = SyncIndex::load(&path).unwrap();
        assert_eq!(index.page_count(), 2);
        // Un punto per tratto (riga sorgente su riga visiva), non per record.
        assert_eq!(index.stored_points(), 12);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn relative_inputs_resolve_against_the_synctex_folder() {
        let text = "Input:1:./sub/../main.tex\nContent:\n{1\nx1,2:10,20\n}1\n";
        let index = SyncIndex::parse(text.as_bytes(), Path::new("/a/b")).unwrap();
        assert_eq!(
            index.forward(Path::new("/a/b/main.tex"), 2).unwrap().page,
            1
        );
    }

    #[test]
    fn absurd_page_numbers_are_ignored() {
        let text = "{4294967295\nx1,2:10,20\n}4294967295\n";
        let index = SyncIndex::parse(text.as_bytes(), Path::new("/lavoro")).unwrap();
        assert_eq!(index.page_count(), 0);
        assert_eq!(index.stored_points(), 0);
    }

    #[test]
    fn overlong_lines_without_newline_are_discarded() {
        let mut data = vec![b'x'; MAX_LINE_BYTES + 64];
        data.push(b'\n');
        data.extend_from_slice(b"Content:\n{1\nx1,2:10,20\n}1\n");
        let index = SyncIndex::parse(data.as_slice(), Path::new("/lavoro")).unwrap();
        assert_eq!(index.page_count(), 1);
        assert_eq!(index.stored_points(), 1);
    }

    #[test]
    fn total_decompressed_size_is_limited() {
        use std::io::Read as _;
        let reader = std::io::repeat(b'a').take(MAX_DECOMPRESSED_BYTES + 1);
        let err = SyncIndex::parse(reader, Path::new("/lavoro")).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    }

    #[test]
    fn normalize_does_not_escape_above_root() {
        assert_eq!(normalize(Path::new("/a/b/../c")), PathBuf::from("/a/c"));
        assert_eq!(normalize(Path::new("/a/../../../b")), PathBuf::from("/b"));
        assert_eq!(normalize(Path::new("../../a")), PathBuf::from("../../a"));
        assert_eq!(normalize(Path::new("./a/./b")), PathBuf::from("a/b"));
    }

    #[test]
    fn normal_file_is_still_parsed() {
        let index = index();
        assert_eq!(index.page_count(), 2);
        assert_eq!(index.stored_points(), 12);
    }
}
