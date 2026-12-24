//! Mappe del Tower Defense: percorso casuale, ostacoli, tema.
//!
//! Il percorso non è un cammino a caso corretto a posteriori: nasce su
//! una griglia di corsie a passo irregolare (2 o 3 celle), quindi due
//! tratti non consecutivi non sono mai adiacenti e fra loro resta sempre
//! almeno una cella per le torri. Fra molti candidati, tutti validi,
//! vince quello che dà la partita migliore: lungo quanto basta, con
//! curve, distribuito sulla mappa e con postazioni che coprono più tratti.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

pub const COLS: i32 = 18;
pub const ROWS: i32 = 10;
pub type Cell = (i32, i32);

/// Lunghezza scelta per il percorso della mappa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PathLength {
    Short,
    #[default]
    Medium,
    Long,
}

impl PathLength {
    pub const ALL: [PathLength; 3] = [PathLength::Short, PathLength::Medium, PathLength::Long];
    pub fn name(self) -> &'static str {
        match self {
            PathLength::Short => "Corto",
            PathLength::Medium => "Medio",
            PathLength::Long => "Lungo",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    Meadow,
    Desert,
    Snow,
    Volcano,
}

impl Theme {
    pub const ALL: [Theme; 4] = [Theme::Meadow, Theme::Desert, Theme::Snow, Theme::Volcano];
    pub fn name(self) -> &'static str {
        match self {
            Theme::Meadow => "Prateria",
            Theme::Desert => "Deserto",
            Theme::Snow => "Ghiacci",
            Theme::Volcano => "Vulcano",
        }
    }

    /// Regola del terreno mostrata nel menu e nel Bestiario.
    pub fn rule(self) -> &'static str {
        match self {
            Theme::Meadow => "+10% oro, torri vicine più forti",
            Theme::Desert => "Nemici +8% veloci; tempeste di sabbia riducono la gittata",
            Theme::Snow => "Nemici -10% veloci; tormente periodiche li rallentano",
            Theme::Volcano => "Torri +10% danno; geyser eruttano danneggiando i nemici",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tile {
    Free,
    Path,
    /// Albero o roccia, con la variante.
    Prop(u8),
    Water,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Map {
    pub seed: u64,
    pub theme: Theme,
    pub length: PathLength,
    /// Celle del percorso principale, dall'ingresso all'uscita.
    pub path: Vec<Cell>,
    tiles: Vec<Tile>,
    /// Linea percorsa dai nemici, con le curve arrotondate.
    pub line: Vec<(f32, f32)>,
    lengths: Vec<f32>,
    /// Bivio opzionale: parte da un secondo ingresso a sinistra e si
    /// ricongiunge al percorso principale all'indice `branch_join`.
    pub branch: Option<Vec<Cell>>,
    pub branch_join: Option<usize>,
    pub branch_line: Option<Vec<(f32, f32)>>,
    branch_lengths: Vec<f32>,
}

/// Raggio usato per giudicare quanto percorso copre una postazione.
const REACH: f32 = 2.6;

/// Coordinate di corsia: prima e ultima vicine ai bordi, passo 2 o 3.
fn lanes(rng: &mut Rng, size: i32, dense: bool) -> Vec<i32> {
    let step2 = if dense { 0.86 } else { 0.62 };
    loop {
        let mut at = rng.below(2) as i32;
        let mut lanes = vec![at];
        while at < size - 1 {
            at += if rng.unit() < step2 { 2 } else { 3 };
            if at < size {
                lanes.push(at);
            }
        }
        if *lanes.last().unwrap_or(&0) >= size - 2 {
            return lanes;
        }
    }
}

/// Cammino semplice casuale sui nodi `(colonna, riga)` delle corsie, da
/// sinistra a destra; `None` se si chiude in un vicolo cieco.
fn walk(rng: &mut Rng, cols: usize, rows: usize, wander_scale: f32) -> Option<Vec<(usize, usize)>> {
    let mut seen = vec![false; cols * rows];
    let mut at = (0usize, rng.below(rows));
    let mut nodes = vec![at];
    seen[at.1 * cols + at.0] = true;
    // Quanto il cammino preferisce serpeggiare invece di avanzare.
    let wander = rng.range(0.9, 2.2) * wander_scale;
    while at.0 != cols - 1 {
        let mut options: Vec<((usize, usize), f32)> = Vec::with_capacity(4);
        let (c, r) = at;
        if c + 1 < cols {
            options.push(((c + 1, r), 1.0));
        }
        if r > 0 {
            options.push(((c, r - 1), wander));
        }
        if r + 1 < rows {
            options.push(((c, r + 1), wander));
        }
        if c > 1 {
            options.push(((c - 1, r), 0.55 * wander));
        }
        options.retain(|((c, r), _)| !seen[r * cols + c]);
        let total: f32 = options.iter().map(|(_, w)| w).sum();
        let mut pick = rng.unit() * total;
        let next = options.iter().find_map(|(node, w)| {
            pick -= w;
            (pick <= 0.0).then_some(*node)
        });
        at = next.or(options.last().map(|(node, _)| *node))?;
        seen[at.1 * cols + at.0] = true;
        nodes.push(at);
    }
    Some(nodes)
}

fn expand(nodes: &[(usize, usize)], xs: &[i32], ys: &[i32]) -> Vec<Cell> {
    let mut path: Vec<Cell> = Vec::new();
    let mut go = |to: Cell| {
        let mut at = *path.last().unwrap_or(&(0, to.1));
        if path.is_empty() {
            path.push(at);
        }
        while at != to {
            at.0 += (to.0 - at.0).signum();
            at.1 += (to.1 - at.1).signum();
            path.push(at);
        }
    };
    for &(c, r) in nodes {
        go((xs[c], ys[r]));
    }
    let exit = nodes.last().map_or(0, |&(_, r)| ys[r]);
    go((COLS - 1, exit));
    path
}

pub fn turns(path: &[Cell]) -> usize {
    path.windows(3)
        .filter(|w| w[0].0 != w[2].0 && w[0].1 != w[2].1)
        .count()
}

fn longest_straight(path: &[Cell]) -> usize {
    let (mut best, mut run) = (1, 1);
    for w in path.windows(3) {
        run = if w[0].0 == w[2].0 || w[0].1 == w[2].1 {
            run + 1
        } else {
            1
        };
        best = best.max(run + 1);
    }
    best
}

/// Celle di percorso a tiro da `cell`.
fn coverage(path: &[Cell], cell: Cell) -> usize {
    path.iter()
        .filter(|p| {
            let (dx, dy) = ((p.0 - cell.0) as f32, (p.1 - cell.1) as f32);
            dx * dx + dy * dy <= REACH * REACH
        })
        .count()
}

fn free_cells(path: &[Cell]) -> impl Iterator<Item = Cell> + '_ {
    (0..ROWS)
        .flat_map(|r| (0..COLS).map(move |c| (c, r)))
        .filter(|cell| !path.contains(cell))
}

/// Postazioni forti: una torre lì copre almeno nove celle di percorso.
pub fn strong_spots(path: &[Cell]) -> usize {
    free_cells(path)
        .filter(|cell| coverage(path, *cell) >= 9)
        .count()
}

/// Requisiti minimi di una mappa giocabile, secondo la lunghezza scelta.
pub fn playable_for(path: &[Cell], length: PathLength) -> bool {
    let rows = path.iter().map(|c| c.1);
    let span = rows.clone().max().unwrap_or(0) - rows.min().unwrap_or(0);
    let (lo, hi, tlo, thi, straight, strong, min_span) = match length {
        PathLength::Short => (44, 56, 8, 18, 9, 14, 6),
        PathLength::Medium => (44, 76, 8, 22, 11, 14, 6),
        PathLength::Long => (72, 112, 12, 36, 12, 12, 7),
    };
    (lo..=hi).contains(&path.len())
        && (tlo..=thi).contains(&turns(path))
        && longest_straight(path) <= straight
        && span >= min_span
        && strong_spots(path) >= strong
}

/// Requisiti minimi della lunghezza media (usati anche dai test).
#[cfg(test)]
pub fn playable(path: &[Cell]) -> bool {
    playable_for(path, PathLength::Medium)
}

fn score(path: &[Cell], target: f32, bends_target: f32) -> f32 {
    let length = -((path.len() as f32 - target) / 6.0).powi(2);
    let strong = strong_spots(path).min(40) as f32 * 0.12;
    let bends = -(turns(path) as f32 - bends_target).abs() * 0.18;
    let straight = -(longest_straight(path) as f32 - 6.0).max(0.0) * 0.5;
    // Percorso presente in tutti i sei settori della mappa.
    let mut sectors = [0usize; 6];
    for (c, r) in path {
        sectors[(c / 6 + 3 * (r / 5)) as usize] += 1;
    }
    let spread = sectors.iter().min().copied().unwrap_or(0).min(6) as f32 * 0.55;
    // Il percorso torna vicino a sé stesso in momenti diversi: è ciò che
    // rende preziosa una postazione.
    length + strong + bends + straight + spread
}

fn best_path(rng: &mut Rng, length: PathLength) -> Vec<Cell> {
    let (lo, hi, bends) = match length {
        PathLength::Short => (46.0, 54.0, 12.0),
        PathLength::Medium => (50.0, 66.0, 14.0),
        PathLength::Long => (82.0, 102.0, 22.0),
    };
    let target = rng.range(lo, hi);
    let mut best: Option<(f32, Vec<Cell>)> = None;
    let mut found = 0;
    // I candidati costano microsecondi; il limite serve solo a non girare
    // all'infinito se i requisiti cambiassero.
    let dense = length == PathLength::Long;
    let wander_scale = if dense { 2.2 } else { 1.0 };
    for _ in 0..20_000 {
        let (xs, ys) = (lanes(rng, COLS, dense), lanes(rng, ROWS, dense));
        let Some(nodes) = walk(rng, xs.len(), ys.len(), wander_scale) else {
            continue;
        };
        let path = expand(&nodes, &xs, &ys);
        if !playable_for(&path, length) {
            continue;
        }
        let value = score(&path, target, bends) + rng.range(0.0, 1.5);
        if best.as_ref().is_none_or(|(old, _)| value > *old) {
            best = Some((value, path));
        }
        found += 1;
        if found >= 40 {
            break;
        }
    }
    best.map_or_else(|| serpentine_for(length), |(_, path)| path)
}

/// Riserva fissa, mai vista finché i test sui semi restano verdi.
fn serpentine() -> Vec<Cell> {
    let xs = [1, 4, 7, 10, 13, 16];
    let nodes: Vec<(usize, usize)> = (0..6)
        .flat_map(|c| {
            if c % 2 == 0 {
                [(c, 0), (c, 1)]
            } else {
                [(c, 1), (c, 0)]
            }
        })
        .collect();
    expand(&nodes, &xs, &[1, 8])
}

fn serpentine_for(length: PathLength) -> Vec<Cell> {
    match length {
        PathLength::Medium => serpentine(),
        PathLength::Short => {
            let xs = [1, 4, 7, 10, 13, 16];
            let nodes: Vec<(usize, usize)> = (0..6)
                .flat_map(|c| {
                    if c % 2 == 0 {
                        [(c, 0), (c, 1)]
                    } else {
                        [(c, 1), (c, 0)]
                    }
                })
                .collect();
            expand(&nodes, &xs, &[1, 7])
        }
        PathLength::Long => {
            let xs = [0, 2, 4, 6, 8, 10, 12, 14, 16];
            let ys = [0, 2, 4, 6, 8];
            let nodes: Vec<(usize, usize)> = (0..xs.len())
                .flat_map(|c| {
                    if c % 2 == 0 {
                        (0..ys.len()).map(move |r| (c, r)).collect::<Vec<_>>()
                    } else {
                        (0..ys.len()).rev().map(move |r| (c, r)).collect::<Vec<_>>()
                    }
                })
                .collect();
            expand(&nodes, &xs, &ys)
        }
    }
}

fn find_route(
    rng: &mut Rng,
    start: Cell,
    target: Cell,
    blocked: &std::collections::HashSet<Cell>,
) -> Option<Vec<Cell>> {
    use std::collections::VecDeque;
    let idx = |c: Cell| (c.1 * COLS + c.0) as usize;
    let mut prev = vec![None::<Cell>; (COLS * ROWS) as usize];
    let mut seen = vec![false; (COLS * ROWS) as usize];
    if (0..COLS).contains(&start.0)
        && (0..ROWS).contains(&start.1)
        && (0..COLS).contains(&target.0)
        && (0..ROWS).contains(&target.1)
    {
        seen[idx(start)] = true;
    } else {
        return None;
    }
    let mut q = VecDeque::from([start]);
    while let Some(at) = q.pop_front() {
        if at == target {
            let mut route = vec![target];
            let mut cur = target;
            while cur != start {
                cur = prev[idx(cur)]?;
                route.push(cur);
            }
            route.reverse();
            return Some(route);
        }
        let mut dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        rng.shuffle(&mut dirs);
        for (dx, dy) in dirs {
            let next = (at.0 + dx, at.1 + dy);
            if !(0..COLS).contains(&next.0) || !(0..ROWS).contains(&next.1) {
                continue;
            }
            let i = idx(next);
            if seen[i] || (blocked.contains(&next) && next != target) {
                continue;
            }
            seen[i] = true;
            prev[i] = Some(at);
            q.push_back(next);
        }
    }
    None
}

fn make_branch(rng: &mut Rng, path: &[Cell]) -> Option<(Vec<Cell>, usize)> {
    use std::collections::HashSet;
    // Il bivio non ruba le postazioni forti del percorso principale.
    let blocked: HashSet<Cell> = (0..ROWS)
        .flat_map(|r| (0..COLS).map(move |c| (c, r)))
        .filter(|cell| path.contains(cell) || coverage(path, *cell) >= 7)
        .collect();
    let mut starts: Vec<Cell> = (0..ROWS)
        .map(|r| (0, r))
        .filter(|c| !blocked.contains(c))
        .collect();
    rng.shuffle(&mut starts);
    let mut joins: Vec<usize> = (path.len() / 2..path.len().saturating_sub(4)).collect();
    rng.shuffle(&mut joins);
    for start in starts.into_iter().take(5) {
        for &join in joins.iter().take(12) {
            let Some(route) = find_route(rng, start, path[join], &blocked) else {
                continue;
            };
            // Un bivio troppo corto non è una vera strada alternativa.
            if route.len() < 10 {
                continue;
            }
            return Some((route, join));
        }
    }
    None
}

fn line_from_cells(path: &[Cell]) -> (Vec<(f32, f32)>, Vec<f32>) {
    let line = round_corners(path);
    let mut lengths = vec![0.0];
    for w in line.windows(2) {
        let step = ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt();
        lengths.push(lengths[lengths.len() - 1] + step);
    }
    (line, lengths)
}

impl Map {
    /// Mappa di lunghezza media, per menu e test esistenti.
    pub fn generate(seed: u64, theme: Theme) -> Self {
        Self::generate_with(seed, theme, PathLength::Medium)
    }

    pub fn generate_with(seed: u64, theme: Theme, length: PathLength) -> Self {
        let mut rng = Rng::new(seed);
        let mut path = best_path(&mut rng, length);
        if rng.unit() < 0.5 {
            for cell in &mut path {
                cell.1 = ROWS - 1 - cell.1;
            }
        }
        let branch_made = if rng.unit() < 0.72 {
            make_branch(&mut rng, &path)
        } else {
            None
        };
        let (branch, branch_join, branch_line, branch_lengths) = match branch_made {
            Some((route, join)) => {
                let mut full = route[..route.len().saturating_sub(1)].to_vec();
                full.extend_from_slice(&path[join..]);
                let (line, lengths) = line_from_cells(&full);
                (Some(route), Some(join), Some(line), lengths)
            }
            None => (None, None, None, Vec::new()),
        };
        let mut tiles = furnish(&mut rng, &path);
        if let Some(route) = &branch {
            for cell in route {
                if let Some(tile) = tiles.get_mut((cell.1 * COLS + cell.0) as usize)
                    && *tile != Tile::Path
                {
                    *tile = Tile::Path;
                }
            }
        }
        let (line, lengths) = line_from_cells(&path);
        Self {
            seed,
            theme,
            length,
            path,
            tiles,
            line,
            lengths,
            branch,
            branch_join,
            branch_line,
            branch_lengths,
        }
    }

    pub fn has_branch(&self) -> bool {
        self.branch.is_some()
    }

    pub fn route_length(&self, route: bool) -> f32 {
        if route {
            self.branch_lengths
                .last()
                .copied()
                .unwrap_or_else(|| self.length())
        } else {
            self.length()
        }
    }

    /// Come `at`, ma segue il bivio quando `route` è vero.
    pub fn at_route(&self, route: bool, s: f32) -> ((f32, f32), f32) {
        let (line, lengths) = if route {
            match (&self.branch_line, self.branch_lengths.is_empty()) {
                (Some(line), false) => (line, &self.branch_lengths),
                _ => (&self.line, &self.lengths),
            }
        } else {
            (&self.line, &self.lengths)
        };
        let i = lengths
            .partition_point(|&l| l <= s)
            .clamp(1, line.len().saturating_sub(1));
        if line.len() < 2 {
            return ((0.0, 0.0), 0.0);
        }
        let (a, b) = (line[i - 1], line[i]);
        let span = (lengths[i] - lengths[i - 1]).max(1e-6);
        let t = (s - lengths[i - 1]) / span;
        (
            (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t),
            (b.1 - a.1).atan2(b.0 - a.0),
        )
    }

    pub fn tile(&self, cell: Cell) -> Option<Tile> {
        let (c, r) = cell;
        ((0..COLS).contains(&c) && (0..ROWS).contains(&r))
            .then(|| self.tiles[(r * COLS + c) as usize])
    }

    pub fn length(&self) -> f32 {
        self.lengths.last().copied().unwrap_or(0.0)
    }

    /// Posizione e direzione a distanza `s` dall'ingresso.
    #[allow(dead_code)]
    pub fn at(&self, s: f32) -> ((f32, f32), f32) {
        let i = self
            .lengths
            .partition_point(|&l| l <= s)
            .clamp(1, self.line.len() - 1);
        let (a, b) = (self.line[i - 1], self.line[i]);
        let span = (self.lengths[i] - self.lengths[i - 1]).max(1e-6);
        let t = (s - self.lengths[i - 1]) / span;
        (
            (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t),
            (b.1 - a.1).atan2(b.0 - a.0),
        )
    }
}

/// Linea dei nemici in unità di cella (il centro della cella `(0,0)` è
/// `(0.5, 0.5)`): comincia fuori mappa e gira le curve ad arco.
fn round_corners(path: &[Cell]) -> Vec<(f32, f32)> {
    let center = |c: &Cell| (c.0 as f32 + 0.5, c.1 as f32 + 0.5);
    let mut points = vec![(-0.9, path[0].1 as f32 + 0.5)];
    points.extend(path.iter().map(center));
    points.push((COLS as f32 + 0.05, path[path.len() - 1].1 as f32 + 0.5));
    let mut line = vec![points[0]];
    for w in points.windows(3) {
        let straight = (w[0].0 - w[2].0).abs() < 0.01 || (w[0].1 - w[2].1).abs() < 0.01;
        if straight {
            line.push(w[1]);
            continue;
        }
        let half = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let (start, end) = (half(w[0], w[1]), half(w[1], w[2]));
        for step in 0..=8 {
            let t = step as f32 / 8.0;
            let u = 1.0 - t;
            line.push((
                u * u * start.0 + 2.0 * u * t * w[1].0 + t * t * end.0,
                u * u * start.1 + 2.0 * u * t * w[1].1 + t * t * end.1,
            ));
        }
    }
    line.push(points[points.len() - 1]);
    line.dedup_by(|a, b| (a.0 - b.0).abs() + (a.1 - b.1).abs() < 1e-4);
    line
}

/// Ostacoli e laghetti: solo dove una torre servirebbe poco, così non
/// rubano mai le postazioni buone.
fn furnish(rng: &mut Rng, path: &[Cell]) -> Vec<Tile> {
    let mut tiles = vec![Tile::Free; (COLS * ROWS) as usize];
    let index = |(c, r): Cell| (r * COLS + c) as usize;
    for cell in path {
        tiles[index(*cell)] = Tile::Path;
    }
    let mut poor: Vec<Cell> = free_cells(path)
        .filter(|cell| coverage(path, *cell) <= 6)
        .collect();
    rng.shuffle(&mut poor);
    // Laghetti: coppie o terzetti di celle povere vicine, lontane dalla
    // strada.
    let far = |(c, r): Cell| {
        !path
            .iter()
            .any(|p| (p.0 - c).abs() <= 1 && (p.1 - r).abs() <= 1)
    };
    let ponds: Vec<Cell> = poor.iter().copied().filter(|c| far(*c)).collect();
    if let Some(&(c, r)) = ponds.first() {
        for cell in [(c, r), (c + 1, r), (c, r + 1), (c + 1, r + 1), (c - 1, r)] {
            if ponds.contains(&cell) {
                tiles[index(cell)] = Tile::Water;
            }
        }
    }
    let count = 6 + rng.below(8);
    for cell in poor.into_iter().take(count + 4) {
        if tiles[index(cell)] == Tile::Free && rng.unit() < 0.8 {
            tiles[index(cell)] = Tile::Prop(rng.below(6) as u8);
        }
    }
    tiles
}

#[cfg(test)]
mod tests {
    use super::*;

    fn maps() -> impl Iterator<Item = Map> {
        (0..400).map(|seed| Map::generate(seed, Theme::Meadow))
    }

    #[test]
    fn the_path_is_connected_and_crosses_the_map() {
        for map in maps() {
            let path = &map.path;
            assert_eq!(path[0].0, 0, "seme {}", map.seed);
            assert_eq!(path[path.len() - 1].0, COLS - 1, "seme {}", map.seed);
            for w in path.windows(2) {
                let step = (w[0].0 - w[1].0).abs() + (w[0].1 - w[1].1).abs();
                assert_eq!(step, 1, "seme {}: salto {w:?}", map.seed);
            }
            assert!(path.iter().all(|c| map.tile(*c) == Some(Tile::Path)));
        }
    }

    /// Mai incroci né corsie affiancate: due celle vicine sulla mappa
    /// sono vicine anche lungo il percorso.
    #[test]
    fn maps_often_have_a_branch() {
        let mut count = 0;
        for map in maps() {
            if let (Some(branch), Some(join)) = (&map.branch, map.branch_join) {
                count += 1;
                assert_eq!(branch[0].0, 0, "seme {}", map.seed);
                assert_eq!(branch[branch.len() - 1], map.path[join]);
                assert!(branch.len() >= 10);
                assert!(map.branch_line.is_some());
                assert!(map.route_length(true) > 5.0);
                let _ = map.at_route(true, 1.0);
            }
        }
        eprintln!("bivi: {count}/400");
        assert!(count >= 80, "troppi pochi bivi: {count}");
    }

    #[test]
    fn lanes_never_cross_or_touch() {
        for map in maps() {
            for (i, a) in map.path.iter().enumerate() {
                for b in map.path.iter().skip(i + 2) {
                    let near = (a.0 - b.0).abs() + (a.1 - b.1).abs();
                    assert!(near >= 2, "seme {}: {a:?} tocca {b:?}", map.seed);
                }
            }
        }
    }

    #[test]
    fn every_seed_gives_a_playable_map() {
        let mut shapes = std::collections::HashSet::new();
        for map in maps() {
            assert!(playable(&map.path), "seme {}", map.seed);
            assert_ne!(map.path, serpentine(), "seme {}: riserva", map.seed);
            // Le postazioni forti restano tutte libere.
            let free = free_cells(&map.path)
                .filter(|c| coverage(&map.path, *c) >= 9)
                .filter(|c| map.tile(*c) == Some(Tile::Free))
                .count();
            assert!(free >= 14, "seme {}: {free} postazioni", map.seed);
            shapes.insert(map.path);
        }
        assert!(shapes.len() >= 395, "mappe ripetute: {}", shapes.len());
    }

    #[test]
    fn the_walked_line_follows_the_path() {
        for map in maps().take(50) {
            let mut s = 0.0;
            while s < map.length() {
                let ((x, y), _) = map.at(s);
                let cell = (x.floor() as i32, y.floor() as i32);
                let inside = (0..COLS).contains(&cell.0);
                assert!(!inside || map.path.contains(&cell), "seme {}", map.seed);
                s += 0.1;
            }
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_map() {
        let (a, b) = (Map::generate(7, Theme::Snow), Map::generate(7, Theme::Snow));
        assert_eq!(a.path, b.path);
        assert_eq!(a.tiles, b.tiles);
        for length in PathLength::ALL {
            let (a, b) = (
                Map::generate_with(7, Theme::Snow, length),
                Map::generate_with(7, Theme::Snow, length),
            );
            assert_eq!(a.path, b.path, "{length:?}");
            assert_eq!(a.tiles, b.tiles, "{length:?}");
        }
    }

    #[test]
    fn length_choices_give_playable_maps_and_long_is_longer() {
        for length in PathLength::ALL {
            let maps: Vec<Map> = (0..60)
                .map(|seed| Map::generate_with(seed, Theme::Meadow, length))
                .collect();
            for map in &maps {
                assert!(
                    playable_for(&map.path, length),
                    "{length:?} seme {}: {} celle, {} curve",
                    map.seed,
                    map.path.len(),
                    turns(&map.path)
                );
            }
            let average = maps.iter().map(|m| m.path.len() as f32).sum::<f32>() / maps.len() as f32;
            eprintln!("{length:?}: media {average:.1}");
            if length == PathLength::Long {
                assert!(average > 80.0, "media lunga troppo corta: {average}");
            }
        }
        let medium = (0..60)
            .map(|s| Map::generate(s, Theme::Meadow).path.len())
            .sum::<usize>() as f32
            / 60.0;
        let long = (0..60)
            .map(|s| {
                Map::generate_with(s, Theme::Meadow, PathLength::Long)
                    .path
                    .len()
            })
            .sum::<usize>() as f32
            / 60.0;
        assert!(long > medium + 8.0, "media {medium:.1}, lunga {long:.1}");
        for length in PathLength::ALL {
            let fallback = serpentine_for(length);
            assert!(
                playable_for(&fallback, length),
                "riserva {length:?}: {} celle, {} curve, {} postazioni",
                fallback.len(),
                turns(&fallback),
                strong_spots(&fallback)
            );
        }
    }
}
