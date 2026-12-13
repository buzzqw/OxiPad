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
    /// Punti per pagina (indice 0 = pagina 1), in ordine di lettura.
    pages: Vec<Vec<Point>>,
    /// Prima occorrenza di ogni riga: tag → riga → (pagina 1-based, h, v).
    first: HashMap<u32, BTreeMap<u32, (u32, i32, i32)>>,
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
                b'}' => page = 0,
                b'x' | b'k' | b'g' | b'$' => {
                    if let Some(point) = parse_point(rest) {
                        index.add_point(page, point, false);
                    }
                }
                b'(' | b'h' | b'[' | b'v' => {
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
        self.inputs.insert(tag, normalize(&path));
    }

    fn add_point(&mut self, page: u32, point: Point, is_box: bool) {
        if page == 0 || point.line == 0 {
            return;
        }
        let firsts = if is_box {
            &mut self.first_box
        } else {
            &mut self.first
        };
        firsts
            .entry(point.tag)
            .or_default()
            .entry(point.line)
            .or_insert((page, point.h, point.v));
        if is_box {
            return;
        }
        let points = &mut self.pages[page as usize - 1];
        // Un punto per tratto: stessa riga sorgente sulla stessa riga visiva.
        if points.last().is_some_and(|last| {
            last.tag == point.tag && last.line == point.line && last.v == point.v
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
        let canonical = std::fs::canonicalize(source).ok();
        if let Some((tag, _)) = self.inputs.iter().find(|(_, input)| {
            **input == wanted
                || canonical.as_ref().is_some_and(|canonical| {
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
        let lookup = |map: &HashMap<u32, BTreeMap<u32, (u32, i32, i32)>>| {
            let lines = map.get(&tag)?;
            lines
                .get(&line)
                .or_else(|| lines.range(line..).next().map(|(_, hit)| hit))
                .or_else(|| lines.range(..line).next_back().map(|(_, hit)| hit))
                .copied()
        };
        let exact = |map: &HashMap<u32, BTreeMap<u32, (u32, i32, i32)>>| {
            map.get(&tag).and_then(|lines| lines.get(&line)).copied()
        };
        let (page, h, v) = exact(&self.first)
            .or_else(|| exact(&self.first_box))
            .or_else(|| lookup(&self.first))
            .or_else(|| lookup(&self.first_box))?;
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
        // La linea di base sta sotto il testo: si preferisce la prima riga
        // visiva la cui base è sotto il punto, entro un'interlinea.
        let row = points.iter().map(|point| point.v).min_by_key(|&row| {
            let below = i64::from(row) - i64::from(v);
            if below >= 0 { below } else { -below * 2 }
        })?;
        let best = points
            .iter()
            .filter(|point| point.v == row)
            .filter(|point| point.h <= h)
            .max_by_key(|point| point.h)
            .or_else(|| {
                points
                    .iter()
                    .filter(|point| point.v == row)
                    .min_by_key(|point| point.h)
            })?;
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
    let h = parse_int(position.next()?)?;
    let v = parse_int(position.next()?)?;
    Some(Point {
        tag: u32::try_from(tag).ok()?,
        line: u32::try_from(line).ok()?,
        h: i32::try_from(h).ok()?,
        v: i32::try_from(v).ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Estratto nel formato di pdfTeX: due pagine, un file incluso.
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
[1,12:4736286,4736286:25510464,41484288,0\n\
(1,14:4736286,5980000:25510464,655360,0\n\
x1,13:4736286,5980000\n\
g1,13:6000000,5980000\n\
k1,14:9000000,5980000:65536\n\
g1,14:9500000,5980000\n\
)\n\
(1,16:4736286,7000000:25510464,655360,0\n\
g1,16:4736286,7000000\n\
)\n\
]\n\
}1\n\
!120\n\
{2\n\
[1,20:4736286,4736286:25510464,41484288,0\n\
(2,3:4736286,5980000:25510464,655360,0\n\
x2,3:4736286,5980000\n\
g2,4:7000000,5980000\n\
)\n\
h1,21:4736286,9000000:1000000,500000,0\n\
]\n\
}2\n\
Postamble:\n\
Count:20\n";

    fn index() -> SyncIndex {
        SyncIndex::parse(SAMPLE.as_bytes(), Path::new("/lavoro")).unwrap()
    }

    #[test]
    fn forward_finds_the_page_and_baseline_of_a_line() {
        let index = index();
        let hit = index.forward(Path::new("/lavoro/main.tex"), 13).unwrap();
        assert_eq!(hit.page, 1);
        assert!((hit.x - 4_736_286.0 / SP_PER_BP as f32).abs() < 0.01);
        assert!((hit.y - 5_980_000.0 / SP_PER_BP as f32).abs() < 0.01);
        let included = index
            .forward(Path::new("/lavoro/capitoli/intro.tex"), 4)
            .unwrap();
        assert_eq!(included.page, 2);
        // Riga senza glifi: si usa il box (h), poi la riga successiva.
        assert_eq!(
            index
                .forward(Path::new("/lavoro/main.tex"), 21)
                .unwrap()
                .page,
            2
        );
        assert_eq!(
            index
                .forward(Path::new("/lavoro/main.tex"), 15)
                .unwrap()
                .page,
            1
        );
        assert!(index.forward(Path::new("/altrove/x.tex"), 1).is_none());
    }

    #[test]
    fn backward_picks_the_run_under_the_click() {
        let index = index();
        let bp = |sp: f64| (sp / SP_PER_BP) as f32;
        // Sulla prima riga visiva, dopo il kern della riga 14.
        let (file, line) = index.backward(1, bp(9_600_000.0), bp(5_900_000.0)).unwrap();
        assert_eq!((file, line), (PathBuf::from("/lavoro/main.tex"), 14));
        // Inizio della stessa riga visiva: riga 13.
        let (_, line) = index.backward(1, bp(5_000_000.0), bp(5_900_000.0)).unwrap();
        assert_eq!(line, 13);
        // Seconda riga visiva.
        let (_, line) = index.backward(1, bp(5_000_000.0), bp(6_900_000.0)).unwrap();
        assert_eq!(line, 16);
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
        // x+g della riga 13 sulla stessa riga visiva diventano un punto solo.
        assert_eq!(index.stored_points(), 5);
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
