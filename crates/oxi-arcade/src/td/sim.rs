//! Regole del Tower Defense, senza grafica: passo fisso, riproducibile
//! dal seme. La vista legge lo stato e consuma gli eventi in `fx`.

use super::map::{Cell, Map, PathLength, Theme, Tile};
use crate::rng::Rng;

pub const STEP: f32 = 1.0 / 60.0;
/// Ondate da superare per vincere; poi si continua a oltranza.
pub const WAVES: u32 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TowerKind {
    Ballista,
    Cannon,
    Frost,
    Storm,
    Arcane,
    Dragon,
    Support,
    Alchemist,
}

/// Statistiche effettive di una torre, combinate da tutte le sue vie.
#[derive(Debug, Clone, Copy)]
pub struct Stats {
    pub damage: f32,
    pub period: f32,
    pub range: f32,
    pub splash: f32,
    pub pierce: f32,
    pub burn: f32,
    pub burn_time: f32,
    pub poison: f32,
    pub poison_time: f32,
    pub jumps: u8,
    pub stun: f32,
    pub cone: f32,
    pub slow: f32,
    pub aura_damage: f32,
    pub aura_rate: f32,
    pub hits_air: bool,
}

/// Una delle tre vie di potenziamento di una torre (due gradi l'una).
#[derive(Debug, Clone, Copy)]
pub struct PathDef {
    pub name: &'static str,
    pub about: &'static str,
    /// Costo del primo e del secondo grado.
    pub costs: [u32; 2],
}

pub const PATHS: usize = 3;
pub const PATH_RANKS: u8 = 2;

const fn path(name: &'static str, about: &'static str, first: u32, second: u32) -> PathDef {
    PathDef {
        name,
        about,
        costs: [first, second],
    }
}

impl TowerKind {
    pub const ALL: [TowerKind; 8] = [
        TowerKind::Ballista,
        TowerKind::Cannon,
        TowerKind::Frost,
        TowerKind::Storm,
        TowerKind::Arcane,
        TowerKind::Dragon,
        TowerKind::Support,
        TowerKind::Alchemist,
    ];

    pub fn name(self) -> &'static str {
        match self {
            TowerKind::Ballista => "Balista",
            TowerKind::Cannon => "Cannone",
            TowerKind::Frost => "Cristallo di gelo",
            TowerKind::Storm => "Torre della tempesta",
            TowerKind::Arcane => "Obelisco arcano",
            TowerKind::Dragon => "Braciere del drago",
            TowerKind::Support => "Stendardo",
            TowerKind::Alchemist => "Alchimista",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            TowerKind::Ballista => "Dardi rapidi, colpisce anche chi vola",
            TowerKind::Cannon => "Esplosioni ad area, solo a terra",
            TowerKind::Frost => "Rallenta tutti i nemici vicini",
            TowerKind::Storm => "Fulmini che saltano da un nemico all'altro",
            TowerKind::Arcane => "Lunga gittata, ignora le corazze",
            TowerKind::Dragon => "Fiammate che incendiano i gruppi",
            TowerKind::Support => "Aura che potenzia le torri vicine",
            TowerKind::Alchemist => "Fiale velenose che ignorano le corazze",
        }
    }

    pub fn is_support(self) -> bool {
        matches!(self, TowerKind::Support)
    }

    pub fn base_cost(self) -> u32 {
        match self {
            TowerKind::Ballista => 70,
            TowerKind::Cannon => 110,
            TowerKind::Frost => 90,
            TowerKind::Storm => 140,
            TowerKind::Arcane => 160,
            TowerKind::Dragon => 130,
            TowerKind::Support => 110,
            TowerKind::Alchemist => 120,
        }
    }

    /// Le tre vie di miglioramento, ispirate a Bloons TD 6: si possono
    /// combinare fra loro, ma una sola via può arrivare al grado 2.
    pub fn paths(self) -> [PathDef; PATHS] {
        match self {
            TowerKind::Ballista => [
                path("A ripetizione", "Cadenza di tiro altissima", 55, 95),
                path(
                    "Perforante",
                    "Dardi lunghi che ignorano la corazza",
                    60,
                    110,
                ),
                path("Balestra lunga", "Più gittata e danno pesante", 55, 100),
            ],
            TowerKind::Cannon => [
                path("Bombardamento", "Esplosioni molto più ampie", 85, 150),
                path("Incendiaria", "Le esplosioni incendiano i nemici", 80, 140),
                path(
                    "Flak",
                    "Colpisce anche i volanti e aumenta il danno",
                    90,
                    160,
                ),
            ],
            TowerKind::Frost => [
                path("Bufera", "Rallentamento più forte e ampio", 70, 120),
                path(
                    "Prigione",
                    "Gela i nemici fermandoli per un attimo",
                    80,
                    130,
                ),
                path("Lama glaciale", "Più danno e raggio d'azione", 65, 110),
            ],
            TowerKind::Storm => [
                path("Catena", "Salti più numerosi tra i nemici", 95, 170),
                path("Fulmine pesante", "Danno alto e stordimento", 100, 180),
                path(
                    "Sovraccarico",
                    "Ricarica più rapida e ignora la corazza",
                    90,
                    160,
                ),
            ],
            TowerKind::Arcane => [
                path("Obelisco", "Danno singolo e gittata enormi", 110, 210),
                path("Nova", "Esplosione arcana ad area", 120, 220),
                path("Flusso arcano", "Ricarica molto più rapida", 105, 190),
            ],
            TowerKind::Dragon => [
                path("Fiamma lunga", "Cono di fuoco più lungo e ampio", 100, 180),
                path("Incendio", "Bruciatura più forte e lunga", 95, 170),
                path("Fiamma azzurra", "Più danno per lingua di fuoco", 90, 160),
            ],
            TowerKind::Support => [
                path("Baluardo", "Aura di danno più potente", 75, 130),
                path("Celerità", "Aura che accelera la ricarica", 75, 130),
                path(
                    "Risonanza",
                    "Aura più ampia e leggermente più forte",
                    70,
                    120,
                ),
            ],
            TowerKind::Alchemist => [
                path("Tossina", "Veleno concentrato su un bersaglio", 85, 150),
                path("Nube", "Veleno ad area su più nemici", 85, 150),
                path(
                    "Acido",
                    "Danno diretto maggiore e ignora la corazza",
                    90,
                    160,
                ),
            ],
        }
    }

    pub fn base_stats(self) -> Stats {
        let s = |damage,
                 period,
                 range,
                 splash,
                 pierce,
                 burn,
                 burn_time,
                 poison,
                 poison_time,
                 jumps,
                 stun,
                 cone,
                 slow,
                 aura_damage,
                 aura_rate,
                 hits_air| Stats {
            damage,
            period,
            range,
            splash,
            pierce,
            burn,
            burn_time,
            poison,
            poison_time,
            jumps,
            stun,
            cone,
            slow,
            aura_damage,
            aura_rate,
            hits_air,
        };
        match self {
            TowerKind::Ballista => s(
                15.0, 0.55, 2.8, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0, 0.0, 0.0, 0.0, 0.0, 0.0, true,
            ),
            TowerKind::Cannon => s(
                30.0, 1.50, 2.6, 0.95, 0.0, 0.0, 0.0, 0.0, 0.0, 0, 0.0, 0.0, 0.0, 0.0, 0.0, false,
            ),
            TowerKind::Frost => s(
                6.0, 1.0, 1.9, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0, 0.0, 0.0, 0.35, 0.0, 0.0, true,
            ),
            TowerKind::Storm => s(
                24.0, 1.10, 2.3, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 4, 0.0, 0.0, 0.0, 0.0, 0.0, true,
            ),
            TowerKind::Arcane => s(
                80.0, 2.20, 4.2, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0, 0.0, 0.0, 0.0, 0.0, 0.0, true,
            ),
            TowerKind::Dragon => s(
                5.0, 0.125, 1.9, 0.0, 0.6, 8.0, 2.0, 0.0, 0.0, 0, 0.0, 0.5, 0.0, 0.0, 0.0, true,
            ),
            TowerKind::Support => s(
                0.0, 1.0, 2.6, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0, 0.0, 0.0, 0.0, 0.15, 0.0, true,
            ),
            TowerKind::Alchemist => s(
                8.0, 0.90, 3.0, 0.0, 1.0, 0.0, 0.0, 12.0, 4.0, 0, 0.0, 0.0, 0.0, 0.0, 0.0, true,
            ),
        }
    }

    /// Statistiche combinate dei gradi acquistati nelle tre vie.
    pub fn stats(self, paths: [u8; PATHS]) -> Stats {
        let r = paths.map(|v| v.min(PATH_RANKS) as usize);
        let mut s = self.base_stats();
        match self {
            TowerKind::Ballista => {
                s.period *= [1.0, 0.65, 0.38][r[0]];
                s.damage *= [1.0, 1.25, 1.55][r[1]];
                s.pierce += [0.0, 0.5, 1.0][r[1]];
                s.range += [0.0, 0.3, 0.6][r[1]];
                s.damage *= [1.0, 1.20, 1.45][r[2]];
                s.range += [0.0, 0.4, 0.8][r[2]];
            }
            TowerKind::Cannon => {
                s.splash += [0.0, 0.30, 0.65][r[0]];
                s.damage *= [1.0, 1.45, 2.05][r[0]];
                s.burn = [0.0, 24.0, 42.0][r[1]];
                s.burn_time = [0.0, 2.0, 2.8][r[1]];
                s.hits_air |= r[2] >= 1;
                s.damage *= [1.0, 1.25, 1.65][r[2]];
                s.splash += [0.0, 0.0, 0.15][r[2]];
            }
            TowerKind::Frost => {
                s.slow += [0.0, 0.10, 0.22][r[0]];
                s.range += [0.0, 0.2, 0.5][r[0]];
                s.damage *= [1.0, 1.20, 1.45][r[0]];
                s.stun = [0.0, 0.45, 0.80][r[1]];
                s.damage *= [1.0, 1.15, 1.35][r[1]];
                s.damage *= [1.0, 1.80, 3.0][r[2]];
                s.range += [0.0, 0.4, 0.8][r[2]];
            }
            TowerKind::Storm => {
                s.jumps += [0, 2, 4][r[0]];
                s.damage *= [1.0, 1.10, 1.20][r[0]];
                s.damage *= [1.0, 1.50, 2.20][r[1]];
                s.stun = [0.0, 0.40, 0.70][r[1]];
                s.range += [0.0, 0.2, 0.4][r[1]];
                s.period *= [1.0, 0.80, 0.62][r[2]];
                s.pierce = [0.5, 0.75, 1.0][r[2]];
                s.range += [0.0, 0.2, 0.4][r[2]];
            }
            TowerKind::Arcane => {
                s.damage *= [1.0, 1.70, 2.60][r[0]];
                s.range += [0.0, 0.5, 1.2][r[0]];
                s.splash = [0.0, 1.25, 1.80][r[1]];
                s.damage *= [1.0, 1.0, 1.05][r[1]];
                s.period *= [1.0, 0.75, 0.55][r[2]];
            }
            TowerKind::Dragon => {
                s.cone = [0.5, 0.75, 1.0][r[0]];
                s.range += [0.0, 0.5, 1.0][r[0]];
                s.damage *= [1.0, 1.05, 1.10][r[0]];
                s.burn += [0.0, 10.0, 22.0][r[1]];
                s.burn_time += [0.0, 1.0, 2.0][r[1]];
                s.damage *= [1.0, 1.50, 2.20][r[2]];
                s.period *= [1.0, 0.95, 0.90][r[2]];
            }
            TowerKind::Support => {
                s.aura_damage += [0.0, 0.12, 0.28][r[0]];
                s.aura_rate = [0.0, 0.18, 0.35][r[1]];
                s.range += [0.0, 0.5, 1.1][r[2]];
                s.aura_damage += [0.0, 0.04, 0.08][r[2]];
            }
            TowerKind::Alchemist => {
                s.poison += [0.0, 12.0, 26.0][r[0]];
                s.poison_time += [0.0, 0.5, 1.0][r[0]];
                s.splash = [0.0, 1.0, 1.45][r[1]];
                s.poison += [0.0, 4.0, 8.0][r[1]];
                s.damage *= [1.0, 1.50, 2.30][r[2]];
                s.period *= [1.0, 0.90, 0.78][r[2]];
                s.range += [0.0, 0.2, 0.4][r[2]];
            }
        }
        s
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aim {
    First,
    Last,
    Strong,
    Near,
}

impl Aim {
    pub fn next(self) -> Self {
        match self {
            Aim::First => Aim::Last,
            Aim::Last => Aim::Strong,
            Aim::Strong => Aim::Near,
            Aim::Near => Aim::First,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Aim::First => "Mira: il primo",
            Aim::Last => "Mira: l'ultimo",
            Aim::Strong => "Mira: il più forte",
            Aim::Near => "Mira: il più vicino",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Tower {
    pub kind: TowerKind,
    pub cell: Cell,
    /// Gradi acquistati nelle tre vie, ciascuno da 0 a 2.
    pub paths: [u8; PATHS],
    pub aim: Aim,
    /// Direzione della testa, in radianti sul piano.
    pub angle: f32,
    pub cooldown: f32,
    /// 1 subito dopo lo sparo, poi scende: rinculo e bagliore.
    pub kick: f32,
    pub age: f32,
    pub spent: u32,
    pub kills: u32,
}

impl Tower {
    pub fn pos(&self) -> (f32, f32) {
        (self.cell.0 as f32 + 0.5, self.cell.1 as f32 + 0.5)
    }
    pub fn stats(&self) -> Stats {
        self.kind.stats(self.paths)
    }
    pub fn total_ranks(&self) -> u8 {
        self.paths.iter().sum()
    }
    /// Livello visivo (sprite): 1, 2 o 3 in base ai potenziamenti.
    pub fn display_level(&self) -> u8 {
        (1 + self.total_ranks().div_ceil(2)).min(3)
    }
    pub fn sell_value(&self) -> u32 {
        self.spent * 7 / 10
    }
    /// Costo del prossimo grado di `path`, o `None` se bloccato/massimo.
    /// Come in Bloons TD 6, una sola via può superare il grado 1.
    pub fn upgrade_cost_for(&self, path: usize) -> Option<u32> {
        let path = path.min(PATHS - 1);
        let rank = self.paths[path];
        if rank >= PATH_RANKS {
            return None;
        }
        if rank == 1 && (0..PATHS).any(|other| other != path && self.paths[other] >= PATH_RANKS) {
            return None;
        }
        Some(self.kind.paths()[path].costs[rank as usize])
    }
    /// Costo del potenziamento più economico, per l'autoplay dei test.
    #[cfg(test)]
    pub fn upgrade_cost(&self) -> Option<u32> {
        (0..PATHS)
            .filter_map(|path| self.upgrade_cost_for(path))
            .min()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EnemyKind {
    Skeleton,
    Raider,
    Brute,
    Knight,
    Bat,
    Shaman,
    Slime,
    Slimelet,
    Warlord,
    Wyrm,
    Guardian,
    Troll,
}

#[derive(Debug, Clone, Copy)]
pub struct EnemyStats {
    pub hp: f32,
    pub speed: f32,
    pub armor: f32,
    pub bounty: u32,
    pub lives: u32,
    pub flies: bool,
    /// Raggio visivo in celle.
    pub size: f32,
}

impl EnemyKind {
    pub fn boss(self) -> bool {
        matches!(self, EnemyKind::Warlord | EnemyKind::Wyrm)
    }

    pub fn stats(self) -> EnemyStats {
        let e = |hp, speed, armor, bounty, lives, flies, size| EnemyStats {
            hp,
            speed,
            armor,
            bounty,
            lives,
            flies,
            size,
        };
        match self {
            EnemyKind::Skeleton => e(62.0, 1.0, 0.0, 5, 1, false, 0.24),
            EnemyKind::Raider => e(48.0, 1.8, 0.0, 5, 1, false, 0.26),
            EnemyKind::Brute => e(200.0, 0.75, 2.0, 11, 2, false, 0.32),
            EnemyKind::Knight => e(165.0, 0.85, 9.0, 13, 2, false, 0.28),
            EnemyKind::Bat => e(72.0, 1.3, 0.0, 7, 1, true, 0.26),
            EnemyKind::Shaman => e(140.0, 0.85, 1.0, 15, 1, false, 0.26),
            EnemyKind::Slime => e(160.0, 0.8, 0.0, 8, 2, false, 0.32),
            EnemyKind::Slimelet => e(45.0, 1.2, 0.0, 3, 1, false, 0.20),
            EnemyKind::Warlord => e(1900.0, 0.5, 12.0, 120, 5, false, 0.5),
            EnemyKind::Wyrm => e(1600.0, 0.65, 4.0, 150, 5, true, 0.5),
            EnemyKind::Guardian => e(230.0, 0.72, 4.0, 16, 2, false, 0.30),
            EnemyKind::Troll => e(300.0, 0.65, 2.0, 18, 2, false, 0.34),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Enemy {
    pub id: u32,
    pub kind: EnemyKind,
    pub hp: f32,
    pub max_hp: f32,
    /// Distanza percorsa lungo la linea.
    pub s: f32,
    /// Scarto laterale: il gruppo non cammina in fila sulla stessa riga.
    pub lane: f32,
    pub pos: (f32, f32),
    pub dir: f32,
    pub slow: f32,
    pub slow_time: f32,
    pub burn: f32,
    pub burn_time: f32,
    pub hurt: f32,
    pub heal: f32,
    pub poison: f32,
    pub poison_time: f32,
    pub stun: f32,
    /// Scudo del Guardiano: assorbe i colpi diretti prima della vita.
    pub shield: f32,
    pub shield_max: f32,
    /// Conto alla rovescia della rigenerazione del Troll.
    pub regen_timer: f32,
    pub walk: f32,
}

#[derive(Debug, Clone)]
pub struct Shot {
    pub kind: TowerKind,
    pub level: u8,
    pub from: (f32, f32),
    pub pos: (f32, f32),
    pub target: u32,
    pub aim_at: (f32, f32),
    pub damage: f32,
    pub splash: f32,
    /// Quota di corazza ignorata e effetti applicati al colpo.
    pub pierce: f32,
    pub burn: f32,
    pub burn_time: f32,
    pub poison: f32,
    pub poison_time: f32,
    pub hits_air: bool,
    /// Frazione di volo compiuta, per la parabola dei cannoni.
    pub t: f32,
    pub speed: f32,
    tower: Cell,
}

/// Ciò che la vista deve rappresentare con particelle e lampi.
#[derive(Debug, Clone)]
pub enum Fx {
    Fired(TowerKind, (f32, f32), f32),
    Hit((f32, f32)),
    Blast((f32, f32), f32),
    Bolt(Vec<(f32, f32)>),
    Beam((f32, f32), (f32, f32)),
    Pulse((f32, f32), f32),
    Flame((f32, f32), f32, f32),
    Died(EnemyKind, (f32, f32), u32),
    Leaked((f32, f32), u32),
    Healed((f32, f32)),
    Built((f32, f32)),
    Sold((f32, f32), u32),
    Meteor((f32, f32)),
    Nova((f32, f32), f32),
    Poison((f32, f32), f32),
    Frozen,
    WaveStart(u32),
    WaveDone(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Difficulty {
    Easy,
    #[default]
    Normal,
    Hard,
}

impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];
    pub fn name(self) -> &'static str {
        match self {
            Difficulty::Easy => "Facile",
            Difficulty::Normal => "Normale",
            Difficulty::Hard => "Difficile",
        }
    }
    fn hp(self) -> f32 {
        match self {
            Difficulty::Easy => 0.65,
            Difficulty::Normal => 1.0,
            Difficulty::Hard => 1.35,
        }
    }
    fn gold(self) -> u32 {
        match self {
            Difficulty::Easy => 340,
            Difficulty::Normal => 280,
            Difficulty::Hard => 250,
        }
    }
    pub fn score(self) -> u32 {
        match self {
            Difficulty::Easy => 1,
            Difficulty::Normal => 2,
            Difficulty::Hard => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Playing,
    Won,
    Lost,
}

/// Attesa delle magie, in secondi.
pub const METEOR_COOLDOWN: f32 = 45.0;
pub const FREEZE_COOLDOWN: f32 = 60.0;
pub const METEOR_RADIUS: f32 = 1.6;

pub struct Sim {
    pub map: Map,
    pub difficulty: Difficulty,
    pub gold: u32,
    pub lives: u32,
    pub score: u32,
    /// Ultima ondata partita (0 = nessuna).
    pub wave: u32,
    pub towers: Vec<Tower>,
    pub enemies: Vec<Enemy>,
    pub shots: Vec<Shot>,
    pub fx: Vec<Fx>,
    pub outcome: Outcome,
    /// Il giocatore ha scelto di continuare dopo la vittoria.
    pub endless: bool,
    /// Secondi all'ondata successiva, quando il campo è libero.
    pub countdown: f32,
    pub meteor_wait: f32,
    pub freeze_wait: f32,
    pub freeze_time: f32,
    meteors: Vec<((f32, f32), f32)>,
    /// Nemici ancora da far entrare: `(ritardo, tipo)`.
    queue: std::collections::VecDeque<(f32, EnemyKind)>,
    rng: Rng,
    next_id: u32,
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// Composizione dell'ondata `n` (da 1): dipende solo da seme e numero,
/// così l'anteprima è sempre fedele.
pub fn wave_enemies(seed: u64, n: u32) -> Vec<(f32, EnemyKind)> {
    let mut rng = Rng::new(seed ^ (u64::from(n) << 32));
    let mut out = Vec::new();
    let mut squad = |kind: EnemyKind, count: u32, gap: f32| {
        for i in 0..count {
            let pause = if i == 0 { 1.4 } else { gap };
            out.push((pause, kind));
        }
    };
    let k = n.min(60);
    match n {
        1 => squad(EnemyKind::Skeleton, 8, 0.9),
        2 => squad(EnemyKind::Skeleton, 13, 0.75),
        3 => squad(EnemyKind::Raider, 10, 0.6),
        4 => {
            squad(EnemyKind::Skeleton, 10, 0.55);
            squad(EnemyKind::Brute, 3, 1.3);
        }
        5 => squad(EnemyKind::Bat, 10, 0.7),
        11 => {
            squad(EnemyKind::Skeleton, 12 + k / 2, 0.4);
            squad(EnemyKind::Guardian, 4 + k / 8, 1.1);
        }
        13 => {
            squad(EnemyKind::Raider, 12 + k / 2, 0.42);
            squad(EnemyKind::Troll, 3 + k / 10, 1.2);
        }
        _ => {
            if n.is_multiple_of(10) {
                let boss = if (n / 10) % 2 == 1 {
                    EnemyKind::Warlord
                } else {
                    EnemyKind::Wyrm
                };
                squad(EnemyKind::Skeleton, 8 + k / 3, 0.4);
                squad(boss, 1 + n / 30, 4.0);
                squad(EnemyKind::Shaman, 1 + k / 10, 0.8);
            } else {
                // Due o tre squadre diverse; quelle dure compaiono dopo.
                let mut pool = vec![
                    (EnemyKind::Skeleton, 12 + k / 2, 0.4),
                    (EnemyKind::Raider, 9 + k / 2, 0.42),
                    (EnemyKind::Brute, 4 + k / 3, 0.9),
                    (EnemyKind::Bat, 7 + k / 3, 0.55),
                ];
                if n >= 7 {
                    pool.push((EnemyKind::Knight, 3 + k / 3, 0.8));
                    pool.push((EnemyKind::Slime, 3 + k / 4, 1.0));
                }
                if n >= 9 {
                    pool.push((EnemyKind::Shaman, 2 + k / 8, 1.0));
                }
                if n >= 11 {
                    pool.push((EnemyKind::Guardian, 2 + k / 6, 1.1));
                }
                if n >= 13 {
                    pool.push((EnemyKind::Troll, 2 + k / 7, 1.2));
                }
                rng.shuffle(&mut pool);
                let squads = if n >= 14 { 3 } else { 2 };
                for (kind, count, gap) in pool.into_iter().take(squads) {
                    squad(kind, count, gap);
                }
            }
        }
    }
    out
}

/// Moltiplicatore di vita dell'ondata.
fn wave_hp(n: u32) -> f32 {
    let w = n.saturating_sub(1) as f32;
    (1.0 + 0.10 * w) * 1.085f32.powf(w)
}

impl Sim {
    #[cfg(test)]
    pub fn new(seed: u64, theme: Theme, difficulty: Difficulty) -> Self {
        Self::with_length(seed, theme, PathLength::Medium, difficulty)
    }

    pub fn with_length(
        seed: u64,
        theme: Theme,
        length: PathLength,
        difficulty: Difficulty,
    ) -> Self {
        Self {
            map: Map::generate_with(seed, theme, length),
            difficulty,
            gold: difficulty.gold(),
            lives: 20,
            score: 0,
            wave: 0,
            towers: Vec::new(),
            enemies: Vec::new(),
            shots: Vec::new(),
            fx: Vec::new(),
            outcome: Outcome::Playing,
            endless: false,
            countdown: f32::INFINITY,
            meteor_wait: 0.0,
            freeze_wait: 0.0,
            freeze_time: 0.0,
            meteors: Vec::new(),
            queue: std::collections::VecDeque::new(),
            rng: Rng::new(seed ^ 0xA5A5),
            next_id: 1,
        }
    }

    pub fn tower_at(&self, cell: Cell) -> Option<usize> {
        self.towers.iter().position(|t| t.cell == cell)
    }

    pub fn can_build(&self, cell: Cell) -> bool {
        self.map.tile(cell) == Some(Tile::Free) && self.tower_at(cell).is_none()
    }

    pub fn build(&mut self, kind: TowerKind, cell: Cell) -> bool {
        let cost = kind.base_cost();
        if self.outcome != Outcome::Playing || !self.can_build(cell) || self.gold < cost {
            return false;
        }
        self.gold -= cost;
        let tower = Tower {
            kind,
            cell,
            paths: [0; PATHS],
            aim: Aim::First,
            angle: std::f32::consts::FRAC_PI_2,
            cooldown: 0.25,
            kick: 0.0,
            age: 0.0,
            spent: cost,
            kills: 0,
        };
        self.fx.push(Fx::Built(tower.pos()));
        self.towers.push(tower);
        true
    }

    /// Potenzia la via più economica, comodità per l'autoplay dei test.
    #[cfg(test)]
    pub fn upgrade(&mut self, index: usize) -> bool {
        let Some(tower) = self.towers.get(index) else {
            return false;
        };
        let Some(path) = (0..PATHS)
            .filter_map(|path| tower.upgrade_cost_for(path).map(|cost| (cost, path)))
            .min_by_key(|(cost, path)| (*cost, *path))
            .map(|(_, path)| path)
        else {
            return false;
        };
        self.upgrade_path(index, path)
    }

    /// Acquista il prossimo grado di `path` (0..3). Le vie sono combinabili,
    /// ma una sola può arrivare al grado 2.
    pub fn upgrade_path(&mut self, index: usize, path: usize) -> bool {
        let Some(tower) = self.towers.get(index) else {
            return false;
        };
        let path = path.min(PATHS - 1);
        let Some(cost) = tower.upgrade_cost_for(path) else {
            return false;
        };
        if self.gold < cost {
            return false;
        }
        self.gold -= cost;
        let tower = &mut self.towers[index];
        tower.paths[path] += 1;
        tower.spent += cost;
        tower.age = 0.0;
        self.fx.push(Fx::Built(tower.pos()));
        true
    }

    pub fn sell(&mut self, index: usize) {
        if index < self.towers.len() {
            let tower = self.towers.remove(index);
            self.gold += tower.sell_value();
            self.fx.push(Fx::Sold(tower.pos(), tower.sell_value()));
        }
    }

    /// Premio per chi chiama l'ondata prima del tempo.
    pub fn early_bonus(&self) -> u32 {
        if self.countdown.is_finite() {
            (self.countdown * 2.0) as u32
        } else {
            0
        }
    }

    pub fn wave_ready(&self) -> bool {
        self.outcome == Outcome::Playing && self.queue.is_empty() && self.enemies.is_empty()
    }

    pub fn next_wave(&mut self) -> bool {
        if !self.wave_ready() {
            return false;
        }
        self.gold += self.early_bonus();
        self.wave += 1;
        self.queue = wave_enemies(self.map.seed, self.wave).into();
        self.countdown = f32::INFINITY;
        self.fx.push(Fx::WaveStart(self.wave));
        true
    }

    pub fn cast_meteor(&mut self, at: (f32, f32)) -> bool {
        if self.meteor_wait > 0.0 || self.outcome != Outcome::Playing {
            return false;
        }
        self.meteor_wait = METEOR_COOLDOWN;
        self.meteors.push((at, 0.7));
        self.fx.push(Fx::Meteor(at));
        true
    }

    pub fn cast_freeze(&mut self) -> bool {
        if self.freeze_wait > 0.0 || self.outcome != Outcome::Playing {
            return false;
        }
        self.freeze_wait = FREEZE_COOLDOWN;
        self.freeze_time = 4.5;
        self.fx.push(Fx::Frozen);
        true
    }

    fn spawn(&mut self, kind: EnemyKind, s: f32) {
        let hp = kind.stats().hp * wave_hp(self.wave) * self.difficulty.hp();
        let lane = if kind.boss() {
            0.0
        } else {
            self.rng.range(-0.2, 0.2)
        };
        let id = self.next_id;
        self.next_id += 1;
        let shield_max = if kind == EnemyKind::Guardian {
            hp * 0.4
        } else {
            0.0
        };
        let mut enemy = Enemy {
            id,
            kind,
            hp,
            max_hp: hp,
            s,
            lane,
            pos: (0.0, 0.0),
            dir: 0.0,
            slow: 0.0,
            slow_time: 0.0,
            burn: 0.0,
            burn_time: 0.0,
            hurt: 0.0,
            heal: self.rng.range(1.0, 3.0),
            poison: 0.0,
            poison_time: 0.0,
            stun: 0.0,
            shield: shield_max,
            shield_max,
            regen_timer: 3.0,
            walk: self.rng.unit(),
        };
        place(&self.map, &mut enemy);
        self.enemies.push(enemy);
    }

    /// Avanza di un passo fisso.
    pub fn step(&mut self) {
        if self.outcome != Outcome::Playing {
            return;
        }
        let dt = STEP;
        self.meteor_wait = (self.meteor_wait - dt).max(0.0);
        self.freeze_wait = (self.freeze_wait - dt).max(0.0);
        self.freeze_time = (self.freeze_time - dt).max(0.0);
        if self.countdown.is_finite() {
            self.countdown -= dt;
            if self.countdown <= 0.0 {
                self.countdown = 0.0;
                self.next_wave();
            }
        }
        if let Some(first) = self.queue.front_mut() {
            first.0 -= dt;
            if first.0 <= 0.0 {
                let (_, kind) = self.queue.pop_front().expect("appena letto");
                self.spawn(kind, 0.0);
            }
        }
        self.move_enemies(dt);
        self.fall_meteors(dt);
        self.fire_towers(dt);
        self.fly_shots(dt);
        self.bury();
        if self.lives == 0 {
            self.outcome = Outcome::Lost;
        } else if self.wave > 0 && self.countdown.is_infinite() && self.wave_ready() {
            let bonus = 30 + 5 * self.wave.min(40);
            self.gold += bonus;
            self.score += self.wave * 25 * self.difficulty.score();
            self.fx.push(Fx::WaveDone(bonus));
            self.countdown = 20.0;
            if self.wave == WAVES && !self.endless {
                self.score += self.lives * 100 * self.difficulty.score();
                self.outcome = Outcome::Won;
            }
        }
    }

    /// Dopo la vittoria la partita può proseguire senza fine.
    pub fn continue_endless(&mut self) {
        if self.outcome == Outcome::Won {
            self.endless = true;
            self.outcome = Outcome::Playing;
        }
    }

    fn move_enemies(&mut self, dt: f32) {
        let frozen = if self.freeze_time > 0.0 { 0.25 } else { 1.0 };
        let length = self.map.length();
        let mut healed = Vec::new();
        let mut regened = Vec::new();
        for enemy in &mut self.enemies {
            let stats = enemy.kind.stats();
            enemy.slow_time -= dt;
            enemy.stun = (enemy.stun - dt).max(0.0);
            let slow = if enemy.slow_time > 0.0 {
                // I capi resistono a metà del rallentamento.
                1.0 - enemy.slow * if enemy.kind.boss() { 0.5 } else { 1.0 }
            } else {
                1.0
            };
            let speed = if enemy.stun > 0.0 {
                0.0
            } else {
                stats.speed * slow * frozen
            };
            enemy.s += speed * dt;
            enemy.walk += speed * dt * 1.6;
            enemy.hurt = (enemy.hurt - dt * 5.0).max(0.0);
            if enemy.burn_time > 0.0 {
                enemy.burn_time -= dt;
                enemy.hp -= enemy.burn * dt;
            }
            if enemy.poison_time > 0.0 {
                enemy.poison_time -= dt;
                enemy.hp -= enemy.poison * dt;
            }
            if enemy.kind == EnemyKind::Shaman {
                enemy.heal -= dt;
                if enemy.heal <= 0.0 {
                    enemy.heal = 3.0;
                    healed.push(enemy.pos);
                }
            }
            if enemy.kind == EnemyKind::Troll && enemy.hp > 0.0 && enemy.hp < enemy.max_hp {
                enemy.regen_timer -= dt;
                if enemy.regen_timer <= 0.0 {
                    enemy.regen_timer = 3.0;
                    enemy.hp = (enemy.hp + enemy.max_hp * 0.05).min(enemy.max_hp);
                    regened.push(enemy.pos);
                }
            }
            place(&self.map, enemy);
        }
        for at in healed {
            for enemy in &mut self.enemies {
                if dist(enemy.pos, at) < 1.6 && enemy.hp > 0.0 {
                    enemy.hp = (enemy.hp + enemy.max_hp * 0.12).min(enemy.max_hp);
                }
            }
            self.fx.push(Fx::Healed(at));
        }
        for at in regened {
            self.fx.push(Fx::Healed(at));
        }
        let (lives, fx) = (&mut self.lives, &mut self.fx);
        self.enemies.retain(|enemy| {
            if enemy.s < length || enemy.hp <= 0.0 {
                return true;
            }
            let lost = enemy.kind.stats().lives.min(*lives);
            *lives -= lost;
            fx.push(Fx::Leaked(enemy.pos, lost));
            false
        });
    }

    fn fall_meteors(&mut self, dt: f32) {
        for (_, time) in &mut self.meteors {
            *time -= dt;
        }
        let landed: Vec<(f32, f32)> = self
            .meteors
            .iter()
            .filter(|(_, time)| *time <= 0.0)
            .map(|(at, _)| *at)
            .collect();
        self.meteors.retain(|(_, time)| *time > 0.0);
        for at in landed {
            let damage = 180.0 * wave_hp(self.wave).powf(0.85);
            for enemy in &mut self.enemies {
                if dist(enemy.pos, at) <= METEOR_RADIUS {
                    hurt(enemy, damage, 1.0);
                }
            }
            self.fx.push(Fx::Blast(at, METEOR_RADIUS));
        }
    }

    /// Moltiplicatori di danno e cadenza dati dagli stendardi vicini.
    fn support_bonus(&self, index: usize) -> (f32, f32) {
        let Some(tower) = self.towers.get(index) else {
            return (1.0, 1.0);
        };
        let pos = tower.pos();
        let (mut damage, mut rate) = (1.0f32, 1.0f32);
        for support in &self.towers {
            if !support.kind.is_support() {
                continue;
            }
            let stats = support.stats();
            if dist(pos, support.pos()) > stats.range {
                continue;
            }
            if stats.aura_damage > 0.0 {
                damage *= 1.0 + stats.aura_damage;
            }
            if stats.aura_rate > 0.0 {
                rate *= (1.0 - stats.aura_rate).max(0.5);
            }
        }
        (damage.min(3.0), rate.max(0.35))
    }

    fn fire_towers(&mut self, dt: f32) {
        // Aura dello stendardo: si calcola una volta per torre prima di
        // sparare, così ogni torre vede il bonus delle torri di supporto.
        let auras: Vec<(f32, f32)> = (0..self.towers.len())
            .map(|i| self.support_bonus(i))
            .collect();
        for (i, (damage_mult, rate_mult)) in auras.iter().copied().enumerate() {
            let tower = &mut self.towers[i];
            tower.cooldown -= dt;
            tower.age += dt;
            tower.kick = (tower.kick - dt * 4.0).max(0.0);
            if tower.kind.is_support() {
                continue;
            }
            let mut stats = tower.stats();
            stats.damage *= damage_mult;
            stats.period = (stats.period * rate_mult).max(0.04);
            let (kind, level, pos, aim, cell) = (
                tower.kind,
                tower.display_level(),
                tower.pos(),
                tower.aim,
                tower.cell,
            );
            let in_range = |e: &Enemy| {
                e.hp > 0.0
                    && dist(e.pos, pos) <= stats.range + e.kind.stats().size * 0.5
                    && (stats.hits_air || !e.kind.stats().flies)
            };
            let rank = |e: &Enemy| match aim {
                Aim::First => e.s,
                Aim::Last => -e.s,
                Aim::Strong => e.hp,
                Aim::Near => -dist(e.pos, pos),
            };
            let Some(target) = self
                .enemies
                .iter()
                .enumerate()
                .filter(|(_, e)| in_range(e))
                .max_by(|a, b| rank(a.1).total_cmp(&rank(b.1)))
                .map(|(index, _)| index)
            else {
                continue;
            };
            let (at, id) = (self.enemies[target].pos, self.enemies[target].id);
            let want = (at.1 - pos.1).atan2(at.0 - pos.0);
            let tower = &mut self.towers[i];
            let turn = wrap(want - tower.angle);
            let most = dt * if kind == TowerKind::Cannon { 6.0 } else { 11.0 };
            tower.angle = wrap(tower.angle + turn.clamp(-most, most));
            let turrets = matches!(
                kind,
                TowerKind::Ballista | TowerKind::Cannon | TowerKind::Dragon
            );
            if tower.cooldown > 0.0 || (turrets && turn.abs() > 0.35) {
                continue;
            }
            tower.cooldown = stats.period;
            tower.kick = 1.0;
            let angle = tower.angle;
            match kind {
                TowerKind::Ballista | TowerKind::Cannon | TowerKind::Alchemist => {
                    let speed = match kind {
                        TowerKind::Ballista => 13.0,
                        TowerKind::Cannon => 6.5,
                        _ => 9.0,
                    };
                    self.shots.push(Shot {
                        kind,
                        level,
                        from: pos,
                        pos,
                        target: id,
                        aim_at: at,
                        damage: stats.damage,
                        splash: stats.splash,
                        pierce: stats.pierce,
                        burn: stats.burn,
                        burn_time: stats.burn_time,
                        poison: stats.poison,
                        poison_time: stats.poison_time,
                        hits_air: stats.hits_air,
                        t: 0.0,
                        speed,
                        tower: cell,
                    });
                    self.fx.push(Fx::Fired(kind, pos, angle));
                }
                TowerKind::Frost => {
                    for e in self.enemies.iter_mut().filter(|e| in_range(e)) {
                        hurt(e, stats.damage, 0.0);
                        e.slow = e.slow.max(stats.slow);
                        if e.slow_time <= 0.0 {
                            e.slow = stats.slow;
                        }
                        e.slow_time = 1.7;
                        if stats.stun > 0.0 {
                            e.stun = e.stun.max(stats.stun);
                        }
                    }
                    self.fx.push(Fx::Pulse(pos, stats.range));
                }
                TowerKind::Storm => {
                    let mut points = vec![pos];
                    let mut struck = Vec::new();
                    let mut at_index = Some(target);
                    let mut damage = stats.damage;
                    while let Some(index) = at_index {
                        struck.push(index);
                        points.push(self.enemies[index].pos);
                        hurt(&mut self.enemies[index], damage, stats.pierce);
                        if stats.stun > 0.0 {
                            self.enemies[index].stun = self.enemies[index].stun.max(stats.stun);
                        }
                        damage *= 0.82;
                        if struck.len() >= usize::from(stats.jumps) {
                            break;
                        }
                        let here = self.enemies[index].pos;
                        at_index = (0..self.enemies.len())
                            .filter(|j| !struck.contains(j) && self.enemies[*j].hp > 0.0)
                            .map(|j| (j, dist(self.enemies[j].pos, here)))
                            .filter(|(_, d)| *d < 1.7)
                            .min_by(|a, b| a.1.total_cmp(&b.1))
                            .map(|(j, _)| j);
                    }
                    self.fx.push(Fx::Bolt(points));
                }
                TowerKind::Arcane => {
                    if stats.splash > 0.0 {
                        let radius = stats.splash;
                        let target_id = self.enemies[target].id;
                        for e in &mut self.enemies {
                            if e.hp > 0.0 && dist(e.pos, at) <= radius {
                                let damage = if e.id == target_id {
                                    stats.damage
                                } else {
                                    stats.damage * 0.6
                                };
                                hurt(e, damage, stats.pierce);
                            }
                        }
                        self.fx.push(Fx::Beam(pos, at));
                        self.fx.push(Fx::Nova(at, radius));
                    } else {
                        hurt(&mut self.enemies[target], stats.damage, stats.pierce);
                        self.fx.push(Fx::Beam(pos, at));
                    }
                }
                TowerKind::Dragon => {
                    for e in self.enemies.iter_mut().filter(|e| in_range(e)) {
                        let to = (e.pos.1 - pos.1).atan2(e.pos.0 - pos.0);
                        if wrap(to - angle).abs() < stats.cone {
                            hurt(e, stats.damage, stats.pierce);
                            e.burn = stats.burn;
                            e.burn_time = stats.burn_time;
                        }
                    }
                    self.fx.push(Fx::Flame(pos, angle, stats.range));
                }
                TowerKind::Support => {}
            }
            for e in &self.enemies {
                if e.hp <= 0.0 && e.hurt >= 1.0 {
                    self.towers[i].kills += u32::from(e.heal != f32::NEG_INFINITY);
                }
            }
            for e in &mut self.enemies {
                if e.hp <= 0.0 {
                    e.heal = f32::NEG_INFINITY;
                }
            }
        }
    }

    fn fly_shots(&mut self, dt: f32) {
        let mut shots = std::mem::take(&mut self.shots);
        shots.retain_mut(|shot| {
            // La balista insegue; la palla di cannone punta dove il
            // bersaglio si troverà, aggiornando finché vola.
            if let Some(e) = self.enemies.iter().find(|e| e.id == shot.target) {
                shot.aim_at = e.pos;
            }
            let left = dist(shot.pos, shot.aim_at);
            let step = shot.speed * dt;
            if left > step {
                shot.pos.0 += (shot.aim_at.0 - shot.pos.0) / left * step;
                shot.pos.1 += (shot.aim_at.1 - shot.pos.1) / left * step;
                let done = dist(shot.from, shot.pos);
                shot.t = done / (done + left - step).max(0.01);
                return true;
            }
            let mut kills = 0u32;
            let (kind, target, aim_at) = (shot.kind, shot.target, shot.aim_at);
            for e in &mut self.enemies {
                if e.hp <= 0.0 {
                    continue;
                }
                let direct = e.id == target;
                let splash = shot.splash > 0.0
                    && match kind {
                        TowerKind::Cannon => {
                            (shot.hits_air || !e.kind.stats().flies)
                                && dist(e.pos, aim_at) <= shot.splash
                        }
                        TowerKind::Alchemist => dist(e.pos, aim_at) <= shot.splash,
                        _ => false,
                    };
                if !direct && !splash {
                    continue;
                }
                let damage = if direct || kind == TowerKind::Cannon {
                    shot.damage
                } else {
                    shot.damage * 0.6
                };
                hurt(e, damage, shot.pierce);
                if shot.burn > 0.0 && kind == TowerKind::Cannon {
                    e.burn = e.burn.max(shot.burn);
                    e.burn_time = e.burn_time.max(shot.burn_time);
                }
                if shot.poison > 0.0 && kind == TowerKind::Alchemist {
                    e.poison = e.poison.max(shot.poison);
                    e.poison_time = e.poison_time.max(shot.poison_time);
                }
                kills += u32::from(e.hp <= 0.0);
            }
            if let Some(tower) = self.towers.iter_mut().find(|t| t.cell == shot.tower) {
                tower.kills += kills;
            }
            self.fx.push(match kind {
                TowerKind::Alchemist => Fx::Poison(aim_at, shot.splash.max(0.45)),
                _ if shot.splash > 0.0 => Fx::Blast(aim_at, shot.splash),
                _ => Fx::Hit(aim_at),
            });
            false
        });
        self.shots = shots;
    }

    fn bury(&mut self) {
        let mut split = Vec::new();
        let (gold, score, fx) = (&mut self.gold, &mut self.score, &mut self.fx);
        let factor = self.difficulty.score();
        self.enemies.retain(|e| {
            if e.hp > 0.0 {
                return true;
            }
            let bounty = e.kind.stats().bounty;
            *gold += bounty;
            *score += bounty * factor;
            fx.push(Fx::Died(e.kind, e.pos, bounty));
            if e.kind == EnemyKind::Slime {
                split.push(e.s);
            }
            false
        });
        for s in split {
            for offset in [-0.25, 0.0, 0.25] {
                self.spawn(EnemyKind::Slimelet, (s + offset).max(0.0));
            }
        }
    }
}

fn place(map: &Map, enemy: &mut Enemy) {
    let ((x, y), dir) = map.at(enemy.s);
    enemy.pos = (x - dir.sin() * enemy.lane, y + dir.cos() * enemy.lane);
    // La direzione segue la curva senza scatti fra un tratto e l'altro.
    enemy.dir = wrap(enemy.dir + wrap(dir - enemy.dir) * 0.25);
}

/// `pierce` è la quota di corazza ignorata; un colpo toglie sempre
/// almeno un quarto del suo danno. Lo scudo del Guardiano assorbe prima
/// della vita e della corazza.
fn hurt(enemy: &mut Enemy, damage: f32, pierce: f32) {
    let mut damage = damage;
    if enemy.shield > 0.0 {
        let absorbed = enemy.shield.min(damage);
        enemy.shield -= absorbed;
        damage -= absorbed;
        if damage <= 0.0 {
            enemy.hurt = 0.6;
            return;
        }
    }
    let armor = enemy.kind.stats().armor * (1.0 - pierce);
    enemy.hp -= (damage - armor).max(damage * 0.25);
    enemy.hurt = 1.0;
}

pub fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let a = (a + PI).rem_euclid(TAU) - PI;
    if a.is_nan() { 0.0 } else { a }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn free_spots(sim: &Sim) -> Vec<Cell> {
        let mut spots: Vec<(usize, Cell)> = (0..super::super::map::ROWS)
            .flat_map(|r| (0..super::super::map::COLS).map(move |c| (c, r)))
            .filter(|cell| sim.can_build(*cell))
            .map(|cell| {
                let near = sim
                    .map
                    .path
                    .iter()
                    .filter(|p| (p.0 - cell.0).pow(2) + (p.1 - cell.1).pow(2) <= 7)
                    .count();
                (near, cell)
            })
            .collect();
        spots.sort_by_key(|(near, cell)| (std::cmp::Reverse(*near), *cell));
        spots.into_iter().map(|(_, cell)| cell).collect()
    }

    /// Giocatore automatico discreto ma non perfetto: costruisce nelle
    /// postazioni migliori a rotazione e potenzia quando può.
    fn autoplay(seed: u64, difficulty: Difficulty, waves: u32) -> Sim {
        let mut sim = Sim::new(seed, Theme::Meadow, difficulty);
        let order = [
            TowerKind::Ballista,
            TowerKind::Ballista,
            TowerKind::Cannon,
            TowerKind::Frost,
            TowerKind::Dragon,
            TowerKind::Storm,
            TowerKind::Ballista,
            TowerKind::Arcane,
            TowerKind::Storm,
            TowerKind::Cannon,
        ];
        let mut steps = 0u32;
        while sim.outcome == Outcome::Playing && sim.wave <= waves && steps < 60 * 60 * 60 {
            steps += 1;
            if steps % 30 == 1 {
                let kind = order[sim.towers.len() % order.len()];
                let cheapest = sim
                    .towers
                    .iter()
                    .enumerate()
                    .filter_map(|(i, t)| t.upgrade_cost().map(|cost| (cost, i)))
                    .min();
                match cheapest {
                    Some((_, i)) if sim.towers.len() >= 6 && steps % 60 == 1 => {
                        sim.upgrade(i);
                    }
                    _ => {
                        if let Some(cell) = free_spots(&sim).first() {
                            sim.build(kind, *cell);
                        }
                    }
                }
                if sim.wave == 0 && sim.gold < 70 {
                    sim.next_wave();
                }
            }
            sim.step();
            sim.fx.clear();
        }
        sim
    }

    #[test]
    fn towers_only_stand_on_free_ground() {
        let mut sim = Sim::new(3, Theme::Meadow, Difficulty::Normal);
        let road = sim.map.path[5];
        assert!(!sim.build(TowerKind::Ballista, road));
        assert!(!sim.build(TowerKind::Ballista, (-1, 0)));
        let spot = free_spots(&sim)[0];
        assert!(sim.build(TowerKind::Ballista, spot));
        assert!(!sim.build(TowerKind::Ballista, spot), "cella occupata");
        assert_eq!(sim.gold, 280 - 70);
        sim.sell(0);
        assert_eq!(sim.gold, 280 - 70 + 49);
        assert!(sim.can_build(spot));
    }

    #[test]
    fn an_undefended_castle_falls() {
        let mut sim = Sim::new(1, Theme::Meadow, Difficulty::Normal);
        sim.next_wave();
        for _ in 0..60 * 60 * 20 {
            sim.step();
        }
        assert_eq!(sim.outcome, Outcome::Lost);
        assert!(sim.wave <= 4, "caduto all'ondata {}", sim.wave);
    }

    #[test]
    fn slimes_split_and_raiders_outrun_skeletons() {
        let mut sim = Sim::new(1, Theme::Meadow, Difficulty::Normal);
        sim.wave = 1;
        sim.spawn(EnemyKind::Slime, 5.0);
        sim.enemies[0].hp = 0.0;
        sim.bury();
        assert_eq!(sim.enemies.len(), 3);
        assert!(sim.enemies.iter().all(|e| e.kind == EnemyKind::Slimelet));
        assert!(EnemyKind::Raider.stats().speed > EnemyKind::Skeleton.stats().speed);
    }

    #[test]
    fn cannons_ignore_flyers_and_arcane_ignores_armor() {
        let mut sim = Sim::new(1, Theme::Meadow, Difficulty::Normal);
        sim.gold = 9999;
        sim.wave = 1;
        let spot = free_spots(&sim)[0];
        sim.build(TowerKind::Cannon, spot);
        let near = (0..400)
            .map(|i| i as f32 * 0.1)
            .find(|s| dist(sim.map.at(*s).0, (spot.0 as f32 + 0.5, spot.1 as f32 + 0.5)) < 1.8)
            .expect("percorso a tiro");
        sim.spawn(EnemyKind::Bat, near);
        for _ in 0..60 {
            sim.fire_towers(STEP);
        }
        assert!(sim.shots.is_empty(), "il cannone ha sparato in aria");
        sim.enemies.clear();
        sim.spawn(EnemyKind::Knight, near);
        let before = sim.enemies[0].hp;
        hurt(&mut sim.enemies[0], 80.0, 1.0);
        assert!((before - sim.enemies[0].hp - 80.0).abs() < 0.01);
    }

    #[test]
    fn waves_match_their_preview_and_bring_bosses() {
        assert_eq!(wave_enemies(9, 12), wave_enemies(9, 12));
        assert!(
            wave_enemies(9, 10)
                .iter()
                .any(|e| e.1 == EnemyKind::Warlord)
        );
        assert!(wave_enemies(9, 20).iter().any(|e| e.1 == EnemyKind::Wyrm));
        assert!((1..80).all(|n| !wave_enemies(9, n).is_empty()));
    }

    /// Equilibrio: un gioco sensato vince a Facile, a Normale arriva
    /// lontano, a Difficile soffre.
    #[test]
    fn difficulty_is_fair() {
        let reach = |difficulty| {
            let mut waves: Vec<u32> = (0..6)
                .map(|seed| autoplay(seed, difficulty, WAVES).wave)
                .collect();
            waves.sort_unstable();
            eprintln!("{difficulty:?}: ondate raggiunte {waves:?}");
            waves[waves.len() / 2]
        };
        let (easy, normal, hard) = (
            reach(Difficulty::Easy),
            reach(Difficulty::Normal),
            reach(Difficulty::Hard),
        );
        assert_eq!(easy, WAVES);
        assert!(normal >= 20, "Normale troppo duro: {normal}");
        assert!(
            (12..WAVES).contains(&hard) && hard < normal,
            "Difficile: {hard}"
        );
    }

    #[test]
    fn three_paths_combine_and_only_one_can_master() {
        let mut sim = Sim::new(3, Theme::Meadow, Difficulty::Normal);
        sim.gold = 10_000;
        let spots = free_spots(&sim);
        assert!(sim.build(TowerKind::Ballista, spots[0]));
        assert!(sim.upgrade_path(0, 1));
        assert_eq!(sim.towers[0].paths, [0, 1, 0]);
        assert!(sim.towers[0].stats().pierce >= 0.4, "perforazione");
        assert!(sim.upgrade_path(0, 1), "la via scelta può arrivare a 2/2");
        assert_eq!(sim.towers[0].paths, [0, 2, 0]);
        assert!(!sim.upgrade_path(0, 1), "oltre 2/2 non si sale");
        assert!(sim.upgrade_path(0, 0), "le altre vie si combinano a 1/2");
        assert!(sim.upgrade_path(0, 2));
        assert_eq!(sim.towers[0].paths, [1, 2, 1]);
        assert_eq!(sim.towers[0].total_ranks(), 4);
        assert_eq!(sim.towers[0].display_level(), 3);
        assert!(!sim.upgrade_path(0, 0), "una sola via può arrivare a 2/2");
        assert!(!sim.upgrade_path(0, 2));
        let stats = sim.towers[0].stats();
        assert!(stats.period < 0.55 && stats.pierce >= 0.4 && stats.range > 3.0);

        let mut sim = Sim::new(3, Theme::Meadow, Difficulty::Normal);
        sim.gold = 10_000;
        let spots = free_spots(&sim);
        let tower = spots[0];
        let support = spots
            .into_iter()
            .find(|c| {
                c != &tower
                    && dist(
                        (c.0 as f32 + 0.5, c.1 as f32 + 0.5),
                        (tower.0 as f32 + 0.5, tower.1 as f32 + 0.5),
                    ) < 2.0
            })
            .expect("postazione vicina");
        assert!(sim.build(TowerKind::Ballista, tower));
        assert!(sim.build(TowerKind::Support, support));
        assert!(sim.support_bonus(0).0 > 1.05, "aura di danno");
        assert!(sim.upgrade_path(1, 0), "Baluardo");
        assert!(sim.support_bonus(0).0 > 1.20, "aura di danno potenziata");
        assert!(sim.upgrade_path(1, 1), "Celerità combinata con Baluardo");
        assert!(sim.support_bonus(0).1 < 0.95, "aura di ricarica");
        assert!(sim.support_bonus(0).0 > 1.20, "le due aure si sommano");
        assert_eq!(sim.towers[1].paths, [1, 1, 0]);
    }

    #[test]
    fn alchemist_poisons_and_path_stats_differ() {
        let mut sim = Sim::new(1, Theme::Meadow, Difficulty::Normal);
        sim.gold = 10_000;
        sim.wave = 1;
        let spot = free_spots(&sim)[0];
        assert!(sim.build(TowerKind::Alchemist, spot));
        let near = (0..400)
            .map(|i| i as f32 * 0.1)
            .find(|s| dist(sim.map.at(*s).0, (spot.0 as f32 + 0.5, spot.1 as f32 + 0.5)) < 1.8)
            .expect("percorso a tiro");
        sim.spawn(EnemyKind::Skeleton, near);
        let mut fired = false;
        for _ in 0..180 {
            sim.fire_towers(STEP);
            if !sim.shots.is_empty() {
                fired = true;
                break;
            }
        }
        assert!(fired, "l'alchimista non ha sparato");
        for _ in 0..240 {
            sim.fly_shots(STEP);
        }
        let poisoned = sim
            .enemies
            .iter()
            .any(|e| e.poison_time > 0.0 && e.poison > 0.0);
        assert!(poisoned, "nessun nemico avvelenato");

        let base = TowerKind::Alchemist.stats([0; 3]);
        let toxin = TowerKind::Alchemist.stats([2, 0, 0]);
        let cloud = TowerKind::Alchemist.stats([0, 2, 0]);
        assert!(toxin.poison > cloud.poison);
        assert!(cloud.splash > 0.0);
        assert_eq!(base.poison, 12.0);
        let acid = TowerKind::Alchemist.stats([0, 0, 2]);
        assert!(acid.damage > base.damage);
        let support = TowerKind::Support.stats([0; 3]);
        let bulwark = TowerKind::Support.stats([1, 0, 0]);
        let haste = TowerKind::Support.stats([0, 1, 0]);
        assert!(bulwark.aura_damage > support.aura_damage);
        assert!(haste.aura_rate > 0.0);
        assert!(!TowerKind::Cannon.base_stats().hits_air);
        assert!(TowerKind::Cannon.stats([0, 0, 1]).hits_air);
    }

    #[test]
    fn guardians_absorb_hits_with_a_shield_and_trolls_regenerate() {
        let mut sim = Sim::new(1, Theme::Meadow, Difficulty::Normal);
        sim.wave = 12;
        sim.spawn(EnemyKind::Guardian, 2.0);
        let guardian = &mut sim.enemies[0];
        let hp = guardian.hp;
        let shield = guardian.shield;
        assert!(shield > 0.0 && (guardian.shield_max - shield).abs() < 0.01);
        hurt(guardian, shield * 0.5, 0.0);
        assert!((guardian.shield - shield * 0.5).abs() < 0.01);
        assert!((guardian.hp - hp).abs() < 0.01, "lo scudo non ha assorbito");
        hurt(guardian, shield, 1.0);
        assert_eq!(guardian.shield, 0.0);
        assert!(guardian.hp < hp, "oltre lo scudo la vita deve calare");

        sim.enemies.clear();
        sim.spawn(EnemyKind::Troll, 1.0);
        let max = sim.enemies[0].max_hp;
        sim.enemies[0].hp = max * 0.5;
        sim.move_enemies(3.1);
        assert!(sim.enemies[0].hp > max * 0.5, "il troll non si rigenera");
        assert!(
            sim.fx.iter().any(|fx| matches!(fx, Fx::Healed(_))),
            "manca l'effetto di rigenerazione"
        );
        assert!(
            wave_enemies(7, 11)
                .iter()
                .any(|(_, k)| *k == EnemyKind::Guardian)
        );
        assert!(
            wave_enemies(7, 13)
                .iter()
                .any(|(_, k)| *k == EnemyKind::Troll)
        );
    }
}
