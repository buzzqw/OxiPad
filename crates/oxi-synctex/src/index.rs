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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Point {
    tag: u32,
    line: u32,
    h: i32,
    v: i32,
    /// Stessa riga del box che lo contiene: in pdfTeX/XeTeX/LuaTeX ogni
    /// riga visiva comincia con un record che porta la riga di *fine*
    /// paragrafo, non quella del testo. Si usa solo se non c'è altro.
    weak: bool,
    /// Estensione verticale del box che lo contiene (v - altezza,
    /// v + profondità): un clic dentro il box sceglie questa riga visiva.
    top: i32,
    bottom: i32,
    /// Estensione orizzontale dello stesso box: nelle pagine a più colonne
    /// la riga visiva si sceglie anche in orizzontale.
    left: i32,
    right: i32,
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
    /// Punti per pagina (indice 0 = pagina 1), in ordine di lettura.
    pages: Vec<Vec<Point>>,
    /// Prima occorrenza di ogni riga: tag → riga → (pagina 1-based, h, v).
    first: HashMap<u32, BTreeMap<u32, (u32, i32, i32)>>,
    /// Righe che compaiono solo come fine paragrafo (riga vuota, `\item`
    /// successivo): prima occorrenza, come `synctex view`.
    weak: HashMap<u32, BTreeMap<u32, (u32, i32, i32)>>,
    /// Come `first`, dai soli box: usata quando una riga non ha glifi.
    first_box: HashMap<u32, BTreeMap<u32, (u32, i32, i32)>>,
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
        let mut reader = BufReader::with_capacity(256 * 1024, reader);
        let mut line = Vec::new();
        let mut page: u32 = 0;
        // Righe dei box aperti, per riconoscere i record «deboli».
        let mut boxes: Vec<Point> = Vec::new();
        // Riga del box esterno della pagina (dove è scattata la
        // composizione): LuaTeX la assegna anche a crenature e glifi di
        // paragrafi di altre righe.
        let mut page_line: Option<(u32, u32)> = None;
        while {
            line.clear();
            reader.read_until(b'\n', &mut line)? > 0
        } {
            let raw = line.strip_suffix(b"\n").unwrap_or(&line);
            let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
            let Some((&kind, rest)) = raw.split_first() else {
                continue;
            };
            match kind {
                b'{' => {
                    page = parse_int(rest).unwrap_or(0).max(0) as u32;
                    if page as usize > index.pages.len() {
                        index.pages.resize_with(page as usize, Vec::new);
                    }
                }
                b'}' => {
                    page = 0;
                    boxes.clear();
                    page_line = None;
                }
                b'x' | b'k' | b'g' | b'$' => {
                    if let Some(mut point) = parse_point(rest) {
                        if let Some(outer) = boxes.last() {
                            point.weak = (outer.tag == point.tag && outer.line == point.line)
                                || page_line == Some((point.tag, point.line));
                            point.top = outer.top.min(point.v);
                            point.bottom = outer.bottom.max(point.v);
                            point.left = outer.left.min(point.h);
                            point.right = outer.right.max(point.h);
                        }
                        index.add_point(page, point, false);
                    }
                }
                b'(' | b'[' => {
                    if let Some(point) = parse_point(rest) {
                        if kind == b'[' && boxes.is_empty() {
                            page_line = Some((point.tag, point.line));
                        }
                        boxes.push(point);
                        index.add_point(page, point, true);
                    }
                }
                b')' | b']' => {
                    boxes.pop();
                }
                b'h' | b'v' => {
                    if let Some(point) = parse_point(rest) {
                        index.add_point(page, point, true);
                    }
                }
                b'I' => {
                    if let Some(spec) = raw.strip_prefix(b"Input:") {
                        index.add_input(spec, base);
                    }
                }
                b'U' => {
                    if let Some(value) = raw.strip_prefix(b"Unit:") {
                        index.unit = parse_float(value).unwrap_or(1.0);
                    }
                }
                b'M' => {
                    if let Some(value) = raw.strip_prefix(b"Magnification:") {
                        index.magnification = parse_float(value).unwrap_or(1000.0);
                    }
                }
                b'X' => {
                    if let Some(value) = raw.strip_prefix(b"X Offset:") {
                        index.x_offset = parse_float(value).unwrap_or(0.0);
                    }
                }
                b'Y' => {
                    if let Some(value) = raw.strip_prefix(b"Y Offset:") {
                        index.y_offset = parse_float(value).unwrap_or(0.0);
                    }
                }
                _ => {}
            }
        }
        Ok(index)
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

    fn add_point(&mut self, page: u32, point: Point, is_box: bool) {
        if page == 0 || point.line == 0 {
            return;
        }
        let spot = (page, point.h, point.v);
        if is_box {
            self.first_box
                .entry(point.tag)
                .or_default()
                .entry(point.line)
                .or_insert(spot);
            return;
        }
        if point.weak {
            self.weak
                .entry(point.tag)
                .or_default()
                .entry(point.line)
                .or_insert(spot);
        } else {
            self.first
                .entry(point.tag)
                .or_default()
                .entry(point.line)
                .or_insert(spot);
        }
        let points = &mut self.pages[page as usize - 1];
        // Un punto per tratto: stessa riga sorgente sulla stessa riga visiva.
        if points.last().is_some_and(|last| {
            last.tag == point.tag
                && last.line == point.line
                && last.v == point.v
                && last.weak == point.weak
        }) {
            return;
        }
        points.push(point);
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
        let exact = maps
            .iter()
            .find_map(|map| map.get(&tag).and_then(|lines| lines.get(&line)).copied());
        // Altrimenti la riga più vicina che ha qualcosa nel PDF, di
        // qualunque tipo: il contenuto di un ambiente (multicols, tabelle)
        // è spesso attribuito solo alla riga che lo chiude.
        let nearest = |following: bool| {
            maps.iter()
                .filter_map(|map| {
                    let lines = map.get(&tag)?;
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
        let points = self.pages.get(page.checked_sub(1)?)?;
        let h = self.bp_to_sp(x, self.x_offset);
        let v = self.bp_to_sp(y, self.y_offset);
        // Prima i file del progetto, se la pagina ne ha.
        let local = points.iter().any(|point| self.local.contains(&point.tag));
        let candidates = || {
            points
                .iter()
                .filter(move |point| !local || self.local.contains(&point.tag))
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
            (
                outside(point.top, point.bottom, v) + outside(point.left, point.right, h),
                i64::from(point.v).abs_diff(i64::from(v)),
            )
        })?;
        let same_box = |point: &&Point| {
            point.v == chosen.v && point.left == chosen.left && point.right == chosen.right
        };
        // Sulla riga visiva contano i record del testo; quelli «deboli»
        // (riga di fine paragrafo) solo se la riga non ha altro.
        let strong = candidates().filter(same_box).any(|point| !point.weak);
        let on_row = || {
            candidates()
                .filter(same_box)
                .filter(move |point| !strong || !point.weak)
        };
        let best = on_row()
            .filter(|point| point.h <= h)
            .max_by_key(|point| point.h)
            .or_else(|| on_row().min_by_key(|point| point.h))?;
        let file = self.inputs.get(&best.tag)?.clone();
        Some((file, best.line as usize))
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub fn stored_points(&self) -> usize {
        self.pages.iter().map(Vec::len).sum()
    }
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other),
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

/// `tag,line[,column]:h,v[:W,H,D]`.
fn parse_point(rest: &[u8]) -> Option<Point> {
    let mut parts = rest.split(|&b| b == b':');
    let mut place = parts.next()?.split(|&b| b == b',');
    let tag = parse_int(place.next()?)?;
    let line = parse_int(place.next()?)?;
    let mut position = parts.next()?.split(|&b| b == b',');
    let h = i32::try_from(parse_int(position.next()?)?).ok()?;
    let v = i32::try_from(parse_int(position.next()?)?).ok()?;
    // Box: larghezza, altezza, profondità.
    let (mut top, mut bottom, mut right) = (v, v, h);
    if let Some(size) = parts.next() {
        let mut size = size.split(|&b| b == b',');
        let width = size.next().and_then(parse_int).unwrap_or(0).max(0);
        right = h.saturating_add(i32::try_from(width).unwrap_or(0));
        let height = size.next().and_then(parse_int).unwrap_or(0).max(0);
        let depth = size.next().and_then(parse_int).unwrap_or(0).max(0);
        top = v.saturating_sub(i32::try_from(height).unwrap_or(0));
        bottom = v.saturating_add(i32::try_from(depth).unwrap_or(0));
    }
    Some(Point {
        tag: u32::try_from(tag).ok()?,
        line: u32::try_from(line).ok()?,
        h,
        v,
        weak: false,
        top,
        bottom,
        left: h,
        right,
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
}
