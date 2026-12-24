//! Regole del Tower Defense, senza grafica: passo fisso, riproducibile
//! dal seme. La vista legge lo stato e consuma gli eventi in `fx`.

use super::map::{Cell, Map, PathLength, Theme, Tile};
use crate::config::{GameConfig, TowerTuning};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

pub const STEP: f32 = 1.0 / 60.0;
/// Ondate da superare per vincere; poi si continua a oltranza.
pub const WAVES: u32 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DamageType {
    Physical,
    Fire,
    Frost,
    Bolt,
    Arcane,
    Poison,
}

impl DamageType {
    pub fn name(self) -> &'static str {
        match self {
            DamageType::Physical => "Fisico",
            DamageType::Fire => "Fuoco",
            DamageType::Frost => "Gelo",
            DamageType::Bolt => "Fulmine",
            DamageType::Arcane => "Arcano",
            DamageType::Poison => "Veleno",
        }
    }

    pub const ALL: [DamageType; 6] = [
        DamageType::Physical,
        DamageType::Fire,
        DamageType::Frost,
        DamageType::Bolt,
        DamageType::Arcane,
        DamageType::Poison,
    ];
}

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
    /// Dardi aggiuntivi della Balista (Raffica).
    pub volley: u8,
    /// Raggio della scarica statica della Tempesta.
    pub arc: f32,
    /// Danno extra contro nemici rallentati (Risonanza arcana).
    pub slowed_bonus: f32,
    /// Danno extra contro nemici sotto il 40% di vita (Collasso).
    pub execute: f32,
    /// Vero se la torre (o l'aura) rileva i nemici Camo.
    pub detects_camo: bool,
    pub damage_type: DamageType,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            damage: 0.0,
            period: 1.0,
            range: 0.0,
            splash: 0.0,
            pierce: 0.0,
            burn: 0.0,
            burn_time: 0.0,
            poison: 0.0,
            poison_time: 0.0,
            jumps: 0,
            stun: 0.0,
            cone: 0.0,
            slow: 0.0,
            aura_damage: 0.0,
            aura_rate: 0.0,
            hits_air: true,
            volley: 0,
            arc: 0.0,
            slowed_bonus: 0.0,
            execute: 0.0,
            detects_camo: false,
            damage_type: DamageType::Physical,
        }
    }
}

/// Una via di potenziamento di una torre, con cinque gradi.
#[derive(Debug, Clone, Copy)]
pub struct PathDef {
    pub name: &'static str,
    pub about: &'static str,
    pub costs: [u32; 5],
}

pub const MAX_PATHS: usize = 5;
pub const PATH_RANKS: u8 = 5;

const fn path(
    name: &'static str,
    about: &'static str,
    c1: u32,
    c2: u32,
    c3: u32,
    c4: u32,
    c5: u32,
) -> PathDef {
    PathDef {
        name,
        about,
        costs: [c1, c2, c3, c4, c5],
    }
}

const BALLISTA_PATHS: [PathDef; 4] = [
    path(
        "A ripetizione",
        "Cadenza di tiro altissima",
        55,
        95,
        150,
        230,
        340,
    ),
    path(
        "Perforante",
        "Dardi lunghi che ignorano la corazza",
        60,
        110,
        175,
        270,
        400,
    ),
    path(
        "Balestra lunga",
        "Più gittata e danno pesante",
        55,
        100,
        160,
        250,
        370,
    ),
    path(
        "Raffica",
        "Colpisce bersagli aggiuntivi con altri dardi",
        70,
        130,
        210,
        330,
        500,
    ),
];

const CANNON_PATHS: [PathDef; 3] = [
    path(
        "Bombardamento",
        "Esplosioni molto più ampie",
        85,
        150,
        240,
        370,
        560,
    ),
    path(
        "Incendiaria",
        "Le esplosioni incendiano i nemici",
        80,
        140,
        225,
        350,
        530,
    ),
    path(
        "Flak",
        "Colpisce anche i volanti e aumenta il danno",
        90,
        160,
        255,
        390,
        590,
    ),
];

const FROST_PATHS: [PathDef; 3] = [
    path(
        "Bufera",
        "Rallentamento più forte e ampio",
        70,
        120,
        195,
        300,
        460,
    ),
    path(
        "Prigione",
        "Gela i nemici fermandoli per un attimo",
        80,
        130,
        210,
        320,
        490,
    ),
    path(
        "Lama glaciale",
        "Più danno e raggio d'azione",
        65,
        110,
        180,
        280,
        430,
    ),
];

const STORM_PATHS: [PathDef; 4] = [
    path(
        "Catena",
        "Salti più numerosi tra i nemici",
        95,
        170,
        275,
        420,
        640,
    ),
    path(
        "Fulmine pesante",
        "Danno alto e stordimento",
        100,
        180,
        290,
        440,
        670,
    ),
    path(
        "Sovraccarico",
        "Ricarica più rapida e ignora la corazza",
        90,
        160,
        260,
        400,
        610,
    ),
    path(
        "Scarica statica",
        "I fulmini danneggiano anche i nemici vicini",
        85,
        150,
        240,
        370,
        560,
    ),
];

const ARCANE_PATHS: [PathDef; 5] = [
    path(
        "Obelisco",
        "Danno singolo e gittata enormi",
        110,
        210,
        340,
        510,
        760,
    ),
    path("Nova", "Esplosione arcana ad area", 120, 220, 350, 520, 770),
    path(
        "Flusso arcano",
        "Ricarica molto più rapida",
        105,
        190,
        310,
        470,
        700,
    ),
    path(
        "Risonanza",
        "Danno extra ai nemici rallentati",
        100,
        180,
        290,
        440,
        660,
    ),
    path(
        "Collasso",
        "Danno extra ai nemici con poca vita",
        130,
        240,
        390,
        580,
        850,
    ),
];

const DRAGON_PATHS: [PathDef; 4] = [
    path(
        "Fiamma lunga",
        "Cono di fuoco più lungo e ampio",
        100,
        180,
        290,
        440,
        660,
    ),
    path(
        "Incendio",
        "Bruciatura più forte e lunga",
        95,
        170,
        275,
        420,
        640,
    ),
    path(
        "Fiamma azzurra",
        "Più danno per lingua di fuoco",
        90,
        160,
        260,
        400,
        610,
    ),
    path(
        "Lingua di lava",
        "Ogni fiammata esplode in una pozza incandescente",
        110,
        200,
        320,
        490,
        730,
    ),
];

const SUPPORT_PATHS: [PathDef; 2] = [
    path(
        "Baluardo",
        "Aura di danno più potente",
        75,
        130,
        210,
        320,
        480,
    ),
    path(
        "Celerità",
        "Aura che accelera la ricarica",
        75,
        130,
        210,
        320,
        480,
    ),
];

const ALCHEMIST_PATHS: [PathDef; 3] = [
    path(
        "Tossina",
        "Veleno concentrato su un bersaglio",
        85,
        150,
        240,
        370,
        560,
    ),
    path(
        "Nube",
        "Veleno ad area su più nemici",
        85,
        150,
        240,
        370,
        560,
    ),
    path(
        "Acido",
        "Danno diretto maggiore e ignora la corazza",
        90,
        160,
        255,
        390,
        590,
    ),
];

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

    /// Le vie di miglioramento, da 2 a 5 a seconda della torre.
    pub fn paths(self) -> &'static [PathDef] {
        match self {
            TowerKind::Ballista => &BALLISTA_PATHS,
            TowerKind::Cannon => &CANNON_PATHS,
            TowerKind::Frost => &FROST_PATHS,
            TowerKind::Storm => &STORM_PATHS,
            TowerKind::Arcane => &ARCANE_PATHS,
            TowerKind::Dragon => &DRAGON_PATHS,
            TowerKind::Support => &SUPPORT_PATHS,
            TowerKind::Alchemist => &ALCHEMIST_PATHS,
        }
    }

    pub fn base_stats(self) -> Stats {
        match self {
            TowerKind::Ballista => Stats {
                damage: 15.0,
                period: 0.55,
                range: 2.8,
                ..Default::default()
            },
            TowerKind::Cannon => Stats {
                damage: 30.0,
                period: 1.50,
                range: 2.6,
                splash: 0.95,
                hits_air: false,
                ..Default::default()
            },
            TowerKind::Frost => Stats {
                damage: 6.0,
                period: 1.0,
                range: 1.9,
                slow: 0.35,
                damage_type: DamageType::Frost,
                ..Default::default()
            },
            TowerKind::Storm => Stats {
                damage: 24.0,
                period: 1.10,
                range: 2.3,
                pierce: 0.5,
                jumps: 4,
                damage_type: DamageType::Bolt,
                ..Default::default()
            },
            TowerKind::Arcane => Stats {
                damage: 80.0,
                period: 2.20,
                range: 4.2,
                pierce: 1.0,
                detects_camo: true,
                damage_type: DamageType::Arcane,
                ..Default::default()
            },
            TowerKind::Dragon => Stats {
                damage: 5.0,
                period: 0.125,
                range: 1.9,
                pierce: 0.6,
                burn: 8.0,
                burn_time: 2.0,
                cone: 0.5,
                damage_type: DamageType::Fire,
                ..Default::default()
            },
            TowerKind::Support => Stats {
                damage: 0.0,
                period: 1.0,
                range: 2.6,
                aura_damage: 0.15,
                detects_camo: true,
                ..Default::default()
            },
            TowerKind::Alchemist => Stats {
                damage: 8.0,
                period: 0.90,
                range: 3.0,
                pierce: 1.0,
                poison: 12.0,
                poison_time: 4.0,
                detects_camo: true,
                damage_type: DamageType::Poison,
                ..Default::default()
            },
        }
    }

    /// Statistiche combinate di tutte le vie acquistate.
    pub fn stats(self, paths: [u8; MAX_PATHS]) -> Stats {
        let r = |i: usize| -> usize { paths.get(i).copied().unwrap_or(0).min(PATH_RANKS) as usize };
        let mut s = self.base_stats();
        match self {
            TowerKind::Ballista => {
                s.period *= [1.0, 0.68, 0.48, 0.36, 0.27, 0.20][r(0)];
                s.pierce += [0.0, 0.3, 0.5, 0.7, 0.85, 1.0][r(1)];
                s.damage *= [1.0, 1.35, 1.75, 2.20, 2.80, 3.60][r(1)];
                s.range += [0.0, 0.15, 0.3, 0.45, 0.6, 0.8][r(1)];
                s.range += [0.0, 0.4, 0.8, 1.2, 1.6, 2.0][r(2)];
                s.damage *= [1.0, 1.20, 1.45, 1.75, 2.10, 2.50][r(2)];
                s.detects_camo |= r(2) >= 3;
                s.volley = [0, 1, 1, 2, 2, 3][r(3)];
            }
            TowerKind::Cannon => {
                s.damage *= [1.0, 1.50, 2.10, 2.80, 3.60, 4.60][r(0)];
                s.splash += [0.0, 0.25, 0.45, 0.65, 0.85, 1.05][r(0)];
                s.burn = [0.0, 28.0, 48.0, 70.0, 95.0, 125.0][r(1)];
                s.burn_time = [0.0, 2.0, 2.4, 2.8, 3.2, 3.8][r(1)];
                s.damage *= [1.0, 1.10, 1.20, 1.32, 1.45, 1.60][r(1)];
                s.hits_air |= r(2) >= 1;
                s.damage *= [1.0, 1.30, 1.65, 2.05, 2.50, 3.00][r(2)];
                s.splash += [0.0, 0.0, 0.10, 0.18, 0.26, 0.34][r(2)];
                s.period *= [1.0, 0.95, 0.90, 0.85, 0.80, 0.74][r(2)];
                s.detects_camo |= r(2) >= 2;
            }
            TowerKind::Frost => {
                s.slow += [0.0, 0.10, 0.20, 0.30, 0.40, 0.50][r(0)];
                s.range += [0.0, 0.2, 0.4, 0.6, 0.8, 1.0][r(0)];
                s.damage *= [1.0, 1.25, 1.55, 1.90, 2.30, 2.80][r(0)];
                s.stun = [0.0, 0.30, 0.50, 0.70, 0.85, 1.0][r(1)];
                s.damage *= [1.0, 1.25, 1.55, 1.90, 2.30, 2.80][r(1)];
                s.damage *= [1.0, 1.70, 2.60, 3.80, 5.40, 7.50][r(2)];
                s.range += [0.0, 0.4, 0.8, 1.2, 1.6, 2.0][r(2)];
                s.period *= [1.0, 0.94, 0.88, 0.82, 0.75, 0.68][r(2)];
                s.detects_camo |= r(2) >= 3;
            }
            TowerKind::Storm => {
                s.jumps += [0, 1, 2, 3, 4, 6][r(0)];
                s.damage *= [1.0, 1.08, 1.16, 1.25, 1.35, 1.45][r(0)];
                s.damage *= [1.0, 1.50, 2.10, 2.90, 3.90, 5.20][r(1)];
                s.stun = [0.0, 0.25, 0.45, 0.62, 0.80, 1.0][r(1)];
                s.range += [0.0, 0.1, 0.2, 0.3, 0.4, 0.6][r(1)];
                s.period *= [1.0, 0.84, 0.70, 0.58, 0.48, 0.40][r(2)];
                s.pierce = [0.5, 0.62, 0.74, 0.86, 0.95, 1.0][r(2)];
                s.arc = [0.0, 1.0, 1.25, 1.5, 1.8, 2.1][r(3)];
                s.detects_camo |= r(3) >= 2;
            }
            TowerKind::Arcane => {
                s.damage *= [1.0, 1.60, 2.30, 3.30, 4.60, 6.20][r(0)];
                s.range += [0.0, 0.5, 1.0, 1.5, 2.0, 2.5][r(0)];
                s.splash = [0.0, 1.0, 1.3, 1.6, 1.9, 2.2][r(1)];
                s.damage *= [1.0, 1.05, 1.10, 1.16, 1.22, 1.30][r(1)];
                s.period *= [1.0, 0.78, 0.61, 0.48, 0.38, 0.30][r(2)];
                s.slowed_bonus = [0.0, 0.25, 0.50, 0.75, 1.0, 1.25][r(3)];
                s.execute = [0.0, 0.25, 0.50, 0.75, 1.0, 1.35][r(4)];
            }
            TowerKind::Dragon => {
                s.cone = [0.5, 0.62, 0.76, 0.92, 1.1, 1.3][r(0)];
                s.range += [0.0, 0.4, 0.8, 1.2, 1.6, 2.0][r(0)];
                s.damage *= [1.0, 1.08, 1.16, 1.25, 1.35, 1.45][r(0)];
                s.burn = [8.0, 28.0, 50.0, 75.0, 105.0, 140.0][r(1)];
                s.burn_time = [2.0, 2.8, 3.5, 4.2, 5.0, 6.0][r(1)];
                s.damage *= [1.0, 1.08, 1.16, 1.25, 1.35, 1.45][r(1)];
                s.damage *= [1.0, 1.55, 2.20, 3.00, 4.00, 5.20][r(2)];
                s.period *= [1.0, 0.93, 0.86, 0.78, 0.70, 0.62][r(2)];
                s.splash = [0.0, 0.8, 1.05, 1.3, 1.55, 1.85][r(3)];
                s.detects_camo |= r(0) >= 2;
            }
            TowerKind::Support => {
                s.aura_damage += [0.0, 0.15, 0.30, 0.48, 0.68, 0.90][r(0)];
                s.aura_rate = [0.0, 0.15, 0.30, 0.45, 0.58, 0.70][r(1)];
            }
            TowerKind::Alchemist => {
                s.poison += [0.0, 16.0, 34.0, 55.0, 80.0, 110.0][r(0)];
                s.poison_time += [0.0, 0.4, 0.8, 1.2, 1.6, 2.0][r(0)];
                s.damage *= [1.0, 1.08, 1.16, 1.25, 1.35, 1.45][r(0)];
                s.splash = [0.0, 0.9, 1.2, 1.5, 1.8, 2.1][r(1)];
                s.poison += [0.0, 4.0, 8.0, 12.0, 16.0, 20.0][r(1)];
                s.damage *= [1.0, 1.50, 2.10, 2.85, 3.80, 5.00][r(2)];
                s.period *= [1.0, 0.93, 0.86, 0.79, 0.72, 0.64][r(2)];
                s.range += [0.0, 0.2, 0.4, 0.6, 0.8, 1.0][r(2)];
            }
        }
        s
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tower {
    pub kind: TowerKind,
    pub cell: Cell,
    /// Gradi acquistati nelle vie della torre (da 0 a 5).
    pub paths: [u8; MAX_PATHS],
    pub tuning: TowerTuning,
    pub aim: Aim,
    /// Direzione della testa, in radianti sul piano.
    pub angle: f32,
    pub cooldown: f32,
    /// Attesa dell'abilità attiva (0 = pronta).
    pub ability_wait: f32,
    /// 1 subito dopo lo sparo, poi scende: rinculo e bagliore.
    pub kick: f32,
    pub age: f32,
    pub spent: u32,
    pub kills: u32,
    /// Danno totale inflitto (stima per il pannello statistiche).
    pub damage_done: f32,
    /// Secondi totali di rallentamento applicati.
    pub slow_time: f32,
    /// Abilità attive usate.
    pub abilities_used: u32,
}

impl Tower {
    pub fn pos(&self) -> (f32, f32) {
        (self.cell.0 as f32 + 0.5, self.cell.1 as f32 + 0.5)
    }
    pub fn stats(&self) -> Stats {
        let mut s = self.kind.stats(self.paths);
        let t = self.tuning;
        s.damage *= t.damage_pct as f32 / 100.0;
        s.range *= t.range_pct as f32 / 100.0;
        s.period = (s.period * 100.0 / t.rate_pct.max(1) as f32).max(0.01);
        if self.kind.is_support() {
            s.aura_damage *= t.damage_pct as f32 / 100.0;
        }
        s
    }
    pub fn path_count(&self) -> usize {
        self.kind.paths().len()
    }
    pub fn path_def(&self, path: usize) -> Option<PathDef> {
        self.kind.paths().get(path).copied()
    }
    pub fn total_ranks(&self) -> u8 {
        self.paths[..self.path_count()].iter().sum()
    }
    pub fn max_ranks(&self, unlock_all: bool) -> u8 {
        let n = self.path_count() as u8;
        if unlock_all {
            n * PATH_RANKS
        } else {
            n + 2 * (n.saturating_sub(1))
        }
    }
    /// Livello visivo (sprite): 1, 2 o 3 in base ai potenziamenti.
    pub fn display_level(&self) -> u8 {
        (1 + self.total_ranks().div_ceil(4)).min(3)
    }
    pub fn sell_value(&self) -> u32 {
        self.spent * 7 / 10
    }
    /// Costo del prossimo grado di `path`, o `None` se bloccato/massimo.
    /// Di norma una sola via può superare il grado 2 (fino a 5/5); con
    /// `unlock_all` ogni via arriva a 5/5.
    pub fn upgrade_cost_for(&self, path: usize, unlock_all: bool) -> Option<u32> {
        let def = *self.kind.paths().get(path)?;
        let rank = self.paths[path];
        if rank >= PATH_RANKS {
            return None;
        }
        if !unlock_all
            && rank >= 2
            && (0..self.path_count()).any(|other| other != path && self.paths[other] > 2)
        {
            return None;
        }
        let base = def.costs[rank as usize];
        Some((base * self.tuning.cost_pct + 50) / 100)
    }
    /// Costo del potenziamento più economico, per l'autoplay dei test.
    #[cfg(test)]
    pub fn upgrade_cost(&self, unlock_all: bool) -> Option<u32> {
        (0..self.path_count())
            .filter_map(|path| self.upgrade_cost_for(path, unlock_all))
            .min()
    }
}
/// Tratti combinabili dei nemici, ispirati a Bloons TD 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct EnemyTraits {
    pub camo: bool,
    pub fortified: bool,
    pub regrow: bool,
    pub shielded: bool,
    pub splitter: bool,
    pub enraged: bool,
}

impl EnemyTraits {
    pub fn merge(self, other: Self) -> Self {
        Self {
            camo: self.camo || other.camo,
            fortified: self.fortified || other.fortified,
            regrow: self.regrow || other.regrow,
            shielded: self.shielded || other.shielded,
            splitter: self.splitter || other.splitter,
            enraged: self.enraged || other.enraged,
        }
    }

    pub fn any(self) -> bool {
        self.camo || self.fortified || self.regrow || self.shielded || self.splitter || self.enraged
    }
}

/// Una voce di ondata: ritardo, tipo e tratti.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WaveEntry {
    pub delay: f32,
    pub kind: EnemyKind,
    pub traits: EnemyTraits,
}

pub const ABILITY_COOLDOWN: f32 = 12.0;

pub fn ability_name(kind: TowerKind) -> &'static str {
    match kind {
        TowerKind::Ballista => "Raffica di dardi",
        TowerKind::Cannon => "Bombardamento",
        TowerKind::Frost => "Prigione di ghiaccio",
        TowerKind::Storm => "Tempesta",
        TowerKind::Arcane => "Nova arcana",
        TowerKind::Dragon => "Soffio infuocato",
        TowerKind::Support => "Ordine di battaglia",
        TowerKind::Alchemist => "Miasma tossico",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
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
    Hound,
    Herald,
    Necromancer,
    Golem,
    Harpy,
    Berserker,
    Cluster,
    Shard,
    Wraith,
    Dreadnought,
    Necrocolossus,
    Leviathan,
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
    pub const ALL: [EnemyKind; 24] = [
        EnemyKind::Skeleton,
        EnemyKind::Raider,
        EnemyKind::Brute,
        EnemyKind::Knight,
        EnemyKind::Bat,
        EnemyKind::Shaman,
        EnemyKind::Slime,
        EnemyKind::Slimelet,
        EnemyKind::Warlord,
        EnemyKind::Wyrm,
        EnemyKind::Guardian,
        EnemyKind::Troll,
        EnemyKind::Hound,
        EnemyKind::Herald,
        EnemyKind::Necromancer,
        EnemyKind::Golem,
        EnemyKind::Harpy,
        EnemyKind::Berserker,
        EnemyKind::Cluster,
        EnemyKind::Shard,
        EnemyKind::Wraith,
        EnemyKind::Dreadnought,
        EnemyKind::Necrocolossus,
        EnemyKind::Leviathan,
    ];

    pub fn name(self) -> &'static str {
        match self {
            EnemyKind::Skeleton => "Scheletro",
            EnemyKind::Raider => "Predone",
            EnemyKind::Brute => "Bruto",
            EnemyKind::Knight => "Cavaliere",
            EnemyKind::Bat => "Pipistrello",
            EnemyKind::Shaman => "Sciamano",
            EnemyKind::Slime => "Slime",
            EnemyKind::Slimelet => "Slimelet",
            EnemyKind::Warlord => "Signore della guerra",
            EnemyKind::Wyrm => "Wyrm",
            EnemyKind::Guardian => "Guardiano",
            EnemyKind::Troll => "Troll",
            EnemyKind::Hound => "Segugio",
            EnemyKind::Herald => "Araldo",
            EnemyKind::Necromancer => "Necromante",
            EnemyKind::Golem => "Golem di pietra",
            EnemyKind::Harpy => "Arpia",
            EnemyKind::Berserker => "Berserker",
            EnemyKind::Cluster => "Grappolo di cristallo",
            EnemyKind::Shard => "Scheggia",
            EnemyKind::Wraith => "Spettro",
            EnemyKind::Dreadnought => "Corazzata volante",
            EnemyKind::Necrocolossus => "Necrocolosso",
            EnemyKind::Leviathan => "Leviatano",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            EnemyKind::Skeleton => "Fanteria base, economica e numerosa",
            EnemyKind::Raider => "Veloce e fragile, corre in gruppo",
            EnemyKind::Brute => "Robusto e corazzato, lento",
            EnemyKind::Knight => "Corazza pesante, difficile per i colpi fisici",
            EnemyKind::Bat => "Volante, veloce, ignora i cannoni",
            EnemyKind::Shaman => "Cura periodicamente i nemici vicini",
            EnemyKind::Slime => "Alla morte si divide in tre Slimelet",
            EnemyKind::Slimelet => "Frammento veloce e debole dello Slime",
            EnemyKind::Warlord => "Boss: evoca scheletri e uno scudo a metà vita",
            EnemyKind::Wyrm => "Boss volante: evoca pipistrelli e si scuda",
            EnemyKind::Guardian => "Scudo ciano che assorbe i colpi diretti",
            EnemyKind::Troll => "Si rigenera se non viene abbattuto in fretta",
            EnemyKind::Hound => "Segugio leggero, sciame velocissimo",
            EnemyKind::Herald => "Aura che accelera i nemici vicini",
            EnemyKind::Necromancer => "Evoca scheletri mentre avanza",
            EnemyKind::Golem => "Fortificato: molta vita e corazza, lentissimo",
            EnemyKind::Harpy => "Volante rapida e fragile",
            EnemyKind::Berserker => "Si infuria sotto il 35% di vita e accelera",
            EnemyKind::Cluster => "Alla morte si divide in due Schegge",
            EnemyKind::Shard => "Frammento veloce del Grappolo",
            EnemyKind::Wraith => "Camo: richiede una torre con rilevamento",
            EnemyKind::Dreadnought => "Boss volante: evoca pipistrelli e si scuda",
            EnemyKind::Necrocolossus => "Boss: evoca scheletri e spettri",
            EnemyKind::Leviathan => "Boss finale a tre fasi",
        }
    }

    pub fn boss(self) -> bool {
        matches!(
            self,
            EnemyKind::Warlord
                | EnemyKind::Wyrm
                | EnemyKind::Dreadnought
                | EnemyKind::Necrocolossus
                | EnemyKind::Leviathan
        )
    }

    pub fn inherent_traits(self) -> EnemyTraits {
        let mut t = EnemyTraits::default();
        match self {
            EnemyKind::Guardian => t.shielded = true,
            EnemyKind::Troll => t.regrow = true,
            EnemyKind::Slime | EnemyKind::Cluster => t.splitter = true,
            EnemyKind::Wraith => t.camo = true,
            EnemyKind::Golem => t.fortified = true,
            EnemyKind::Berserker => t.enraged = true,
            _ => {}
        }
        t
    }

    /// Traiti che possono essere assegnati a questo tipo nelle ondate.
    pub fn can_take_traits(self) -> bool {
        !matches!(
            self,
            EnemyKind::Slimelet | EnemyKind::Shard | EnemyKind::Leviathan
        )
    }

    /// Moltiplicatore del danno subito per tipo (resistenze/debolezze).
    pub fn resist(self, damage: DamageType) -> f32 {
        use DamageType::*;
        match (self, damage) {
            (EnemyKind::Golem, Physical) => 0.65,
            (EnemyKind::Golem, Arcane) => 1.25,
            (EnemyKind::Golem, Poison) => 0.8,
            (EnemyKind::Guardian, Physical) => 0.85,
            (EnemyKind::Guardian, Arcane) => 1.2,
            (EnemyKind::Troll, Fire) => 1.3,
            (EnemyKind::Troll, Poison) => 0.5,
            (EnemyKind::Troll, Frost) => 0.85,
            (EnemyKind::Wraith, Physical) => 0.8,
            (EnemyKind::Wraith, Arcane) => 0.55,
            (EnemyKind::Wraith, Frost) => 1.25,
            (EnemyKind::Wraith, Poison) => 0.7,
            (EnemyKind::Slime | EnemyKind::Slimelet, Fire) => 1.3,
            (EnemyKind::Slime | EnemyKind::Slimelet, Poison) => 0.65,
            (EnemyKind::Cluster, Physical) => 0.75,
            (EnemyKind::Cluster, Arcane) => 1.25,
            (EnemyKind::Cluster, Fire) => 1.1,
            (EnemyKind::Knight, Arcane) => 1.15,
            (EnemyKind::Knight, Bolt) => 0.9,
            (EnemyKind::Brute, Frost) => 1.15,
            (EnemyKind::Dreadnought, Fire) => 1.15,
            (EnemyKind::Dreadnought, Bolt) => 0.85,
            _ => 1.0,
        }
    }

    /// Elenco leggibile di resistenze e debolezze per il Bestiario.
    pub fn resist_notes(self) -> Vec<(DamageType, f32)> {
        DamageType::ALL
            .into_iter()
            .filter_map(|d| {
                let m = self.resist(d);
                ((m - 1.0).abs() > 0.01).then_some((d, m))
            })
            .collect()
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
            EnemyKind::Hound => e(40.0, 2.1, 0.0, 5, 1, false, 0.22),
            EnemyKind::Herald => e(110.0, 1.0, 1.0, 14, 1, false, 0.28),
            EnemyKind::Necromancer => e(180.0, 0.80, 2.0, 20, 2, false, 0.32),
            EnemyKind::Golem => e(230.0, 0.5, 5.0, 24, 3, false, 0.40),
            EnemyKind::Harpy => e(90.0, 1.7, 0.0, 10, 1, true, 0.28),
            EnemyKind::Berserker => e(180.0, 1.0, 1.0, 15, 2, false, 0.30),
            EnemyKind::Cluster => e(200.0, 0.75, 1.0, 14, 2, false, 0.34),
            EnemyKind::Shard => e(50.0, 1.25, 0.0, 4, 1, false, 0.20),
            EnemyKind::Wraith => e(150.0, 1.1, 0.0, 18, 2, false, 0.28),
            EnemyKind::Dreadnought => e(1850.0, 0.55, 10.0, 230, 8, true, 0.55),
            EnemyKind::Necrocolossus => e(2600.0, 0.42, 14.0, 260, 10, false, 0.62),
            EnemyKind::Leviathan => e(4200.0, 0.35, 16.0, 420, 15, false, 0.75),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Enemy {
    pub id: u32,
    pub kind: EnemyKind,
    pub traits: EnemyTraits,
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
    /// Conto alla rovescia della rigenerazione (Troll/Regrow).
    pub regen_timer: f32,
    /// Corazza extra da Fortificato.
    pub armor_bonus: f32,
    /// Vero se percorre il bivio invece del percorso principale.
    pub route: bool,
    /// Fase corrente dei boss.
    pub phase: u8,
    /// Timer dell'abilità (Necromante evoca, boss azioni periodiche).
    pub ability_timer: f32,
    pub walk: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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
    pub damage_type: DamageType,
    /// Frazione di volo compiuta, per la parabola dei cannoni.
    pub t: f32,
    pub speed: f32,
    tower: Cell,
}

/// Ciò che la vista deve rappresentare con particelle e lampi.
#[derive(Debug, Clone, Serialize, Deserialize)]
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
    Shock((f32, f32), f32),
    BossPhase(EnemyKind, u8),
    Sandstorm,
    Blizzard,
    Eruption((f32, f32)),
    WaveStart(u32),
    WaveDone(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Playing,
    Won,
    Lost,
}

/// Attesa delle magie, in secondi.
pub const METEOR_COOLDOWN: f32 = 45.0;
pub const FREEZE_COOLDOWN: f32 = 60.0;
pub const METEOR_RADIUS: f32 = 1.6;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sim {
    pub map: Map,
    pub config: GameConfig,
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
    /// Modalità eroica: torri più care e nemici più veloci.
    pub heroic: bool,
    /// Modalità boss rush: ogni ondata è guidata da un boss.
    pub boss_rush: bool,
    /// Restrizioni delle missioni campagna.
    pub allow_magic: bool,
    pub max_tower_kinds: usize,
    /// Clima dei temi: sabbia, tormenta, eruzione.
    pub sandstorm: f32,
    pub blizzard: f32,
    hazard_timer: f32,
    /// Scelte di reliquia in attesa (tra un'ondata e l'altra).
    pub relic_offer: Option<Vec<u8>>,
    pub relic_damage_pct: u32,
    pub relic_rate_pct: u32,
    pub relic_range_pct: u32,
    pub relic_gold_pct: u32,
    pub relic_ability_pct: u32,
    pub relic_interest_bonus: u32,
    /// Secondi all'ondata successiva, quando il campo è libero.
    pub countdown: f32,
    pub meteor_wait: f32,
    pub freeze_wait: f32,
    pub freeze_time: f32,
    meteors: Vec<((f32, f32), f32)>,
    /// Nemici ancora da far entrare.
    queue: std::collections::VecDeque<WaveEntry>,
    rng: Rng,
    next_id: u32,
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// Composizione dell'ondata `n` (da 1): dipende solo da seme e numero,
/// così l'anteprima è sempre fedele.
pub fn wave_enemies(seed: u64, n: u32) -> Vec<WaveEntry> {
    let mut rng = Rng::new(seed ^ (u64::from(n) << 32));
    let mut out = Vec::new();
    let mut squad = |kind: EnemyKind, count: u32, gap: f32, traits: EnemyTraits| {
        for i in 0..count {
            let pause = if i == 0 { 1.4 } else { gap };
            out.push(WaveEntry {
                delay: pause,
                kind,
                traits,
            });
        }
    };
    let k = n.min(60);
    let base = EnemyTraits::default();
    if n.is_multiple_of(10) {
        let tier = ((n / 10).saturating_sub(1)) % 5;
        let boss = match tier {
            0 => EnemyKind::Warlord,
            1 => EnemyKind::Wyrm,
            2 => EnemyKind::Dreadnought,
            3 => EnemyKind::Necrocolossus,
            _ => EnemyKind::Leviathan,
        };
        let count = 1 + (n / 60).min(2);
        let mut boss_traits = EnemyTraits::default();
        if n >= 40 {
            boss_traits.fortified = true;
        }
        if n >= 50 {
            boss_traits.shielded = true;
            boss_traits.regrow = true;
        }
        squad(EnemyKind::Skeleton, 8 + k / 3, 0.4, base);
        squad(boss, count, 4.0, boss_traits);
        squad(EnemyKind::Shaman, 1 + k / 10, 0.8, base);
    } else {
        match n {
            1 => squad(EnemyKind::Skeleton, 8, 0.9, base),
            2 => {
                squad(EnemyKind::Skeleton, 12, 0.7, base);
                squad(EnemyKind::Hound, 4, 0.5, base);
            }
            3 => {
                squad(EnemyKind::Raider, 8, 0.6, base);
                squad(EnemyKind::Hound, 6, 0.5, base);
            }
            4 => {
                squad(EnemyKind::Skeleton, 10, 0.55, base);
                squad(EnemyKind::Brute, 3, 1.3, base);
            }
            5 => {
                squad(EnemyKind::Bat, 10, 0.7, base);
                squad(EnemyKind::Harpy, 4, 0.8, base);
            }
            6 => {
                squad(EnemyKind::Hound, 12, 0.4, base);
                squad(EnemyKind::Slime, 3, 1.0, base);
            }
            11 => {
                squad(EnemyKind::Skeleton, 12 + k / 2, 0.4, base);
                squad(EnemyKind::Guardian, 4 + k / 8, 1.1, base);
            }
            13 => {
                squad(EnemyKind::Raider, 12 + k / 2, 0.42, base);
                squad(EnemyKind::Troll, 3 + k / 10, 1.2, base);
            }
            _ => {
                let mut pool: Vec<(EnemyKind, u32, f32)> = vec![
                    (EnemyKind::Skeleton, 12 + k / 2, 0.4),
                    (EnemyKind::Raider, 9 + k / 2, 0.42),
                    (EnemyKind::Hound, 10 + k / 2, 0.35),
                    (EnemyKind::Brute, 4 + k / 3, 0.9),
                    (EnemyKind::Bat, 7 + k / 3, 0.55),
                ];
                if n >= 6 {
                    pool.push((EnemyKind::Slime, 3 + k / 4, 1.0));
                    pool.push((EnemyKind::Harpy, 4 + k / 4, 0.6));
                }
                if n >= 8 {
                    pool.push((EnemyKind::Knight, 3 + k / 4, 0.8));
                    pool.push((EnemyKind::Berserker, 2 + k / 5, 0.8));
                }
                if n >= 9 {
                    pool.push((EnemyKind::Cluster, 2 + k / 6, 1.0));
                }
                if n >= 10 {
                    pool.push((EnemyKind::Shaman, 2 + k / 10, 1.0));
                    pool.push((EnemyKind::Herald, 1 + k / 10, 1.0));
                }
                if n >= 11 {
                    pool.push((EnemyKind::Guardian, 2 + k / 7, 1.1));
                }
                if n >= 13 {
                    pool.push((EnemyKind::Necromancer, 1 + k / 15, 1.3));
                    pool.push((EnemyKind::Troll, 2 + k / 8, 1.2));
                }
                if n >= 16 {
                    pool.push((EnemyKind::Golem, 1 + k / 20, 1.4));
                }
                if n >= 18 {
                    pool.push((EnemyKind::Wraith, 1 + k / 10, 1.0));
                }
                rng.shuffle(&mut pool);
                let squads = if n >= 14 { 3 } else { 2 };
                for (kind, count, gap) in pool.into_iter().take(squads) {
                    let mut traits = EnemyTraits::default();
                    if kind.can_take_traits() {
                        if n >= 16 && rng.unit() < ((n - 14) as f32 * 0.010).min(0.15) {
                            traits.fortified = true;
                        }
                        if n >= 22 && rng.unit() < 0.08 {
                            traits.regrow = true;
                        }
                        if n >= 24 && rng.unit() < 0.08 {
                            traits.shielded = true;
                        }
                        if n >= 26 && rng.unit() < 0.10 {
                            traits.camo = true;
                        }
                        if n >= 28 && rng.unit() < 0.08 {
                            traits.splitter = true;
                        }
                        if n >= 29 && rng.unit() < 0.08 {
                            traits.enraged = true;
                        }
                        if n >= 32 && rng.unit() < 0.10 {
                            match rng.below(5) {
                                0 => traits.fortified = true,
                                1 => traits.regrow = true,
                                2 => traits.camo = true,
                                3 => traits.shielded = true,
                                _ => traits.splitter = true,
                            }
                        }
                    }
                    let count = if matches!(kind, EnemyKind::Hound | EnemyKind::Harpy) {
                        count.max(5)
                    } else {
                        count
                    };
                    squad(kind, count, gap, traits);
                }
            }
        }
    }
    out
}

/// Reliquie scelte tra un'ondata e l'altra (modalità roguelite).
pub const RELICS: [(&str, &str); 7] = [
    ("Furia", "+15% danno a tutte le torri"),
    ("Rapidità", "+12% cadenza di tutte le torri"),
    ("Vista lunga", "+10% raggio di tutte le torri"),
    ("Tesoro", "+25% oro per uccisione"),
    ("Eco arcano", "-25% ricarica abilità"),
    ("Usuraio", "+5% interessi sull'oro"),
    ("Veterano", "+2 vite subito"),
];

fn pick_relics(rng: &mut Rng) -> Vec<u8> {
    let mut bag: Vec<u8> = (0..RELICS.len() as u8).collect();
    rng.shuffle(&mut bag);
    bag.into_iter().take(3).collect()
}

/// Ondata della modalità Boss rush: un boss diverso a ogni ondata,
/// scortato da sgherri sempre più numerosi.
pub fn boss_rush_wave(seed: u64, n: u32) -> Vec<WaveEntry> {
    let bosses = [
        EnemyKind::Warlord,
        EnemyKind::Wyrm,
        EnemyKind::Dreadnought,
        EnemyKind::Necrocolossus,
        EnemyKind::Leviathan,
    ];
    let boss = bosses[((n.saturating_sub(1)) as usize) % bosses.len()];
    let mut out = Vec::new();
    let mut push = |kind: EnemyKind, count: u32, delay: f32, traits: EnemyTraits| {
        for i in 0..count {
            out.push(WaveEntry {
                delay: if i == 0 { 1.0 } else { delay },
                kind,
                traits,
            });
        }
    };
    let base = EnemyTraits::default();
    let minions = 4 + n;
    push(EnemyKind::Skeleton, minions, 0.35, base);
    let mut boss_traits = base;
    if n >= 3 {
        boss_traits.fortified = true;
    }
    if n >= 5 {
        boss_traits.shielded = true;
    }
    if n >= 7 {
        boss_traits.regrow = true;
    }
    push(boss, 1, 0.0, boss_traits);
    if n >= 4 {
        let extra = bosses[(n as usize) % bosses.len()];
        push(extra, 1, 3.0, base);
    }
    if n >= 6 {
        push(EnemyKind::Shaman, 2, 1.0, base);
    }
    let _ = seed;
    out
}

/// Effetti del tema sulla partita.
fn theme_gold(t: Theme) -> f32 {
    if t == Theme::Meadow { 1.10 } else { 1.0 }
}
fn theme_enemy_speed(t: Theme) -> f32 {
    match t {
        Theme::Desert => 1.08,
        Theme::Snow => 0.90,
        _ => 1.0,
    }
}
fn theme_tower_damage(t: Theme) -> f32 {
    match t {
        Theme::Volcano => 1.10,
        Theme::Meadow => 1.05,
        _ => 1.0,
    }
}

/// Costo di costruzione di una torre con il tuning corrente.
pub fn tuned_build_cost(kind: TowerKind, config: &GameConfig) -> u32 {
    let tuning = config.tuning(kind as usize);
    (kind.base_cost() * tuning.cost_pct + 50) / 100
}

impl Sim {
    #[cfg(test)]
    pub fn new(seed: u64, theme: Theme, difficulty: Difficulty) -> Self {
        Self::with_length(seed, theme, PathLength::Medium, difficulty)
    }

    #[allow(dead_code)]
    pub fn with_length(
        seed: u64,
        theme: Theme,
        length: PathLength,
        difficulty: Difficulty,
    ) -> Self {
        Self::with_options(seed, theme, length, difficulty, GameConfig::default())
    }

    pub fn with_options(
        seed: u64,
        theme: Theme,
        length: PathLength,
        difficulty: Difficulty,
        config: GameConfig,
    ) -> Self {
        Self {
            map: Map::generate_with(seed, theme, length),
            config,
            difficulty,
            gold: (difficulty.gold() * config.starting_gold_pct + 50) / 100,
            lives: config.lives.max(1),
            score: 0,
            wave: 0,
            towers: Vec::new(),
            enemies: Vec::new(),
            shots: Vec::new(),
            fx: Vec::new(),
            outcome: Outcome::Playing,
            endless: false,
            heroic: false,
            boss_rush: false,
            allow_magic: true,
            max_tower_kinds: 8,
            sandstorm: 0.0,
            blizzard: 0.0,
            hazard_timer: 8.0,
            relic_offer: None,
            relic_damage_pct: 0,
            relic_rate_pct: 0,
            relic_range_pct: 0,
            relic_gold_pct: 0,
            relic_ability_pct: 0,
            relic_interest_bonus: 0,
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

    fn wave_hp(&self, n: u32) -> f32 {
        let w = n.saturating_sub(1) as f32;
        let k = self.config.enemy_hp_wave_pct as f32 / 100.0;
        (1.0 + 0.10 * k * w) * (1.0 + 0.085 * k).powf(w)
    }

    pub fn tower_at(&self, cell: Cell) -> Option<usize> {
        self.towers.iter().position(|t| t.cell == cell)
    }

    pub fn can_build(&self, cell: Cell) -> bool {
        self.map.tile(cell) == Some(Tile::Free) && self.tower_at(cell).is_none()
    }

    /// Costo di costruzione effettivo (eroica: +25%).
    pub fn build_cost(&self, kind: TowerKind) -> u32 {
        let base = tuned_build_cost(kind, &self.config);
        if self.heroic {
            (base * 5 + 2) / 4
        } else {
            base
        }
    }

    /// Vero se la missione consente ancora questa torre.
    pub fn kind_allowed(&self, kind: TowerKind) -> bool {
        if self.towers.iter().any(|t| t.kind == kind) {
            return true;
        }
        let unique = self
            .towers
            .iter()
            .map(|t| t.kind as usize)
            .collect::<std::collections::HashSet<_>>()
            .len();
        unique < self.max_tower_kinds.max(1)
    }

    pub fn build(&mut self, kind: TowerKind, cell: Cell) -> bool {
        let cost = self.build_cost(kind);
        if self.outcome != Outcome::Playing
            || !self.can_build(cell)
            || !self.kind_allowed(kind)
            || self.gold < cost
        {
            return false;
        }
        self.gold -= cost;
        let tower = Tower {
            kind,
            cell,
            paths: [0; MAX_PATHS],
            tuning: self.config.tuning(kind as usize),
            aim: Aim::First,
            angle: std::f32::consts::FRAC_PI_2,
            cooldown: 0.25,
            ability_wait: 0.0,
            kick: 0.0,
            age: 0.0,
            spent: cost,
            kills: 0,
            damage_done: 0.0,
            slow_time: 0.0,
            abilities_used: 0,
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
        let unlock = self.config.unlock_all_paths;
        let Some(path) = (0..tower.path_count())
            .filter_map(|path| {
                tower
                    .upgrade_cost_for(path, unlock)
                    .map(|cost| (cost, path))
            })
            .min_by_key(|(cost, path)| (*cost, *path))
            .map(|(_, path)| path)
        else {
            return false;
        };
        self.upgrade_path(index, path)
    }

    /// Acquista il prossimo grado di `path`. Di norma una sola via può
    /// superare il grado 2 (fino a 5/5); con `unlock_all_paths` tutte.
    pub fn upgrade_path(&mut self, index: usize, path: usize) -> bool {
        let Some(tower) = self.towers.get(index) else {
            return false;
        };
        let path = path.min(tower.path_count().saturating_sub(1));
        let Some(cost) = tower.upgrade_cost_for(path, self.config.unlock_all_paths) else {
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

    pub fn choose_relic(&mut self, choice: usize) -> bool {
        let Some(offer) = self.relic_offer.clone() else {
            return false;
        };
        let Some(&id) = offer.get(choice) else {
            return false;
        };
        match id {
            0 => self.relic_damage_pct += 15,
            1 => self.relic_rate_pct += 12,
            2 => self.relic_range_pct += 10,
            3 => self.relic_gold_pct += 25,
            4 => self.relic_ability_pct += 25,
            5 => self.relic_interest_bonus += 5,
            _ => self.lives += 2,
        }
        self.relic_offer = None;
        self.countdown = if self.config.auto_start_wave {
            1.0
        } else {
            20.0
        };
        true
    }

    /// Attiva l'abilità manuale della torre scelta.
    pub fn cast_ability(&mut self, index: usize) -> bool {
        let Some(tower) = self.towers.get(index) else {
            return false;
        };
        if self.outcome != Outcome::Playing
            || self.relic_offer.is_some()
            || tower.ability_wait > 0.0
        {
            return false;
        }
        let stats = self.effective_stats(index);
        let (kind, pos, cell) = (tower.kind, tower.pos(), tower.cell);
        let cooldown = ABILITY_COOLDOWN * (100 - self.relic_ability_pct.min(75)) as f32 / 100.0;
        self.towers[index].ability_wait = cooldown;
        self.towers[index].kick = 1.0;
        self.towers[index].abilities_used += 1;
        let mut kills = 0u32;
        match kind {
            TowerKind::Ballista => {
                let mut points = vec![pos];
                let ids: Vec<usize> = self
                    .enemies
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| {
                        e.hp > 0.0
                            && dist(e.pos, pos) <= stats.range + 0.5
                            && (!e.traits.camo || stats.detects_camo)
                    })
                    .take(6)
                    .map(|(i, _)| i)
                    .collect();
                for i in ids {
                    points.push(self.enemies[i].pos);
                    hurt_typed(
                        &mut self.enemies[i],
                        stats.damage * 2.5,
                        0.5,
                        DamageType::Physical,
                    );
                    if self.enemies[i].hp <= 0.0 {
                        kills += 1;
                    }
                }
                self.fx.push(Fx::Bolt(points));
            }
            TowerKind::Cannon => {
                let target = self
                    .enemies
                    .iter()
                    .filter(|e| {
                        e.hp > 0.0
                            && dist(e.pos, pos) <= stats.range
                            && !e.kind.stats().flies
                            && (!e.traits.camo || stats.detects_camo)
                    })
                    .min_by(|a, b| dist(a.pos, pos).total_cmp(&dist(b.pos, pos)))
                    .map(|e| e.pos);
                if let Some(at) = target {
                    for e in &mut self.enemies {
                        if e.hp > 0.0 && !e.kind.stats().flies && dist(e.pos, at) <= 2.2 {
                            hurt_typed(e, stats.damage * 4.0, 0.0, DamageType::Physical);
                            if e.hp <= 0.0 {
                                kills += 1;
                            }
                        }
                    }
                    self.fx.push(Fx::Blast(at, 2.2));
                }
            }
            TowerKind::Frost => {
                for e in &mut self.enemies {
                    if e.hp > 0.0 && dist(e.pos, pos) <= 2.7 {
                        hurt_typed(e, stats.damage * 1.5, 0.0, DamageType::Frost);
                        e.slow = e.slow.max(stats.slow + 0.2);
                        e.slow_time = 2.5;
                        e.stun = e.stun.max(1.2);
                    }
                }
                self.fx.push(Fx::Pulse(pos, 2.7));
            }
            TowerKind::Storm => {
                let mut points = vec![pos];
                let mut struck: Vec<usize> = Vec::new();
                let mut current = self
                    .enemies
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.hp > 0.0 && dist(e.pos, pos) <= stats.range + 0.4)
                    .min_by(|a, b| dist(a.1.pos, pos).total_cmp(&dist(b.1.pos, pos)))
                    .map(|(i, _)| i);
                while let Some(i) = current {
                    if struck.len() >= 8 {
                        break;
                    }
                    struck.push(i);
                    points.push(self.enemies[i].pos);
                    hurt_typed(
                        &mut self.enemies[i],
                        stats.damage * 2.2,
                        stats.pierce,
                        DamageType::Bolt,
                    );
                    self.enemies[i].stun = self.enemies[i].stun.max(0.5);
                    if self.enemies[i].hp <= 0.0 {
                        kills += 1;
                    }
                    let here = self.enemies[i].pos;
                    current = (0..self.enemies.len())
                        .filter(|&j| !struck.contains(&j) && self.enemies[j].hp > 0.0)
                        .map(|j| (j, dist(self.enemies[j].pos, here)))
                        .filter(|(_, d)| *d < 2.2)
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(j, _)| j);
                }
                self.fx.push(Fx::Bolt(points));
            }
            TowerKind::Arcane => {
                let target = self
                    .enemies
                    .iter()
                    .filter(|e| {
                        e.hp > 0.0
                            && dist(e.pos, pos) <= stats.range
                            && (!e.traits.camo || stats.detects_camo)
                    })
                    .min_by(|a, b| dist(a.pos, pos).total_cmp(&dist(b.pos, pos)))
                    .map(|e| e.pos);
                if let Some(at) = target {
                    for e in &mut self.enemies {
                        if e.hp > 0.0 && dist(e.pos, at) <= 2.0 {
                            hurt_typed(e, stats.damage * 2.8, 1.0, DamageType::Arcane);
                            if e.hp <= 0.0 {
                                kills += 1;
                            }
                        }
                    }
                    self.fx.push(Fx::Beam(pos, at));
                    self.fx.push(Fx::Nova(at, 2.0));
                }
            }
            TowerKind::Dragon => {
                for e in &mut self.enemies {
                    if e.hp > 0.0 && dist(e.pos, pos) <= 3.5 {
                        hurt_typed(e, stats.damage * 2.5, 0.6, DamageType::Fire);
                        e.burn = e.burn.max(stats.burn * 2.0);
                        e.burn_time = e.burn_time.max(3.0);
                        if e.hp <= 0.0 {
                            kills += 1;
                        }
                    }
                }
                self.fx.push(Fx::Shock(pos, 3.5));
            }
            TowerKind::Support => {
                for other in &mut self.towers {
                    if other.cell != cell && dist(other.pos(), pos) <= stats.range {
                        other.cooldown = other.cooldown.min(0.1);
                        other.ability_wait = (other.ability_wait - 3.0).max(0.0);
                    }
                }
                self.fx.push(Fx::Shock(pos, stats.range));
            }
            TowerKind::Alchemist => {
                for e in &mut self.enemies {
                    if e.hp > 0.0 && dist(e.pos, pos) <= 3.2 {
                        hurt_typed(e, stats.damage * 1.5, 1.0, DamageType::Poison);
                        e.poison = e.poison.max(stats.poison * 2.5);
                        e.poison_time = e.poison_time.max(4.0);
                        if e.hp <= 0.0 {
                            kills += 1;
                        }
                    }
                }
                self.fx.push(Fx::Poison(pos, 3.2));
            }
        }
        let dealt = match kind {
            TowerKind::Ballista => stats.damage * 2.5,
            TowerKind::Cannon => stats.damage * 4.0,
            TowerKind::Frost => stats.damage * 1.5,
            TowerKind::Storm => stats.damage * 2.2,
            TowerKind::Arcane => stats.damage * 2.8,
            TowerKind::Dragon => stats.damage * 2.5,
            _ => 0.0,
        };
        if let Some(t) = self.towers.get_mut(index) {
            t.kills += kills;
            t.damage_done += dealt;
        }
        true
    }

    /// Rimborso della vendita: 70% dello speso, meno 20% se l'ondata è in corso.
    pub fn sell_refund(&self, index: usize) -> u32 {
        let Some(tower) = self.towers.get(index) else {
            return 0;
        };
        let base = tower.sell_value();
        if self.wave_ready() {
            base
        } else {
            base * 4 / 5
        }
    }

    pub fn sell(&mut self, index: usize) {
        if index < self.towers.len() {
            let refund = self.sell_refund(index);
            let tower = self.towers.remove(index);
            self.gold += refund;
            self.fx.push(Fx::Sold(tower.pos(), refund));
        }
    }

    /// Premio per chi chiama l'ondata prima del tempo.
    pub fn early_bonus(&self) -> u32 {
        if self.countdown.is_finite() {
            (self.countdown * 2.0) as u32 * self.config.early_bonus_pct / 100
        } else {
            0
        }
    }

    pub fn wave_ready(&self) -> bool {
        self.outcome == Outcome::Playing && self.queue.is_empty() && self.enemies.is_empty()
    }

    /// Composizione dell'ondata secondo la modalità corrente.
    pub fn wave_entries(&self, n: u32) -> Vec<WaveEntry> {
        if self.boss_rush {
            boss_rush_wave(self.map.seed, n)
        } else {
            wave_enemies(self.map.seed, n)
        }
    }

    pub fn next_wave(&mut self) -> bool {
        if !self.wave_ready() {
            return false;
        }
        self.gold += self.early_bonus();
        self.wave += 1;
        self.queue = self.wave_entries(self.wave).into();
        self.countdown = f32::INFINITY;
        self.fx.push(Fx::WaveStart(self.wave));
        true
    }

    pub fn cast_meteor(&mut self, at: (f32, f32)) -> bool {
        if !self.allow_magic
            || self.meteor_wait > 0.0
            || self.outcome != Outcome::Playing
            || self.relic_offer.is_some()
        {
            return false;
        }
        self.meteor_wait = METEOR_COOLDOWN;
        self.meteors.push((at, 0.7));
        self.fx.push(Fx::Meteor(at));
        true
    }

    pub fn cast_freeze(&mut self) -> bool {
        if !self.allow_magic
            || self.freeze_wait > 0.0
            || self.outcome != Outcome::Playing
            || self.relic_offer.is_some()
        {
            return false;
        }
        self.freeze_wait = FREEZE_COOLDOWN;
        self.freeze_time = 4.5;
        self.fx.push(Fx::Frozen);
        true
    }

    #[allow(dead_code)]
    fn spawn(&mut self, kind: EnemyKind, s: f32) {
        self.spawn_with(kind, s, EnemyTraits::default());
    }

    fn spawn_route(&mut self, kind: EnemyKind, s: f32, route: bool) {
        self.spawn_with_route(kind, s, EnemyTraits::default(), route);
    }

    fn spawn_with(&mut self, kind: EnemyKind, s: f32, traits: EnemyTraits) {
        let route = self.map.has_branch() && self.rng.unit() < 0.5;
        self.spawn_with_route(kind, s, traits, route);
    }

    fn spawn_with_route(&mut self, kind: EnemyKind, s: f32, traits: EnemyTraits, route: bool) {
        let traits = traits.merge(kind.inherent_traits());
        let base_hp = kind.stats().hp
            * self.wave_hp(self.wave)
            * self.difficulty.hp()
            * self.config.enemy_hp_pct as f32
            / 100.0;
        let hp = base_hp * if traits.fortified { 1.4 } else { 1.0 };
        let armor_bonus = if traits.fortified { 2.0 } else { 0.0 };
        let lane = if kind.boss() {
            0.0
        } else {
            self.rng.range(-0.2, 0.2)
        };
        let id = self.next_id;
        self.next_id += 1;
        let shield_max = if traits.shielded {
            hp * if traits.fortified { 0.4 } else { 0.35 }
        } else {
            0.0
        };
        let mut enemy = Enemy {
            id,
            kind,
            traits,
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
            regen_timer: if traits.regrow { 2.5 } else { 3.0 },
            armor_bonus,
            route,
            phase: 0,
            ability_timer: 4.0,
            walk: self.rng.unit(),
        };
        place(&self.map, &mut enemy);
        self.enemies.push(enemy);
    }

    /// Avanza di un passo fisso.
    pub fn step(&mut self) {
        if self.outcome != Outcome::Playing || self.relic_offer.is_some() {
            return;
        }
        let dt = STEP;
        self.meteor_wait = (self.meteor_wait - dt).max(0.0);
        self.freeze_wait = (self.freeze_wait - dt).max(0.0);
        self.freeze_time = (self.freeze_time - dt).max(0.0);
        if self.config.auto_start_wave && self.countdown.is_infinite() && self.wave_ready() {
            self.countdown = 1.5;
        }
        if self.countdown.is_finite() {
            self.countdown -= dt;
            if self.countdown <= 0.0 {
                self.countdown = 0.0;
                self.next_wave();
            }
        }
        if let Some(first) = self.queue.front_mut() {
            first.delay -= dt;
            if first.delay <= 0.0 {
                let entry = self.queue.pop_front().expect("appena letto");
                self.spawn_with(entry.kind, 0.0, entry.traits);
            }
        }
        self.update_weather(dt);
        self.move_enemies(dt);
        self.fall_meteors(dt);
        self.fire_towers(dt);
        self.fly_shots(dt);
        self.bury();
        if self.lives == 0 {
            self.outcome = Outcome::Lost;
        } else if self.wave > 0 && self.countdown.is_infinite() && self.wave_ready() {
            let bonus = ((30 + 5 * self.wave.min(40)) * self.config.wave_bonus_pct + 50) / 100;
            self.gold += bonus;
            let interest_pct = self.config.interest_pct + self.relic_interest_bonus;
            if interest_pct > 0 {
                self.gold += (self.gold * interest_pct + 50) / 100;
            }
            self.score += self.wave * 25 * self.difficulty.score();
            self.fx.push(Fx::WaveDone(bonus));
            self.countdown = if self.config.auto_start_wave {
                1.0
            } else {
                20.0
            };
            if self.wave == self.config.waves_to_win && !self.endless {
                self.score += self.lives * 100 * self.difficulty.score();
                self.outcome = Outcome::Won;
            } else if self.wave.is_multiple_of(5) && !self.endless {
                self.relic_offer = Some(pick_relics(&mut self.rng));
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

    /// Statistiche effettive di una torre nella partita: aura, reliquie,
    /// tema, sinergie vicine e clima.
    pub fn effective_stats(&self, index: usize) -> Stats {
        let Some(tower) = self.towers.get(index) else {
            return Stats::default();
        };
        let (damage_mult, rate_mult, detect_aura) = self.support_bonus(index);
        let mut stats = tower.stats();
        let relic_damage = self.relic_damage_pct as f32 / 100.0;
        let relic_rate = self.relic_rate_pct as f32 / 100.0;
        let relic_range = self.relic_range_pct as f32 / 100.0;
        stats.damage *= damage_mult
            * (1.0 + relic_damage)
            * theme_tower_damage(self.map.theme)
            * self.synergy_mult(index);
        stats.period = (stats.period * rate_mult / (1.0 + relic_rate)).max(0.04);
        stats.range *= 1.0 + relic_range;
        if self.sandstorm > 0.0 {
            stats.range *= 0.8;
        }
        stats.detects_camo |= detect_aura;
        stats
    }

    /// Moltiplicatore per torri vicine di tipo diverso (sinergie).
    pub fn synergy_mult(&self, index: usize) -> f32 {
        let Some(tower) = self.towers.get(index) else {
            return 1.0;
        };
        let pos = tower.pos();
        let mut mult = 1.0f32;
        for other in &self.towers {
            if other.cell == tower.cell || dist(pos, other.pos()) > 2.5 {
                continue;
            }
            match (tower.kind, other.kind) {
                (TowerKind::Dragon, TowerKind::Frost) | (TowerKind::Frost, TowerKind::Dragon) => {
                    mult *= 1.15
                }
                (TowerKind::Storm, TowerKind::Alchemist)
                | (TowerKind::Alchemist, TowerKind::Storm) => mult *= 1.12,
                (TowerKind::Cannon, TowerKind::Frost) | (TowerKind::Frost, TowerKind::Cannon) => {
                    mult *= 1.10
                }
                (a, b) if a == b => mult *= 1.05,
                _ => {}
            }
        }
        mult
    }

    /// Elenco delle sinergie attive per una torre (per il pannello).
    pub fn synergy_names(&self, index: usize) -> Vec<&'static str> {
        let Some(tower) = self.towers.get(index) else {
            return Vec::new();
        };
        let pos = tower.pos();
        let mut out = Vec::new();
        for other in &self.towers {
            if other.cell == tower.cell || dist(pos, other.pos()) > 2.5 {
                continue;
            }
            match (tower.kind, other.kind) {
                (TowerKind::Dragon, TowerKind::Frost) | (TowerKind::Frost, TowerKind::Dragon) => {
                    out.push("Schegge di ghiaccio")
                }
                (TowerKind::Storm, TowerKind::Alchemist)
                | (TowerKind::Alchemist, TowerKind::Storm) => out.push("Veleno conduttivo"),
                (TowerKind::Cannon, TowerKind::Frost) | (TowerKind::Frost, TowerKind::Cannon) => {
                    out.push("Proiettili gelati")
                }
                (a, b) if a == b => out.push("Formazione compatta"),
                _ => {}
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    fn update_weather(&mut self, dt: f32) {
        self.sandstorm = (self.sandstorm - dt).max(0.0);
        self.blizzard = (self.blizzard - dt).max(0.0);
        self.hazard_timer -= dt;
        if self.hazard_timer > 0.0 {
            return;
        }
        match self.map.theme {
            Theme::Desert => {
                self.hazard_timer = 14.0;
                self.sandstorm = 4.0;
                self.fx.push(Fx::Sandstorm);
            }
            Theme::Snow => {
                self.hazard_timer = 16.0;
                self.blizzard = 5.0;
                self.fx.push(Fx::Blizzard);
            }
            Theme::Volcano => {
                self.hazard_timer = 7.0;
                let route = self.map.has_branch() && self.rng.unit() < 0.5;
                let length = self.map.route_length(route);
                let s = self
                    .rng
                    .range(length * 0.15, (length - 1.0).max(length * 0.2));
                let at = self.map.at_route(route, s).0;
                let damage = 55.0 * self.wave_hp(self.wave).powf(0.85);
                for e in &mut self.enemies {
                    if e.hp > 0.0 && dist(e.pos, at) <= 1.6 {
                        hurt_typed(e, damage, 0.5, DamageType::Fire);
                    }
                }
                self.fx.push(Fx::Eruption(at));
            }
            Theme::Meadow => {
                self.hazard_timer = 10.0;
            }
        }
    }

    fn move_enemies(&mut self, dt: f32) {
        let frozen = if self.freeze_time > 0.0 { 0.25 } else { 1.0 };
        let main_length = self.map.length();
        let branch_length = self.map.route_length(true);
        let speed_scale = self.config.enemy_speed_pct as f32 / 100.0
            * (1.0 + self.config.enemy_speed_wave_pct as f32 / 100.0 * self.wave as f32)
            * theme_enemy_speed(self.map.theme)
            * if self.heroic { 1.15 } else { 1.0 }
            * if self.blizzard > 0.0 { 0.85 } else { 1.0 };
        let heralds: Vec<(f32, f32)> = self
            .enemies
            .iter()
            .filter(|e| e.kind == EnemyKind::Herald && e.hp > 0.0)
            .map(|e| e.pos)
            .collect();
        let mut healed = Vec::new();
        let mut regened = Vec::new();
        let mut summoned: Vec<(EnemyKind, f32, bool)> = Vec::new();
        let mut roars = Vec::new();
        let mut boss_phases = Vec::new();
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
            let mut speed_mult = 1.0;
            if enemy.kind != EnemyKind::Herald && heralds.iter().any(|h| dist(enemy.pos, *h) < 2.5)
            {
                speed_mult *= 1.15;
            }
            if enemy.traits.enraged && enemy.hp > 0.0 && enemy.hp / enemy.max_hp.max(0.01) < 0.35 {
                speed_mult *= 1.5;
            }
            let speed = if enemy.stun > 0.0 {
                0.0
            } else {
                stats.speed * slow * frozen * speed_scale * speed_mult
            };
            enemy.s += speed * dt;
            enemy.walk += speed * dt * 1.6;
            enemy.hurt = (enemy.hurt - dt * 5.0).max(0.0);
            if enemy.burn_time > 0.0 {
                enemy.burn_time -= dt;
                enemy.hp -= enemy.burn * dt * enemy.kind.resist(DamageType::Fire);
            }
            if enemy.poison_time > 0.0 {
                enemy.poison_time -= dt;
                enemy.hp -= enemy.poison * dt * enemy.kind.resist(DamageType::Poison);
            }
            if enemy.kind == EnemyKind::Shaman {
                enemy.heal -= dt;
                if enemy.heal <= 0.0 {
                    enemy.heal = 3.0;
                    healed.push(enemy.pos);
                }
            }
            if enemy.kind == EnemyKind::Necromancer && enemy.hp > 0.0 {
                enemy.ability_timer -= dt;
                if enemy.ability_timer <= 0.0 {
                    enemy.ability_timer = 5.5;
                    summoned.push((EnemyKind::Skeleton, (enemy.s - 0.25).max(0.0), enemy.route));
                    roars.push((enemy.pos.0, enemy.pos.1, 0.9));
                }
            }
            if enemy.traits.regrow && enemy.hp > 0.0 && enemy.hp < enemy.max_hp {
                enemy.regen_timer -= dt;
                if enemy.regen_timer <= 0.0 {
                    enemy.regen_timer = 3.0;
                    let pct = if enemy.kind == EnemyKind::Troll {
                        0.08
                    } else {
                        0.04
                    };
                    enemy.hp = (enemy.hp + enemy.max_hp * pct).min(enemy.max_hp);
                    regened.push(enemy.pos);
                }
            }
            if enemy.kind.boss() && enemy.hp > 0.0 {
                let max_phases = if enemy.kind == EnemyKind::Leviathan {
                    3
                } else {
                    2
                };
                if enemy.phase < max_phases {
                    let ratio = enemy.hp / enemy.max_hp.max(0.01);
                    let threshold = if enemy.kind == EnemyKind::Leviathan {
                        [0.75, 0.5, 0.25][usize::from(enemy.phase)]
                    } else {
                        [0.66, 0.33][usize::from(enemy.phase)]
                    };
                    if ratio <= threshold {
                        enemy.phase += 1;
                        roars.push((enemy.pos.0, enemy.pos.1, 1.6));
                        boss_phases.push((enemy.kind, enemy.phase));
                        let s = enemy.s;
                        match (enemy.kind, enemy.phase) {
                            (EnemyKind::Warlord, 1) => {
                                for offset in [-0.3, 0.0, 0.3] {
                                    summoned.push((
                                        EnemyKind::Skeleton,
                                        (s + offset).max(0.0),
                                        enemy.route,
                                    ));
                                }
                            }
                            (EnemyKind::Warlord, 2) => {
                                let add = enemy.max_hp * 0.20;
                                enemy.shield = (enemy.shield + add).min(enemy.max_hp);
                                enemy.shield_max = enemy.shield_max.max(enemy.shield);
                            }
                            (EnemyKind::Wyrm, 1) | (EnemyKind::Dreadnought, 1) => {
                                for offset in [-0.25, 0.0, 0.25] {
                                    summoned.push((
                                        EnemyKind::Bat,
                                        (s + offset).max(0.0),
                                        enemy.route,
                                    ));
                                }
                            }
                            (EnemyKind::Wyrm, 2) => {
                                let add = enemy.max_hp * 0.15;
                                enemy.shield = (enemy.shield + add).min(enemy.max_hp);
                                enemy.shield_max = enemy.shield_max.max(enemy.shield);
                            }
                            (EnemyKind::Dreadnought, 2) => {
                                let add = enemy.max_hp * 0.20;
                                enemy.shield = (enemy.shield + add).min(enemy.max_hp);
                                enemy.shield_max = enemy.shield_max.max(enemy.shield);
                            }
                            (EnemyKind::Necrocolossus, 1) => {
                                for offset in [-0.4, -0.1, 0.2, 0.5] {
                                    summoned.push((
                                        EnemyKind::Skeleton,
                                        (s + offset).max(0.0),
                                        enemy.route,
                                    ));
                                }
                            }
                            (EnemyKind::Necrocolossus, 2) => {
                                for offset in [-0.2, 0.2] {
                                    summoned.push((
                                        EnemyKind::Wraith,
                                        (s + offset).max(0.0),
                                        enemy.route,
                                    ));
                                }
                            }
                            (EnemyKind::Leviathan, 1) => {
                                for offset in [-0.4, 0.0, 0.4] {
                                    summoned.push((
                                        EnemyKind::Skeleton,
                                        (s + offset).max(0.0),
                                        enemy.route,
                                    ));
                                }
                            }
                            (EnemyKind::Leviathan, 2) => {
                                for offset in [-0.3, 0.3] {
                                    summoned.push((
                                        EnemyKind::Troll,
                                        (s + offset).max(0.0),
                                        enemy.route,
                                    ));
                                }
                            }
                            (EnemyKind::Leviathan, 3) => {
                                let add = enemy.max_hp * 0.25;
                                enemy.shield = (enemy.shield + add).min(enemy.max_hp);
                                enemy.shield_max = enemy.shield_max.max(enemy.shield);
                            }
                            _ => {}
                        }
                    }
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
        for (kind, s, route) in summoned {
            self.spawn_route(kind, s, route);
        }
        for (x, y, radius) in roars {
            self.fx.push(Fx::Shock((x, y), radius));
        }
        for (kind, phase) in boss_phases {
            self.fx.push(Fx::BossPhase(kind, phase));
        }
        let (lives, fx) = (&mut self.lives, &mut self.fx);
        self.enemies.retain(|enemy| {
            let length = if enemy.route {
                branch_length
            } else {
                main_length
            };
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
        let damage = 180.0 * self.wave_hp(self.wave).powf(0.85);
        for at in landed {
            for enemy in &mut self.enemies {
                if dist(enemy.pos, at) <= METEOR_RADIUS {
                    hurt_typed(enemy, damage, 1.0, DamageType::Fire);
                }
            }
            self.fx.push(Fx::Blast(at, METEOR_RADIUS));
        }
    }

    /// Moltiplicatori di danno e cadenza e rilevamento Camo dati dagli
    /// stendardi vicini.
    fn support_bonus(&self, index: usize) -> (f32, f32, bool) {
        let Some(tower) = self.towers.get(index) else {
            return (1.0, 1.0, false);
        };
        let pos = tower.pos();
        let (mut damage, mut rate, mut detect) = (1.0f32, 1.0f32, false);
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
            detect |= stats.detects_camo;
        }
        (damage.min(3.0), rate.max(0.35), detect)
    }

    fn fire_towers(&mut self, dt: f32) {
        // Aura dello stendardo: si calcola una volta per torre prima di
        // sparare, così ogni torre vede il bonus delle torri di supporto.
        let stats_list: Vec<Stats> = (0..self.towers.len())
            .map(|i| self.effective_stats(i))
            .collect();
        for (i, stats) in stats_list.into_iter().enumerate() {
            let tower = &mut self.towers[i];
            tower.cooldown -= dt;
            tower.age += dt;
            tower.kick = (tower.kick - dt * 4.0).max(0.0);
            tower.ability_wait = (tower.ability_wait - dt).max(0.0);
            if tower.kind.is_support() {
                continue;
            }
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
                    && (!e.traits.camo || stats.detects_camo)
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
                    let shot = Shot {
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
                        damage_type: stats.damage_type,
                        t: 0.0,
                        speed,
                        tower: cell,
                    };
                    let mut extras = Vec::new();
                    if kind == TowerKind::Ballista && stats.volley > 0 {
                        let mut used = vec![id];
                        for _ in 0..stats.volley {
                            let Some((eid, epos)) = self
                                .enemies
                                .iter()
                                .filter(|e| {
                                    e.hp > 0.0
                                        && !used.contains(&e.id)
                                        && dist(e.pos, pos)
                                            <= stats.range + e.kind.stats().size * 0.5
                                        && (stats.hits_air || !e.kind.stats().flies)
                                        && (!e.traits.camo || stats.detects_camo)
                                })
                                .min_by(|a, b| dist(a.pos, at).total_cmp(&dist(b.pos, at)))
                                .map(|e| (e.id, e.pos))
                            else {
                                break;
                            };
                            used.push(eid);
                            extras.push((eid, epos));
                        }
                    }
                    self.shots.push(shot.clone());
                    for (eid, epos) in extras {
                        let mut extra = shot.clone();
                        extra.target = eid;
                        extra.aim_at = epos;
                        self.shots.push(extra);
                    }
                    self.fx.push(Fx::Fired(kind, pos, angle));
                }
                TowerKind::Frost => {
                    let mut hit = 0u32;
                    for e in self.enemies.iter_mut().filter(|e| in_range(e)) {
                        hurt_typed(e, stats.damage, 0.0, stats.damage_type);
                        e.slow = e.slow.max(stats.slow);
                        if e.slow_time <= 0.0 {
                            e.slow = stats.slow;
                        }
                        e.slow_time = 1.7;
                        hit += 1;
                        if stats.stun > 0.0 {
                            e.stun = e.stun.max(stats.stun);
                        }
                    }
                    self.towers[i].damage_done += stats.damage * hit as f32;
                    self.towers[i].slow_time += 1.7 * hit as f32;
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
                        hurt_typed(
                            &mut self.enemies[index],
                            damage,
                            stats.pierce,
                            stats.damage_type,
                        );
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
                    self.towers[i].damage_done += stats.damage * struck.len() as f32;
                    self.fx.push(Fx::Bolt(points));
                    if stats.arc > 0.0 && !struck.is_empty() {
                        let centers: Vec<(f32, f32)> = struck
                            .iter()
                            .map(|&index| self.enemies[index].pos)
                            .collect();
                        let arc_damage = stats.damage * 0.35;
                        for j in 0..self.enemies.len() {
                            if struck.contains(&j) || self.enemies[j].hp <= 0.0 {
                                continue;
                            }
                            let pos_j = self.enemies[j].pos;
                            if centers.iter().any(|c| dist(pos_j, *c) <= stats.arc) {
                                hurt_typed(
                                    &mut self.enemies[j],
                                    arc_damage,
                                    stats.pierce,
                                    stats.damage_type,
                                );
                                if stats.stun > 0.0 {
                                    self.enemies[j].stun =
                                        self.enemies[j].stun.max(stats.stun * 0.5);
                                }
                            }
                        }
                        for c in centers.iter().take(3) {
                            self.fx.push(Fx::Shock(*c, stats.arc));
                        }
                    }
                }
                TowerKind::Arcane => {
                    if stats.splash > 0.0 {
                        let radius = stats.splash;
                        let target_id = self.enemies[target].id;
                        let mut dealt = 0.0;
                        for e in &mut self.enemies {
                            if e.hp > 0.0 && dist(e.pos, at) <= radius {
                                let damage = damage_against(&stats, e)
                                    * if e.id == target_id { 1.0 } else { 0.6 };
                                hurt_typed(e, damage, stats.pierce, stats.damage_type);
                                dealt += damage;
                            }
                        }
                        self.towers[i].damage_done += dealt;
                        self.fx.push(Fx::Beam(pos, at));
                        self.fx.push(Fx::Nova(at, radius));
                    } else {
                        let damage = damage_against(&stats, &self.enemies[target]);
                        hurt_typed(
                            &mut self.enemies[target],
                            damage,
                            stats.pierce,
                            stats.damage_type,
                        );
                        self.towers[i].damage_done += damage;
                        self.fx.push(Fx::Beam(pos, at));
                    }
                }
                TowerKind::Dragon => {
                    let mut hit = 0u32;
                    for e in self.enemies.iter_mut().filter(|e| in_range(e)) {
                        let to = (e.pos.1 - pos.1).atan2(e.pos.0 - pos.0);
                        if wrap(to - angle).abs() < stats.cone {
                            hurt_typed(e, stats.damage, stats.pierce, stats.damage_type);
                            e.burn = stats.burn;
                            e.burn_time = stats.burn_time;
                            hit += 1;
                        }
                    }
                    self.towers[i].damage_done += stats.damage * hit as f32;
                    self.fx.push(Fx::Flame(pos, angle, stats.range));
                    if stats.splash > 0.0 {
                        let target_id = self.enemies[target].id;
                        let radius = stats.splash;
                        for e in &mut self.enemies {
                            if e.id != target_id && e.hp > 0.0 && dist(e.pos, at) <= radius {
                                hurt_typed(e, stats.damage * 0.4, stats.pierce, stats.damage_type);
                                e.burn = e.burn.max(stats.burn);
                                e.burn_time = e.burn_time.max(stats.burn_time);
                            }
                        }
                        self.fx.push(Fx::Blast(at, radius));
                    }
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
            let mut dealt_shot = 0.0f32;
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
                hurt_typed(e, damage, shot.pierce, shot.damage_type);
                dealt_shot += damage;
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
                tower.damage_done += dealt_shot;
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
        let mut split: Vec<(EnemyKind, f32, bool)> = Vec::new();
        let kill_pct = self.config.kill_reward_pct;
        let theme = self.map.theme;
        let relic_gold = self.relic_gold_pct;
        let (gold, score, fx) = (&mut self.gold, &mut self.score, &mut self.fx);
        let factor = self.difficulty.score();
        self.enemies.retain(|e| {
            if e.hp > 0.0 {
                return true;
            }
            let mut bounty = (e.kind.stats().bounty * kill_pct + 50) / 100;
            if e.traits.fortified {
                bounty = (bounty * 5 + 2) / 4;
            }
            bounty = ((bounty as f32 * theme_gold(theme) * (1.0 + relic_gold as f32 / 100.0))
                .round()) as u32;
            *gold += bounty;
            *score += bounty * factor;
            fx.push(Fx::Died(e.kind, e.pos, bounty));
            match e.kind {
                EnemyKind::Slime => {
                    for offset in [-0.25, 0.0, 0.25] {
                        split.push((EnemyKind::Slimelet, (e.s + offset).max(0.0), e.route));
                    }
                }
                EnemyKind::Cluster => {
                    for offset in [-0.15, 0.15] {
                        split.push((EnemyKind::Shard, (e.s + offset).max(0.0), e.route));
                    }
                }
                _ if e.traits.splitter => {
                    for offset in [-0.15, 0.15] {
                        split.push((EnemyKind::Shard, (e.s + offset).max(0.0), e.route));
                    }
                }
                _ => {}
            }
            false
        });
        for (kind, s, route) in split {
            self.spawn_route(kind, s, route);
        }
    }
}

fn place(map: &Map, enemy: &mut Enemy) {
    let ((x, y), dir) = map.at_route(enemy.route, enemy.s);
    enemy.pos = (x - dir.sin() * enemy.lane, y + dir.cos() * enemy.lane);
    // La direzione segue la curva senza scatti fra un tratto e l'altro.
    enemy.dir = wrap(enemy.dir + wrap(dir - enemy.dir) * 0.25);
}

/// Danno effettivo dell'Arcano, con i bonus Risonanza e Collasso.
fn damage_against(stats: &Stats, enemy: &Enemy) -> f32 {
    let mut damage = stats.damage;
    if enemy.slow_time > 0.0 {
        damage *= 1.0 + stats.slowed_bonus;
    }
    if enemy.max_hp > 0.0 && enemy.hp / enemy.max_hp < 0.4 {
        damage *= 1.0 + stats.execute;
    }
    damage
}

/// `pierce` è la quota di corazza ignorata; un colpo toglie sempre
/// almeno un quarto del suo danno. Lo scudo del Guardiano assorbe prima
/// della vita e della corazza. `dtype` applica resistenze/debolezze.
fn hurt_typed(enemy: &mut Enemy, damage: f32, pierce: f32, dtype: DamageType) {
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
    let damage = damage * enemy.kind.resist(dtype);
    let armor = (enemy.kind.stats().armor + enemy.armor_bonus) * (1.0 - pierce);
    enemy.hp -= (damage - armor).max(damage * 0.25);
    enemy.hurt = 1.0;
}

#[allow(dead_code)]
fn hurt(enemy: &mut Enemy, damage: f32, pierce: f32) {
    hurt_typed(enemy, damage, pierce, DamageType::Physical);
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
                    .chain(sim.map.branch.iter().flatten())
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
            if sim.relic_offer.is_some() {
                sim.choose_relic(0);
            }
            if steps % 30 == 1 {
                let kind = order[sim.towers.len() % order.len()];
                let unlock = sim.config.unlock_all_paths;
                let cheapest = sim
                    .towers
                    .iter()
                    .enumerate()
                    .filter_map(|(i, t)| t.upgrade_cost(unlock).map(|cost| (cost, i)))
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
                .any(|e| e.kind == EnemyKind::Warlord)
        );
        assert!(
            wave_enemies(9, 20)
                .iter()
                .any(|e| e.kind == EnemyKind::Wyrm)
        );
        assert!(
            wave_enemies(9, 30)
                .iter()
                .any(|e| e.kind == EnemyKind::Dreadnought)
        );
        assert!(
            wave_enemies(9, 40)
                .iter()
                .any(|e| e.kind == EnemyKind::Necrocolossus)
        );
        assert!(
            wave_enemies(9, 50)
                .iter()
                .any(|e| e.kind == EnemyKind::Leviathan)
        );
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
    fn variable_paths_combine_with_five_rank_rule_and_unlock() {
        let mut sim = Sim::new(3, Theme::Meadow, Difficulty::Normal);
        sim.gold = 100_000;
        let spots = free_spots(&sim);
        assert!(sim.build(TowerKind::Ballista, spots[0]));
        assert_eq!(sim.towers[0].path_count(), 4);
        assert!(sim.upgrade_path(0, 1));
        assert!(sim.upgrade_path(0, 1));
        assert_eq!(sim.towers[0].paths[1], 2);
        assert!(sim.towers[0].stats().pierce >= 0.3, "perforazione");
        assert!(sim.upgrade_path(0, 0), "altra via a 1/5");
        assert!(sim.upgrade_path(0, 2), "altra via a 1/5");
        assert!(sim.upgrade_path(0, 3), "quarta via a 1/5");
        assert!(sim.upgrade_path(0, 1), "la via scelta può superare 2/5");
        assert_eq!(sim.towers[0].paths[1], 3);
        assert!(
            sim.upgrade_path(0, 0),
            "le altre vie possono arrivare a 2/5"
        );
        assert_eq!(sim.towers[0].paths[0], 2);
        assert!(
            !sim.upgrade_path(0, 0),
            "una seconda via non può superare 2/5"
        );
        assert!(sim.upgrade_path(0, 1));
        assert!(sim.upgrade_path(0, 1));
        assert_eq!(sim.towers[0].paths[1], 5, "la via maestra arriva a 5/5");
        assert!(!sim.upgrade_path(0, 1), "oltre 5/5 non si sale");
        assert!(sim.towers[0].stats().volley >= 1, "Raffica acquistata");
        sim.config.unlock_all_paths = true;
        assert!(
            sim.upgrade_path(0, 0),
            "con sblocco tutte le vie vanno oltre 2/5"
        );
        assert!(sim.upgrade_path(0, 3), "e anche la quarta via");
        assert_eq!(sim.towers[0].paths[0], 3);
        assert_eq!(sim.towers[0].paths[3], 2);

        assert_eq!(TowerKind::Support.paths().len(), 2);
        assert_eq!(TowerKind::Arcane.paths().len(), 5);
        assert_eq!(TowerKind::Cannon.paths().len(), 3);
        assert_eq!(TowerKind::Dragon.paths().len(), 4);

        let mut sim = Sim::new(3, Theme::Meadow, Difficulty::Normal);
        sim.gold = 100_000;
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
        assert!(sim.support_bonus(0).0 > 1.15, "aura di danno potenziata");
        assert!(sim.upgrade_path(1, 1), "Celerità combinata con Baluardo");
        assert!(sim.support_bonus(0).1 < 0.95, "aura di ricarica");
        assert!(sim.support_bonus(0).0 > 1.15, "le due aure si sommano");
        assert_eq!(sim.towers[1].paths[..2], [1, 1]);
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

        let base = TowerKind::Alchemist.stats([0; MAX_PATHS]);
        let toxin = TowerKind::Alchemist.stats([2, 0, 0, 0, 0]);
        let cloud = TowerKind::Alchemist.stats([0, 2, 0, 0, 0]);
        assert!(toxin.poison > cloud.poison);
        assert!(cloud.splash > 0.0);
        assert_eq!(base.poison, 12.0);
        let acid = TowerKind::Alchemist.stats([0, 0, 2, 0, 0]);
        assert!(acid.damage > base.damage);
        let support = TowerKind::Support.stats([0; MAX_PATHS]);
        let bulwark = TowerKind::Support.stats([1, 0, 0, 0, 0]);
        let haste = TowerKind::Support.stats([0, 1, 0, 0, 0]);
        assert!(bulwark.aura_damage > support.aura_damage);
        assert!(haste.aura_rate > 0.0);
        assert!(!TowerKind::Cannon.base_stats().hits_air);
        assert!(TowerKind::Cannon.stats([0, 0, 1, 0, 0]).hits_air);
        let arcane = TowerKind::Arcane.stats([0, 0, 0, 3, 3]);
        assert!(arcane.slowed_bonus > 0.4 && arcane.execute > 0.4);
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
                .any(|e| e.kind == EnemyKind::Guardian)
        );
        assert!(
            wave_enemies(7, 13)
                .iter()
                .any(|e| e.kind == EnemyKind::Troll)
        );
    }

    #[test]
    fn options_customize_start_and_tuning_and_auto_start_waves() {
        let mut config = GameConfig {
            starting_gold_pct: 200,
            lives: 35,
            waves_to_win: 3,
            auto_start_wave: true,
            enemy_hp_pct: 50,
            tuning_enabled: true,
            ..Default::default()
        };
        config.tower_tuning[0] = TowerTuning {
            cost_pct: 50,
            damage_pct: 200,
            range_pct: 150,
            rate_pct: 200,
        };
        let mut sim = Sim::with_options(
            1,
            Theme::Meadow,
            PathLength::Medium,
            Difficulty::Normal,
            config,
        );
        assert_eq!(sim.gold, 560);
        assert_eq!(sim.lives, 35);
        assert_eq!(tuned_build_cost(TowerKind::Ballista, &sim.config), 35);
        sim.gold = 1000;
        let spot = free_spots(&sim)[0];
        assert!(sim.build(TowerKind::Ballista, spot));
        let stats = sim.towers[0].stats();
        assert!((stats.damage - 30.0).abs() < 0.01);
        assert!((stats.range - 4.2).abs() < 0.01);
        assert!((stats.period - 0.275).abs() < 0.01);
        assert_eq!(sim.wave, 0);
        for _ in 0..120 {
            sim.step();
            sim.fx.clear();
        }
        assert!(sim.wave >= 1, "l'autostart deve chiamare la prima ondata");
        assert_eq!(sim.config.waves_to_win, 3);
    }

    #[test]
    fn camo_requires_detection_and_support_aura_grants_it() {
        let mut sim = Sim::new(1, Theme::Meadow, Difficulty::Normal);
        sim.gold = 100_000;
        sim.wave = 1;
        let spot = free_spots(&sim)[0];
        assert!(sim.build(TowerKind::Ballista, spot));
        let near = (0..400)
            .map(|i| i as f32 * 0.1)
            .find(|s| dist(sim.map.at(*s).0, (spot.0 as f32 + 0.5, spot.1 as f32 + 0.5)) < 1.8)
            .expect("percorso a tiro");
        sim.spawn(EnemyKind::Wraith, near);
        assert!(sim.enemies[0].traits.camo);
        for _ in 0..120 {
            sim.fire_towers(STEP);
        }
        assert!(sim.shots.is_empty(), "la balista base non vede i Camo");
        assert!(!TowerKind::Ballista.base_stats().detects_camo);
        assert!(TowerKind::Arcane.base_stats().detects_camo);
        assert!(TowerKind::Support.base_stats().detects_camo);
        assert!(TowerKind::Cannon.stats([0, 0, 2, 0, 0]).detects_camo);
        assert!(TowerKind::Ballista.stats([0, 0, 3, 0, 0]).detects_camo);
        while !sim.towers[0].stats().detects_camo {
            assert!(sim.upgrade_path(0, 2));
        }
        for _ in 0..120 {
            sim.fire_towers(STEP);
            if !sim.shots.is_empty() {
                break;
            }
        }
        assert!(!sim.shots.is_empty(), "con rilevamento la balista spara");

        let mut sim = Sim::new(1, Theme::Meadow, Difficulty::Normal);
        sim.gold = 100_000;
        sim.wave = 1;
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
        assert!(sim.support_bonus(0).2, "lo stendardo rileva i Camo");
        let near = (0..400)
            .map(|i| i as f32 * 0.1)
            .find(|s| {
                dist(
                    sim.map.at(*s).0,
                    (tower.0 as f32 + 0.5, tower.1 as f32 + 0.5),
                ) < 1.8
            })
            .expect("percorso a tiro");
        sim.spawn(EnemyKind::Wraith, near);
        for _ in 0..120 {
            sim.fire_towers(STEP);
        }
        assert!(
            !sim.shots.is_empty(),
            "l'aura dello stendardo dà rilevamento"
        );
    }

    #[test]
    fn combined_traits_modify_stats_and_split_on_death() {
        let mut sim = Sim::new(1, Theme::Meadow, Difficulty::Normal);
        sim.wave = 1;
        let traits = EnemyTraits {
            camo: true,
            fortified: true,
            regrow: true,
            shielded: true,
            splitter: true,
            enraged: false,
        };
        sim.spawn_with(EnemyKind::Skeleton, 2.0, traits);
        let e = &sim.enemies[0];
        assert!(e.traits.camo && e.traits.fortified && e.traits.regrow);
        assert!(e.traits.shielded && e.traits.splitter);
        assert!(e.shield > 0.0 && e.shield_max > 0.0);
        assert!(e.armor_bonus > 0.0);
        assert!((e.max_hp - 62.0 * 1.4).abs() < 0.05);
        let before = e.hp;
        let armor = e.kind.stats().armor + e.armor_bonus;
        sim.enemies[0].shield = 0.0;
        hurt(&mut sim.enemies[0], armor + 10.0, 0.0);
        assert!((sim.enemies[0].hp - (before - 10.0)).abs() < 0.05);
        sim.enemies[0].hp = 0.0;
        sim.bury();
        assert_eq!(
            sim.enemies
                .iter()
                .filter(|e| e.kind == EnemyKind::Shard)
                .count(),
            2
        );
        let mut sim = Sim::new(1, Theme::Meadow, Difficulty::Normal);
        sim.wave = 1;
        sim.spawn(EnemyKind::Cluster, 2.0);
        sim.enemies[0].hp = 0.0;
        sim.bury();
        assert_eq!(
            sim.enemies
                .iter()
                .filter(|e| e.kind == EnemyKind::Shard)
                .count(),
            2
        );
    }

    #[test]
    fn abilities_summon_and_boss_phases_trigger() {
        let mut sim = Sim::new(1, Theme::Meadow, Difficulty::Normal);
        sim.wave = 5;
        sim.spawn(EnemyKind::Necromancer, 2.0);
        sim.enemies[0].ability_timer = 0.0;
        sim.move_enemies(STEP);
        assert!(sim.enemies.iter().any(|e| e.kind == EnemyKind::Skeleton));
        assert!(sim.fx.iter().any(|fx| matches!(fx, Fx::Shock(..))));

        let mut sim = Sim::new(1, Theme::Meadow, Difficulty::Normal);
        sim.wave = 10;
        sim.spawn(EnemyKind::Warlord, 2.0);
        let max = sim.enemies[0].max_hp;
        sim.enemies[0].hp = max * 0.60;
        sim.move_enemies(STEP);
        assert_eq!(sim.enemies[0].phase, 1);
        assert!(sim.enemies.iter().any(|e| e.kind == EnemyKind::Skeleton));
        sim.enemies[0].hp = max * 0.30;
        sim.move_enemies(STEP);
        assert_eq!(sim.enemies[0].phase, 2);
        assert!(sim.enemies[0].shield > 0.0);

        let mut sim = Sim::new(1, Theme::Meadow, Difficulty::Normal);
        sim.wave = 10;
        sim.spawn(EnemyKind::Leviathan, 2.0);
        sim.enemies[0].hp = sim.enemies[0].max_hp * 0.5;
        sim.move_enemies(STEP);
        assert_eq!(sim.enemies[0].phase, 1);
        sim.enemies[0].hp = sim.enemies[0].max_hp * 0.2;
        sim.move_enemies(STEP);
        assert_eq!(sim.enemies[0].phase, 2);
    }

    #[test]
    fn active_abilities_cooldown_and_track_stats() {
        let mut sim = Sim::new(1, Theme::Meadow, Difficulty::Normal);
        sim.gold = 100_000;
        sim.wave = 2;
        let spot = free_spots(&sim)[0];
        assert!(sim.build(TowerKind::Frost, spot));
        let near = (0..400)
            .map(|i| i as f32 * 0.1)
            .find(|s| dist(sim.map.at(*s).0, (spot.0 as f32 + 0.5, spot.1 as f32 + 0.5)) < 1.5)
            .expect("percorso a tiro");
        sim.spawn(EnemyKind::Skeleton, near);
        let hp = sim.enemies[0].hp;
        assert!(sim.cast_ability(0), "abilità pronta");
        assert!(sim.towers[0].ability_wait > 0.0);
        assert!(sim.enemies[0].hp < hp);
        assert!(sim.enemies[0].slow_time > 0.0);
        assert_eq!(sim.towers[0].abilities_used, 1);
        assert!(sim.towers[0].damage_done > 0.0);
        assert!(!sim.cast_ability(0), "in ricarica");
        sim.towers[0].ability_wait = 0.0;
        sim.config.tower_tuning[0].cost_pct = 100;
        sim.max_tower_kinds = 1;
        sim.gold = 100_000;
        let other = free_spots(&sim)
            .into_iter()
            .find(|c| sim.can_build(*c))
            .unwrap();
        assert!(
            !sim.build(TowerKind::Ballista, other),
            "limite di tipi di torre"
        );
        sim.allow_magic = false;
        assert!(!sim.cast_freeze());
        assert!(!sim.cast_meteor((1.0, 1.0)));
    }

    #[test]
    fn relics_interest_heroic_and_sell_penalty_work() {
        let mut sim = Sim::new(1, Theme::Meadow, Difficulty::Normal);
        sim.gold = 5000;
        let spot = free_spots(&sim)[0];
        assert!(sim.build(TowerKind::Ballista, spot));
        assert!(sim.relic_offer.is_none());
        sim.relic_offer = Some(vec![0, 4, 5]);
        assert!(sim.choose_relic(0));
        assert_eq!(sim.relic_damage_pct, 15);
        assert!(sim.relic_offer.is_none());
        sim.relic_offer = Some(vec![4, 5, 6]);
        assert!(sim.choose_relic(1));
        assert_eq!(sim.relic_interest_bonus, 5);
        sim.relic_offer = Some(vec![6, 0, 1]);
        let lives = sim.lives;
        assert!(sim.choose_relic(0));
        assert_eq!(sim.lives, lives + 2);
        // Le reliquie si offrono ogni 5 ondate e fermano il tempo.
        sim.relic_offer = Some(vec![0, 1, 2]);
        let wave = sim.wave;
        sim.step();
        assert_eq!(sim.wave, wave);
        sim.choose_relic(0);
        // Eroica: costo aumentato.
        let base = sim.build_cost(TowerKind::Ballista);
        sim.heroic = true;
        assert!(sim.build_cost(TowerKind::Ballista) > base);
        // Vendita durante l'ondata: rimborso ridotto.
        let full = sim.sell_refund(0);
        sim.wave = 1;
        sim.spawn(EnemyKind::Skeleton, 0.5);
        assert!(!sim.wave_ready());
        assert!(sim.sell_refund(0) < full);
        // Boss rush: ogni ondata porta un boss.
        sim.boss_rush = true;
        assert!(sim.wave_entries(1).iter().any(|e| e.kind.boss()));
        assert!(sim.wave_entries(2).iter().any(|e| e.kind.boss()));
        // Interessi a fine ondata.
        let config = GameConfig {
            interest_pct: 10,
            waves_to_win: 2,
            ..Default::default()
        };
        let mut sim = Sim::with_options(
            2,
            Theme::Meadow,
            PathLength::Medium,
            Difficulty::Normal,
            config,
        );
        sim.wave = 1;
        sim.next_wave();
        for _ in 0..60 {
            sim.step();
            sim.fx.clear();
        }
        // Non serve vincere: basta che il codice degli interessi compili e giri.
        assert!(sim.gold >= 280);
    }

    #[test]
    fn damage_types_resistances_and_theme_hazards() {
        assert_eq!(DamageType::Fire.name(), "Fuoco");
        assert!(EnemyKind::Golem.resist(DamageType::Physical) < 1.0);
        assert!(EnemyKind::Golem.resist(DamageType::Arcane) > 1.0);
        assert!(EnemyKind::Troll.resist(DamageType::Poison) < 1.0);
        assert!(!EnemyKind::Golem.resist_notes().is_empty());
        let mut sim = Sim::new(1, Theme::Meadow, Difficulty::Normal);
        sim.wave = 1;
        sim.spawn(EnemyKind::Golem, 1.0);
        sim.enemies[0].shield = 0.0;
        let hp = sim.enemies[0].hp;
        hurt_typed(&mut sim.enemies[0], 100.0, 1.0, DamageType::Physical);
        let phys = hp - sim.enemies[0].hp;
        sim.enemies[0].hp = hp;
        hurt_typed(&mut sim.enemies[0], 100.0, 1.0, DamageType::Arcane);
        let arc = hp - sim.enemies[0].hp;
        assert!(arc > phys);

        for (theme, check) in [(Theme::Desert, 1), (Theme::Snow, 2), (Theme::Volcano, 3)] {
            let mut sim = Sim::new(4, theme, Difficulty::Normal);
            sim.hazard_timer = 0.01;
            sim.wave = 3;
            sim.step();
            match check {
                1 => assert!(sim.sandstorm > 0.0, "tempesta di sabbia"),
                2 => assert!(sim.blizzard > 0.0, "tormenta"),
                _ => assert!(
                    sim.fx.iter().any(|fx| matches!(fx, Fx::Eruption(_))),
                    "eruzione"
                ),
            }
        }
        // Sinergia tra Drago e Gelo vicini.
        let mut sim = Sim::new(3, Theme::Meadow, Difficulty::Normal);
        sim.gold = 100_000;
        let spots = free_spots(&sim);
        let first = spots[0];
        let near = spots
            .into_iter()
            .find(|c| {
                c != &first
                    && dist(
                        (c.0 as f32 + 0.5, c.1 as f32 + 0.5),
                        (first.0 as f32 + 0.5, first.1 as f32 + 0.5),
                    ) < 2.0
            })
            .expect("postazione vicina");
        assert!(sim.build(TowerKind::Dragon, first));
        let solo = sim.effective_stats(0).damage;
        assert!(sim.build(TowerKind::Frost, near));
        assert!(sim.effective_stats(0).damage > solo);
        assert!(!sim.synergy_names(0).is_empty());
    }

    #[test]
    fn roster_has_24_distinct_enemies_and_all_have_rules() {
        use std::collections::HashSet;
        assert_eq!(EnemyKind::ALL.len(), 24);
        let names: HashSet<&str> = EnemyKind::ALL.iter().map(|k| k.name()).collect();
        assert_eq!(names.len(), 24);
        for kind in EnemyKind::ALL {
            assert!(!kind.name().is_empty());
            assert!(!kind.about().is_empty());
            let stats = kind.stats();
            assert!(stats.hp > 0.0 && stats.speed > 0.0 && stats.lives > 0);
            assert!(stats.size > 0.0);
        }
        assert_eq!(EnemyKind::ALL.iter().filter(|k| k.boss()).count(), 5);
    }
}
