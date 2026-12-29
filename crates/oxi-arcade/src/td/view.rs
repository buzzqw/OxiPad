//! Scena e comandi del Tower Defense.

use super::campaign::{self, MISSIONS};
use super::map::{COLS, Cell, Map, PathLength, ROWS, Theme, Tile};
use super::sim::{
    ABILITY_COOLDOWN, Difficulty, Enemy, EnemyKind, EnemyTraits, FREEZE_COOLDOWN, Fx,
    METEOR_COOLDOWN, METEOR_RADIUS, Outcome, RELICS, STEP, Sim, Stats, TowerKind, ability_name,
};
use crate::Translate;
use crate::assets::{Assets, Glow};
use crate::config::GameConfig;
use crate::game::{Ctx, Game, Input, Key, Next, grouped, trf};
use crate::paint::{
    Align, Button, DIM, Floaters, GOLD, INK, LEAF, Layer, Painter, RED, Rect, Spark, Sparks, W,
    hex, hexa, rect,
};
use crate::records::Records;
use crate::rng::Rng;
use crate::terrain::{self, Ground, SQUASH};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Punti virtuali per cella, e angolo del campo.
const CELL: f32 = 64.0;
const ORIGIN: (f32, f32) = (64.0, 86.0);
/// Quanto sale sullo schermo un'unità di quota.
const RISE: f32 = 0.559;

fn sheet_of(kind: TowerKind, level: u8) -> &'static str {
    let names = match kind {
        TowerKind::Ballista => ["ballista1", "ballista2", "ballista3"],
        TowerKind::Cannon => ["cannon1", "cannon2", "cannon3"],
        TowerKind::Frost => ["frost1", "frost2", "frost3"],
        TowerKind::Storm => ["storm1", "storm2", "storm3"],
        TowerKind::Arcane => ["arcane1", "arcane2", "arcane3"],
        TowerKind::Dragon => ["dragon1", "dragon2", "dragon3"],
        TowerKind::Support | TowerKind::Alchemist => ["", "", ""],
    };
    names[level.clamp(1, 3) as usize - 1]
}

fn turret(kind: TowerKind) -> bool {
    matches!(
        kind,
        TowerKind::Ballista | TowerKind::Cannon | TowerKind::Dragon
    )
}

/// Quota da cui parte il colpo, in celle.
fn muzzle(kind: TowerKind, level: u8) -> f32 {
    let base = match kind {
        TowerKind::Ballista => 0.80,
        TowerKind::Cannon => 0.85,
        TowerKind::Frost => 1.0,
        TowerKind::Storm => 1.25,
        TowerKind::Arcane => 1.1,
        TowerKind::Dragon => 0.98,
        TowerKind::Support => 1.0,
        TowerKind::Alchemist => 0.9,
    };
    base + 0.12 * f32::from(level)
}

fn enemy_sheet(kind: EnemyKind) -> (&'static str, f32) {
    match kind {
        EnemyKind::Skeleton => ("skeleton", 1.0),
        EnemyKind::Raider => ("raider", 1.0),
        EnemyKind::Brute => ("brute", 1.0),
        EnemyKind::Knight => ("knight", 1.0),
        EnemyKind::Bat => ("bat", 1.0),
        EnemyKind::Shaman => ("shaman", 1.0),
        EnemyKind::Slime => ("slime", 1.0),
        EnemyKind::Slimelet => ("slime", 0.62),
        EnemyKind::Warlord => ("warlord", 1.0),
        EnemyKind::Wyrm => ("wyrm", 1.15),
        EnemyKind::Guardian => ("knight", 1.12),
        EnemyKind::Troll => ("brute", 1.12),
        EnemyKind::Hound => ("raider", 0.82),
        EnemyKind::Herald => ("shaman", 1.05),
        EnemyKind::Necromancer => ("shaman", 1.12),
        EnemyKind::Golem => ("brute", 1.35),
        EnemyKind::Harpy => ("bat", 1.22),
        EnemyKind::Berserker => ("raider", 1.25),
        EnemyKind::Cluster => ("slime", 1.08),
        EnemyKind::Shard => ("slime", 0.55),
        EnemyKind::Wraith => ("skeleton", 0.98),
        EnemyKind::Dreadnought => ("wyrm", 1.3),
        EnemyKind::Necrocolossus => ("warlord", 1.18),
        EnemyKind::Leviathan => ("wyrm", 1.45),
    }
}

/// Colore distintivo per i nemici che riusano lo sprite di un altro tipo.
fn enemy_tint(kind: EnemyKind) -> Option<u32> {
    match kind {
        EnemyKind::Guardian => Some(0x5C_A8_FF),
        EnemyKind::Troll => Some(0x6C_D8_72),
        EnemyKind::Golem => Some(0xD8_A0_50),
        EnemyKind::Hound => Some(0x7C_D4_FF),
        EnemyKind::Berserker => Some(0xFF_5C_50),
        EnemyKind::Herald => Some(0xFF_D0_50),
        EnemyKind::Necromancer => Some(0xB0_6C_FF),
        EnemyKind::Harpy => Some(0xFF_7C_B4),
        EnemyKind::Slimelet => Some(0xB8_F0_60),
        EnemyKind::Cluster => Some(0xC0_88_FF),
        EnemyKind::Shard => Some(0x70_E8_F0),
        EnemyKind::Wraith => Some(0x9C_A8_FF),
        EnemyKind::Dreadnought => Some(0xFF_7C_40),
        EnemyKind::Leviathan => Some(0x50_D8_B0),
        EnemyKind::Necrocolossus => Some(0x9C_7C_FF),
        _ => None,
    }
}

/// Altezza della barra della vita sopra i piedi, in celle.
fn bar_height(kind: EnemyKind) -> f32 {
    match kind {
        EnemyKind::Slime => 0.68,
        EnemyKind::Slimelet => 0.45,
        EnemyKind::Brute => 1.12,
        EnemyKind::Warlord => 1.85,
        EnemyKind::Bat => 1.25,
        EnemyKind::Wyrm => 1.6,
        EnemyKind::Shaman => 1.05,
        EnemyKind::Guardian => 1.12,
        EnemyKind::Troll => 1.25,
        EnemyKind::Golem => 1.45,
        EnemyKind::Necromancer => 1.15,
        EnemyKind::Dreadnought => 1.72,
        EnemyKind::Necrocolossus => 1.75,
        EnemyKind::Leviathan => 1.95,
        _ => 0.92,
    }
}

fn trait_pip_colors(traits: EnemyTraits) -> Vec<u32> {
    let mut out = Vec::new();
    if traits.camo {
        out.push(0xB8_58_FF);
    }
    if traits.fortified {
        out.push(0xFF_9A_40);
    }
    if traits.regrow {
        out.push(0x60_F0_70);
    }
    if traits.shielded {
        out.push(0x4A_F0_FF);
    }
    if traits.splitter {
        out.push(0xF0_D0_40);
    }
    if traits.enraged {
        out.push(0xFF_40_40);
    }
    out
}

fn draw_trait_pips(p: &mut Painter, x: f32, y: f32, traits: EnemyTraits) {
    let colors = trait_pip_colors(traits);
    let total = colors.len() as f32;
    for (i, color) in colors.iter().enumerate() {
        let px = x + (i as f32 - (total - 1.0) / 2.0) * 8.0;
        p.disc(px, y, 3.2, hex(*color));
        p.disc(px, y, 1.4, hexa(0xFF_FF_FF, 0.7));
    }
}

const FLIGHT: f32 = 0.75;

fn aura_line(tr: Translate, s: &Stats) -> String {
    let mut parts = Vec::new();
    if s.aura_damage > 0.0 {
        parts.push(trf(
            tr,
            "Aura: +{}% danno",
            &[&((s.aura_damage * 100.0).round() as u32)],
        ));
    }
    if s.aura_rate > 0.0 {
        parts.push(trf(
            tr,
            "Aura: -{}% ricarica",
            &[&((s.aura_rate * 100.0).round() as u32)],
        ));
    }
    parts.join(" · ")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OptionField {
    StartingGold,
    Lives,
    WaveBonus,
    EarlyBonus,
    Interest,
    KillReward,
    WavesToWin,
    EnemyHp,
    EnemyHpWave,
    EnemySpeed,
    EnemySpeedWave,
    MapTheme,
    TowerCost,
    TowerDamage,
    TowerRange,
    TowerRate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsPage {
    Game,
    Enemies,
    Towers,
}

fn option_step(field: OptionField) -> i32 {
    match field {
        OptionField::Lives => 5,
        OptionField::EnemySpeedWave | OptionField::MapTheme => 1,
        OptionField::WavesToWin => 5,
        OptionField::EnemyHp | OptionField::EnemyHpWave | OptionField::EnemySpeed => 10,
        OptionField::Interest => 5,
        _ => 25,
    }
}

fn option_bounds(field: OptionField) -> (u32, u32) {
    match field {
        OptionField::StartingGold => (25, 300),
        OptionField::Lives => (5, 50),
        OptionField::WaveBonus | OptionField::EarlyBonus => (0, 200),
        OptionField::Interest => (0, 30),
        OptionField::KillReward => (25, 300),
        OptionField::WavesToWin => (5, 50),
        OptionField::EnemyHp | OptionField::EnemyHpWave | OptionField::EnemySpeed => (50, 200),
        OptionField::EnemySpeedWave => (0, 10),
        OptionField::MapTheme => (0, 4),
        OptionField::TowerCost
        | OptionField::TowerDamage
        | OptionField::TowerRange
        | OptionField::TowerRate => (25, 300),
    }
}

fn option_title(field: OptionField) -> &'static str {
    match field {
        OptionField::StartingGold => "Oro iniziale (%)",
        OptionField::Lives => "Vite iniziali",
        OptionField::WaveBonus => "Bonus fine ondata (%)",
        OptionField::EarlyBonus => "Bonus ondata anticipata (%)",
        OptionField::Interest => "Interesse sull'oro (%)",
        OptionField::KillReward => "Oro per uccisione (%)",
        OptionField::WavesToWin => "Ondate per vincere",
        OptionField::EnemyHp => "Vita nemici (%)",
        OptionField::EnemyHpWave => "Crescita vita per ondata (%)",
        OptionField::EnemySpeed => "Velocità nemici (%)",
        OptionField::EnemySpeedWave => "Velocità in più per ondata (%)",
        OptionField::MapTheme => "Tema mappa",
        OptionField::TowerCost => "Costo (%)",
        OptionField::TowerDamage => "Danno (%)",
        OptionField::TowerRange => "Raggio (%)",
        OptionField::TowerRate => "Cadenza (%)",
    }
}

fn option_value(config: &GameConfig, tower: usize, field: OptionField) -> u32 {
    let t = config.tower_tuning[tower.min(7)];
    match field {
        OptionField::StartingGold => config.starting_gold_pct,
        OptionField::Lives => config.lives,
        OptionField::WaveBonus => config.wave_bonus_pct,
        OptionField::EarlyBonus => config.early_bonus_pct,
        OptionField::Interest => config.interest_pct,
        OptionField::KillReward => config.kill_reward_pct,
        OptionField::WavesToWin => config.waves_to_win,
        OptionField::EnemyHp => config.enemy_hp_pct,
        OptionField::EnemyHpWave => config.enemy_hp_wave_pct,
        OptionField::EnemySpeed => config.enemy_speed_pct,
        OptionField::EnemySpeedWave => config.enemy_speed_wave_pct,
        OptionField::MapTheme => u32::from(config.map_theme),
        OptionField::TowerCost => t.cost_pct,
        OptionField::TowerDamage => t.damage_pct,
        OptionField::TowerRange => t.range_pct,
        OptionField::TowerRate => t.rate_pct,
    }
}

fn adjust_option(config: &mut GameConfig, tower: usize, field: OptionField, delta: i32) {
    let (min, max) = option_bounds(field);
    let clamp = |v: u32| -> u32 { (v as i32 + delta).clamp(min as i32, max as i32) as u32 };
    match field {
        OptionField::StartingGold => config.starting_gold_pct = clamp(config.starting_gold_pct),
        OptionField::Lives => config.lives = clamp(config.lives),
        OptionField::WaveBonus => config.wave_bonus_pct = clamp(config.wave_bonus_pct),
        OptionField::EarlyBonus => config.early_bonus_pct = clamp(config.early_bonus_pct),
        OptionField::Interest => config.interest_pct = clamp(config.interest_pct),
        OptionField::KillReward => config.kill_reward_pct = clamp(config.kill_reward_pct),
        OptionField::WavesToWin => config.waves_to_win = clamp(config.waves_to_win),
        OptionField::EnemyHp => config.enemy_hp_pct = clamp(config.enemy_hp_pct),
        OptionField::EnemyHpWave => config.enemy_hp_wave_pct = clamp(config.enemy_hp_wave_pct),
        OptionField::EnemySpeed => config.enemy_speed_pct = clamp(config.enemy_speed_pct),
        OptionField::EnemySpeedWave => {
            config.enemy_speed_wave_pct = clamp(config.enemy_speed_wave_pct)
        }
        OptionField::MapTheme => config.map_theme = clamp(u32::from(config.map_theme)) as u8,
        OptionField::TowerCost => {
            let t = &mut config.tower_tuning[tower.min(7)];
            t.cost_pct = clamp(t.cost_pct);
        }
        OptionField::TowerDamage => {
            let t = &mut config.tower_tuning[tower.min(7)];
            t.damage_pct = clamp(t.damage_pct);
        }
        OptionField::TowerRange => {
            let t = &mut config.tower_tuning[tower.min(7)];
            t.range_pct = clamp(t.range_pct);
        }
        OptionField::TowerRate => {
            let t = &mut config.tower_tuning[tower.min(7)];
            t.rate_pct = clamp(t.rate_pct);
        }
    }
}

fn option_display(tr: Translate, config: &GameConfig, tower: usize, field: OptionField) -> String {
    let value = option_value(config, tower, field);
    if field == OptionField::MapTheme {
        return tr(match value {
            1 => "Prateria",
            2 => "Deserto",
            3 => "Ghiacci",
            4 => "Vulcano",
            _ => "Automatico",
        });
    }
    if matches!(
        field,
        OptionField::StartingGold
            | OptionField::WaveBonus
            | OptionField::EarlyBonus
            | OptionField::Interest
            | OptionField::KillReward
            | OptionField::EnemyHp
            | OptionField::EnemyHpWave
            | OptionField::EnemySpeed
            | OptionField::EnemySpeedWave
            | OptionField::TowerCost
            | OptionField::TowerDamage
            | OptionField::TowerRange
            | OptionField::TowerRate
    ) {
        format!("{value}%")
    } else {
        value.to_string()
    }
}

fn popup_height(paths: usize) -> f32 {
    206.0 + 32.0 * paths as f32
}
fn popup_caption_y(paths: usize) -> f32 {
    80.0 + 32.0 * paths as f32
}
fn popup_ability_y(paths: usize) -> f32 {
    96.0 + 32.0 * paths as f32
}
fn popup_aim_y(paths: usize) -> f32 {
    130.0 + 32.0 * paths as f32
}
fn popup_sell_y(paths: usize) -> f32 {
    162.0 + 32.0 * paths as f32
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Mode {
    Arcade,
    Daily,
    BossRush,
    Heroic,
    Campaign(usize),
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Arcade => "Arcade",
            Mode::Daily => "Sfida del giorno",
            Mode::BossRush => "Boss rush",
            Mode::Heroic => "Eroica",
            Mode::Campaign(_) => "Campagna",
        }
    }

    fn note(self) -> &'static str {
        match self {
            Mode::Arcade => "Partita libera: scegli mappa, lunghezza e difficoltà",
            Mode::Daily => "Mappa, nemici e difficoltà fissi per oggi; record giornaliero",
            Mode::BossRush => "10 ondate, un boss diverso a ogni ondata",
            Mode::Heroic => "Torri +25% costo e nemici +15% velocità",
            Mode::Campaign(_) => "Campagna con 18 missioni, stelle e medaglie",
        }
    }
}

#[derive(Serialize, Deserialize)]
struct SavedGame {
    sim: Sim,
    mode: Mode,
}

fn today_days() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| (d.as_secs() / 86_400) as u32)
}

/// Data leggibile (YYYY-MM-DD) da giorni dall'epoca Unix.
fn date_label(days: u32) -> String {
    let z = i64::from(days) + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn daily_plan(day: u32) -> (u64, Theme, PathLength, Difficulty) {
    let seed = 0xD41_0000u64 ^ (u64::from(day) * 0x9E37_79B9);
    let theme = Theme::ALL[(day as usize) % 4];
    let length = PathLength::ALL[(day as usize / 4) % 3];
    let difficulty = Difficulty::ALL[(day as usize / 12) % 3];
    (seed, theme, length, difficulty)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    PickMap(usize),
    PickLevel(usize),
    PickLength(PathLength),
    NewMaps,
    Start,
    Kind(TowerKind),
    Meteor,
    Freeze,
    Wave,
    Speed,
    Pause,
    Resume,
    Again,
    Menu,
    Close,
    Upgrade(u8),
    Sell,
    Aim,
    Endless,
    Options,
    CloseOptions,
    ToggleUnlockAll,
    ToggleTuning,
    Tab(SettingsPage),
    Adjust(OptionField, i32),
    TowerPick(i32),
    AutoStart,
    ResetConfig,
    Bestiary,
    CloseBestiary,
    BestiaryPick(i32),
    Relic(usize),
    Ability,
    Preview,
    ClosePreview,
    ModeSelect(Mode),
    OpenCampaign,
    CloseCampaign,
    StartCampaign(usize),
    ResumeSaved,
}

enum Flash {
    Bolt(Vec<(f32, f32)>),
    Beam((f32, f32), (f32, f32)),
    Ring((f32, f32), f32, u32),
    Scorch((f32, f32), f32),
    Meteor((f32, f32)),
}

struct Corpse {
    kind: EnemyKind,
    pos: (f32, f32),
    frame: usize,
    age: f32,
}

pub struct Tower {
    choices: Vec<Map>,
    pick: usize,
    difficulty: Difficulty,
    length: PathLength,
    mode: Mode,
    saved: Option<SavedGame>,
    save_path: Option<PathBuf>,
    autosave_tick: f32,
    campaign_open: bool,
    campaign_unlocked: [bool; 18],
    preview_open: bool,
    sim: Option<Sim>,
    speed: f32,
    paused: bool,
    placing: Option<TowerKind>,
    aiming_meteor: bool,
    selected: Option<Cell>,
    spare: f32,
    clock: f32,
    shake: f32,
    sparks: Sparks,
    floaters: Floaters,
    flashes: Vec<(Flash, f32)>,
    corpses: Vec<Corpse>,
    /// Alberi e rocce attorno al campo: `(x, y, fotogramma, scala)`.
    woods: Vec<(f32, f32, usize, f32)>,
    banner: Option<(String, f32)>,
    new_record: bool,
    recorded: bool,
    waiting: bool,
    config: GameConfig,
    options_open: bool,
    options_page: SettingsPage,
    settings_tower: usize,
    bestiary_open: bool,
    bestiary_index: usize,
    rng: Rng,
}

fn new_choices(rng: &mut Rng, length: PathLength, map_theme: u8) -> Vec<Map> {
    if (1..=4).contains(&map_theme) {
        let theme = Theme::ALL[(map_theme - 1) as usize];
        return (0..3)
            .map(|_| Map::generate_with(rng.next(), theme, length))
            .collect();
    }
    let mut themes = Theme::ALL;
    rng.shuffle(&mut themes);
    themes[..3]
        .iter()
        .map(|theme| Map::generate_with(rng.next(), *theme, length))
        .collect()
}

/// Bosco fuori dal campo, più fitto lontano dai bordi e mai sulla
/// strada che arriva al portale.
fn plant(map: &Map) -> Vec<(f32, f32, usize, f32)> {
    let mut rng = Rng::new(map.seed ^ 0x77);
    let mut woods = Vec::new();
    let entry = map.line[0].1;
    let (cols, rows) = (COLS as f32, ROWS as f32);
    let mut y = terrain::Y0 + 0.4;
    while y < terrain::Y1 {
        let mut x = terrain::X0;
        while x < terrain::X1 {
            let at = (x + rng.range(-0.35, 0.35), y + rng.range(-0.3, 0.3));
            let outside = at.0 < -0.45 || at.0 > cols + 0.5 || at.1 < -0.35 || at.1 > rows + 0.95;
            let road = at.0 < 0.5 && (at.1 - entry).abs() < 1.15;
            let gate = at.0 > cols - 0.4 && (at.1 - map.line[map.line.len() - 1].1).abs() < 1.6;
            if outside && !road && !gate && rng.unit() < 0.72 {
                let pick = map.theme as usize * 6 + rng.below(6);
                woods.push((at.0, at.1, pick, rng.range(0.85, 1.35)));
            }
            x += 0.95;
        }
        y += 0.8;
    }
    woods
}

impl Default for Tower {
    fn default() -> Self {
        Self::new(GameConfig::default())
    }
}

impl Tower {
    pub fn new(config: GameConfig) -> Self {
        Self::new_with_save(config, None)
    }

    pub fn new_with_save(config: GameConfig, save_path: Option<PathBuf>) -> Self {
        let mut rng = Rng::new(Rng::seed_now());
        let length = PathLength::Medium;
        let choices = new_choices(&mut rng, length, config.map_theme);
        let woods = plant(&choices[0]);
        let saved = save_path
            .as_ref()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice::<SavedGame>(&bytes).ok())
            .filter(|saved| {
                saved.sim.outcome == Outcome::Playing
                    && saved.sim.wave > 0
                    && saved.sim.config.map_theme <= 4
            });
        Self {
            choices,
            pick: 0,
            difficulty: Difficulty::Normal,
            length,
            mode: Mode::Arcade,
            saved,
            save_path,
            autosave_tick: 0.0,
            campaign_open: false,
            campaign_unlocked: [
                true, false, false, false, false, false, false, false, false, false, false, false,
                false, false, false, false, false, false,
            ],
            preview_open: false,
            sim: None,
            speed: 1.0,
            paused: false,
            placing: None,
            aiming_meteor: false,
            selected: None,
            spare: 0.0,
            clock: 0.0,
            shake: 0.0,
            sparks: Sparks::default(),
            floaters: Floaters::default(),
            flashes: Vec::new(),
            corpses: Vec::new(),
            woods,
            banner: None,
            new_record: false,
            recorded: false,
            waiting: true,
            config,
            options_open: false,
            options_page: SettingsPage::Game,
            settings_tower: 0,
            bestiary_open: false,
            bestiary_index: 0,
            rng,
        }
    }

    fn map(&self) -> &Map {
        self.sim
            .as_ref()
            .map_or(&self.choices[self.pick], |sim| &sim.map)
    }

    fn origin(&self) -> (f32, f32) {
        let k = self.shake * self.shake * 9.0;
        (
            ORIGIN.0 + k * (self.clock * 71.0).sin(),
            ORIGIN.1 + k * (self.clock * 57.0).cos(),
        )
    }

    fn at(&self, x: f32, y: f32, z: f32) -> (f32, f32) {
        let o = self.origin();
        (o.0 + x * CELL, o.1 + y * CELL * SQUASH - z * CELL * RISE)
    }

    fn cell_under(mouse: (f32, f32)) -> Cell {
        let (x, y) = Self::world(mouse);
        (x.floor() as i32, y.floor() as i32)
    }

    fn world(mouse: (f32, f32)) -> (f32, f32) {
        (
            (mouse.0 - ORIGIN.0) / CELL,
            (mouse.1 - ORIGIN.1) / (CELL * SQUASH),
        )
    }

    /// La torre indicata: anche puntando la sua cima, che esce dalla cella.
    fn tower_under(&self, mouse: (f32, f32)) -> Option<Cell> {
        let sim = self.sim.as_ref()?;
        let cell = Self::cell_under(mouse);
        if sim.tower_at(cell).is_some() {
            return Some(cell);
        }
        let below = (cell.0, cell.1 + 1);
        let (_, y) = Self::world(mouse);
        (sim.tower_at(below).is_some() && y - y.floor() > 0.35 && !sim.can_build(cell))
            .then_some(below)
    }

    fn over_ui(mouse: (f32, f32)) -> bool {
        mouse.1 > 680.0 || mouse.1 < 62.0
    }

    fn playing(&self) -> bool {
        !self.paused
            && self
                .sim
                .as_ref()
                .is_some_and(|sim| sim.outcome == Outcome::Playing)
    }

    fn popup(&self) -> Option<Rect> {
        let cell = self.selected?;
        let paths = self
            .sim
            .as_ref()
            .and_then(|sim| sim.tower_at(cell).map(|i| sim.towers[i].path_count()))
            .unwrap_or(3);
        let height = popup_height(paths);
        let (x, y) = (
            ORIGIN.0 + (cell.0 as f32 + 0.5) * CELL,
            ORIGIN.1 + cell.1 as f32 * CELL * SQUASH,
        );
        let left = if x > 860.0 { x - 300.0 } else { x + 50.0 };
        Some(rect(
            left,
            (y - 80.0).clamp(70.0, (680.0 - height).max(70.0)),
            250.0,
            height,
        ))
    }

    fn persist_config(&self, records: &mut Records) {
        records.set_config(self.config);
        records.save();
    }

    fn option_buttons(&self, tr: Translate) -> Vec<Button<Act>> {
        let mut out = Vec::new();
        for (i, page) in [
            SettingsPage::Game,
            SettingsPage::Enemies,
            SettingsPage::Towers,
        ]
        .into_iter()
        .enumerate()
        {
            let label = match page {
                SettingsPage::Game => "Gioco",
                SettingsPage::Enemies => "Nemici",
                SettingsPage::Towers => "Torri",
            };
            let b = Button::new(
                Act::Tab(page),
                rect(280.0 + 190.0 * i as f32, 124.0, 170.0, 40.0),
                tr(label),
            );
            out.push(if page == self.options_page {
                b.primary()
            } else {
                b
            });
        }
        let row = |out: &mut Vec<Button<Act>>, field: OptionField, y: f32| {
            let step = option_step(field);
            let (min, max) = option_bounds(field);
            let value = option_value(&self.config, self.settings_tower, field);
            out.push(
                Button::new(
                    Act::Adjust(field, -step),
                    rect(740.0, y - 17.0, 44.0, 34.0),
                    "−",
                )
                .enabled(value > min),
            );
            out.push(
                Button::new(
                    Act::Adjust(field, step),
                    rect(966.0, y - 17.0, 44.0, 34.0),
                    "+",
                )
                .enabled(value < max),
            );
        };
        match self.options_page {
            SettingsPage::Game => {
                let fields = [
                    OptionField::StartingGold,
                    OptionField::Lives,
                    OptionField::WaveBonus,
                    OptionField::EarlyBonus,
                    OptionField::Interest,
                    OptionField::KillReward,
                    OptionField::WavesToWin,
                    OptionField::MapTheme,
                ];
                for (i, field) in fields.into_iter().enumerate() {
                    row(&mut out, field, 210.0 + 54.0 * i as f32);
                }
            }
            SettingsPage::Enemies => {
                let fields = [
                    OptionField::EnemyHp,
                    OptionField::EnemyHpWave,
                    OptionField::EnemySpeed,
                    OptionField::EnemySpeedWave,
                ];
                for (i, field) in fields.into_iter().enumerate() {
                    row(&mut out, field, 210.0 + 58.0 * i as f32);
                }
            }
            SettingsPage::Towers => {
                let unlock = Button::new(
                    Act::ToggleUnlockAll,
                    rect(300.0, 196.0, 700.0, 42.0),
                    format!(
                        "{}: {}",
                        tr("Sblocca tutte le vie (5/5)"),
                        if self.config.unlock_all_paths {
                            tr("SÌ")
                        } else {
                            tr("NO")
                        }
                    ),
                );
                out.push(if self.config.unlock_all_paths {
                    unlock.primary()
                } else {
                    unlock
                });
                let tuning = Button::new(
                    Act::ToggleTuning,
                    rect(300.0, 248.0, 700.0, 42.0),
                    format!(
                        "{}: {}",
                        tr("Abilita tuning torri (avanzato)"),
                        if self.config.tuning_enabled {
                            tr("SÌ")
                        } else {
                            tr("NO")
                        }
                    ),
                );
                out.push(if self.config.tuning_enabled {
                    tuning.primary()
                } else {
                    tuning
                });
                if self.config.tuning_enabled {
                    out.push(Button::new(
                        Act::TowerPick(-1),
                        rect(300.0, 366.0, 44.0, 36.0),
                        "<",
                    ));
                    out.push(Button::new(
                        Act::TowerPick(1),
                        rect(936.0, 366.0, 44.0, 36.0),
                        ">",
                    ));
                    let fields = [
                        OptionField::TowerCost,
                        OptionField::TowerDamage,
                        OptionField::TowerRange,
                        OptionField::TowerRate,
                    ];
                    for (i, field) in fields.into_iter().enumerate() {
                        row(&mut out, field, 438.0 + 52.0 * i as f32);
                    }
                }
            }
        }
        out.push(Button::new(
            Act::ResetConfig,
            rect(300.0, 642.0, 260.0, 44.0),
            tr("Ripristina default"),
        ));
        out.push(Button::new(
            Act::CloseOptions,
            rect(760.0, 642.0, 240.0, 44.0),
            tr("Chiudi"),
        ));
        out
    }

    fn bestiary_buttons(&self, tr: Translate) -> Vec<Button<Act>> {
        vec![
            Button::new(Act::BestiaryPick(-1), rect(300.0, 176.0, 48.0, 38.0), "<"),
            Button::new(Act::BestiaryPick(1), rect(932.0, 176.0, 48.0, 38.0), ">"),
            Button::new(
                Act::CloseBestiary,
                rect(520.0, 660.0, 240.0, 44.0),
                tr("Chiudi"),
            ),
        ]
    }

    fn campaign_buttons(&self, tr: Translate) -> Vec<Button<Act>> {
        let mut out = Vec::new();
        for (i, unlocked) in self
            .campaign_unlocked
            .iter()
            .enumerate()
            .take(MISSIONS.len())
        {
            let col = (i % 3) as f32;
            let row = (i / 3) as f32;
            let r = rect(170.0 + 315.0 * col, 130.0 + 88.0 * row, 300.0, 80.0);
            out.push(Button::new(Act::StartCampaign(i), r, "").enabled(*unlocked));
        }
        out.push(Button::new(
            Act::CloseCampaign,
            rect(520.0, 674.0, 240.0, 40.0),
            tr("Torna all'arcade"),
        ));
        out
    }

    fn mode_buttons(&self, tr: Translate) -> Vec<Button<Act>> {
        let mut out = Vec::new();
        let modes = [
            (Mode::Arcade, Act::ModeSelect(Mode::Arcade)),
            (Mode::Daily, Act::ModeSelect(Mode::Daily)),
            (Mode::BossRush, Act::ModeSelect(Mode::BossRush)),
            (Mode::Heroic, Act::ModeSelect(Mode::Heroic)),
        ];
        for (i, (mode, act)) in modes.into_iter().enumerate() {
            let b = Button::new(
                act,
                rect(125.0 + 210.0 * i as f32, 598.0, 190.0, 34.0),
                tr(mode.name()),
            );
            out.push(if self.mode == mode { b.primary() } else { b });
        }
        let b = Button::new(
            Act::OpenCampaign,
            rect(125.0 + 210.0 * 4.0, 598.0, 190.0, 34.0),
            tr("Campagna"),
        );
        out.push(if matches!(self.mode, Mode::Campaign(_)) {
            b.primary()
        } else {
            b
        });
        out
    }

    fn relic_buttons(&self, tr: Translate, offer: &[u8]) -> Vec<Button<Act>> {
        let mut out = Vec::new();
        for (i, id) in offer.iter().enumerate() {
            let (name, _) = super::sim::RELICS[(*id as usize).min(super::sim::RELICS.len() - 1)];
            out.push(Button::new(
                Act::Relic(i),
                rect(330.0 + 220.0 * i as f32, 420.0, 200.0, 54.0),
                tr(name),
            ));
        }
        out
    }

    fn buttons(&self, tr: Translate) -> Vec<Button<Act>> {
        let mut out = Vec::new();
        let Some(sim) = &self.sim else {
            if self.options_open {
                return self.option_buttons(tr);
            }
            if self.bestiary_open {
                return self.bestiary_buttons(tr);
            }
            if self.campaign_open {
                return self.campaign_buttons(tr);
            }
            out.extend(self.mode_buttons(tr));
            for i in 0..3 {
                out.push(Button::new(Act::PickMap(i), card(i), ""));
            }
            for (i, l) in PathLength::ALL.iter().enumerate() {
                let r = rect(385.0 + 175.0 * i as f32, 484.0, 160.0, 38.0);
                let b = Button::new(Act::PickLength(*l), r, tr(l.name()));
                out.push(if *l == self.length { b.primary() } else { b });
            }
            for (i, d) in Difficulty::ALL.iter().enumerate() {
                let r = rect(385.0 + 175.0 * i as f32, 548.0, 160.0, 40.0);
                let b = Button::new(Act::PickLevel(i), r, tr(d.name()));
                out.push(if *d == self.difficulty {
                    b.primary()
                } else {
                    b
                });
            }
            out.push(Button::new(
                Act::Menu,
                rect(155.0, 654.0, 90.0, 44.0),
                tr("Altri giochi"),
            ));
            out.push(Button::new(
                Act::Options,
                rect(253.0, 654.0, 110.0, 44.0),
                tr("Opzioni"),
            ));
            out.push(Button::new(
                Act::Bestiary,
                rect(371.0, 654.0, 130.0, 44.0),
                tr("Bestiario"),
            ));
            out.push(Button::new(
                Act::NewMaps,
                rect(509.0, 654.0, 150.0, 44.0),
                tr("Nuove mappe"),
            ));
            if self.saved.is_some() {
                out.push(
                    Button::new(
                        Act::ResumeSaved,
                        rect(667.0, 654.0, 150.0, 44.0),
                        tr("Riprendi partita"),
                    )
                    .primary(),
                );
            }
            out.push(
                Button::new(
                    Act::Start,
                    rect(825.0, 654.0, 290.0, 44.0),
                    tr("Alla battaglia!"),
                )
                .primary(),
            );
            return out;
        };
        if let Some(offer) = &sim.relic_offer {
            return self.relic_buttons(tr, offer);
        }
        if self.preview_open {
            return vec![Button::new(
                Act::ClosePreview,
                rect(520.0, 654.0, 240.0, 44.0),
                tr("Chiudi"),
            )];
        }
        let side = rect(520.0, 0.0, 240.0, 46.0);
        let stacked = |i: f32| rect(side.x, 392.0 + i * 56.0, side.w, side.h);
        match sim.outcome {
            Outcome::Won => {
                out.push(
                    Button::new(Act::Endless, stacked(0.0), tr("Continua all'infinito")).primary(),
                );
                out.push(Button::new(Act::Again, stacked(1.0), tr("Nuova partita")));
                out.push(Button::new(Act::Menu, stacked(2.0), tr("Altri giochi")));
                out.push(Button::new(
                    Act::Close,
                    stacked(3.0),
                    tr("Torna all'editor"),
                ));
                return out;
            }
            Outcome::Lost => {
                out.push(Button::new(Act::Again, stacked(0.0), tr("Nuova partita")).primary());
                out.push(Button::new(Act::Menu, stacked(1.0), tr("Altri giochi")));
                out.push(Button::new(
                    Act::Close,
                    stacked(2.0),
                    tr("Torna all'editor"),
                ));
                return out;
            }
            Outcome::Playing if self.paused => {
                out.push(Button::new(Act::Resume, stacked(-1.0), tr("Riprendi")).primary());
                out.push(Button::new(Act::Again, stacked(0.0), tr("Nuova partita")));
                out.push(Button::new(Act::Menu, stacked(1.0), tr("Altri giochi")));
                out.push(Button::new(
                    Act::Close,
                    stacked(2.0),
                    tr("Torna all'editor"),
                ));
                return out;
            }
            Outcome::Playing => {}
        }
        self.controls(tr, sim)
    }

    /// Comandi di gioco: si vedono anche sotto la finestra di pausa.
    fn controls(&self, tr: Translate, sim: &Sim) -> Vec<Button<Act>> {
        let mut out = Vec::new();
        if let (Some(r), Some(i)) = (self.popup(), self.selected.and_then(|c| sim.tower_at(c))) {
            let tower = &sim.towers[i];
            let n = tower.path_count();
            for path in 0..n {
                let Some(def) = tower.path_def(path) else {
                    continue;
                };
                let rank = tower.paths[path] as usize;
                let cost = tower.upgrade_cost_for(path, sim.config.unlock_all_paths);
                let label = match cost {
                    Some(cost) => format!("{} {}/5 · {}", tr(def.name), rank + 1, cost),
                    None => format!("{} {}/5", tr(def.name), rank),
                };
                let can = cost.is_some_and(|cost| sim.gold >= cost);
                out.push(
                    Button::new(
                        Act::Upgrade(path as u8),
                        rect(
                            r.x + 12.0,
                            r.y + 74.0 + 32.0 * path as f32,
                            r.w - 24.0,
                            28.0,
                        ),
                        label,
                    )
                    .enabled(can),
                );
            }
            let ready = tower.ability_wait <= 0.0;
            let ability_label = if ready {
                trf(tr, "Abilità: {}", &[&tr(ability_name(tower.kind))])
            } else {
                trf(
                    tr,
                    "{} fra {} s",
                    &[
                        &tr(ability_name(tower.kind)),
                        &(tower.ability_wait.ceil() as u32),
                    ],
                )
            };
            out.push(
                Button::new(
                    Act::Ability,
                    rect(r.x + 12.0, r.y + popup_ability_y(n), r.w - 24.0, 28.0),
                    ability_label,
                )
                .enabled(ready),
            );
            out.push(Button::new(
                Act::Aim,
                rect(r.x + 12.0, r.y + popup_aim_y(n), r.w - 24.0, 28.0),
                tr(tower.aim.name()),
            ));
            out.push(Button::new(
                Act::Sell,
                rect(r.x + 12.0, r.y + popup_sell_y(n), r.w - 24.0, 28.0),
                trf(tr, "Vendi: +{}", &[&sim.sell_refund(i)]),
            ));
        }
        let auto = Button::new(Act::AutoStart, rect(1054.0, 16.0, 68.0, 38.0), "AUTO");
        out.push(if sim.config.auto_start_wave {
            auto.primary()
        } else {
            auto
        });
        let speed_label = if self.speed.fract() == 0.0 {
            format!("×{}", self.speed as u32)
        } else {
            format!("×{:.1}", self.speed)
        };
        out.push(Button::new(
            Act::Speed,
            rect(1130.0, 16.0, 62.0, 38.0),
            speed_label,
        ));
        out.push(Button::new(
            Act::Pause,
            rect(1200.0, 16.0, 62.0, 38.0),
            "II",
        ));
        for (i, kind) in TowerKind::ALL.into_iter().enumerate() {
            let b = Button::new(Act::Kind(kind), tower_card(i), "");
            out.push(b.enabled(sim.kind_allowed(kind) && sim.gold >= sim.build_cost(kind)));
        }
        out.push(
            Button::new(Act::Meteor, rect(24.0, 698.0, 84.0, 84.0), "")
                .enabled(sim.allow_magic && sim.meteor_wait <= 0.0),
        );
        out.push(
            Button::new(Act::Freeze, rect(118.0, 698.0, 84.0, 84.0), "")
                .enabled(sim.allow_magic && sim.freeze_wait <= 0.0),
        );
        out.push(Button::new(
            Act::Preview,
            rect(1022.0, 684.0, 240.0, 56.0),
            "",
        ));
        let label = if sim.wave == 0 {
            tr("Prima ondata")
        } else if sim.countdown.is_finite() {
            trf(tr, "Chiama subito (+{})", &[&sim.early_bonus()])
        } else {
            tr("Ondata in corso")
        };
        out.push(
            Button::new(Act::Wave, rect(1022.0, 746.0, 240.0, 40.0), label)
                .enabled(sim.wave_ready())
                .primary(),
        );
        out
    }

    fn act(&mut self, act: Act, ctx: &mut Ctx) {
        match act {
            Act::PickMap(i) => {
                if i < self.choices.len() {
                    self.pick = i;
                    self.woods = plant(&self.choices[i]);
                }
            }
            Act::PickLevel(i) => self.difficulty = Difficulty::ALL[i],
            Act::PickLength(length) => {
                self.length = length;
                self.choices = new_choices(&mut self.rng, length, self.config.map_theme);
                self.pick = 0;
                self.woods = plant(&self.choices[0]);
            }
            Act::NewMaps => {
                self.choices = new_choices(&mut self.rng, self.length, self.config.map_theme);
                self.pick = 0;
                self.woods = plant(&self.choices[0]);
            }
            Act::Start => {
                if let Some(path) = &self.save_path {
                    let _ = std::fs::remove_file(path);
                }
                self.saved = None;
                self.autosave_tick = 0.0;
                let (seed, theme, length, difficulty, config) = match self.mode {
                    Mode::Campaign(i) => {
                        let sim = campaign::start(i);
                        let Some(sim) = sim else { return };
                        self.sim = Some(sim);
                        self.speed = 1.0;
                        self.paused = false;
                        self.options_open = false;
                        self.campaign_open = false;
                        self.preview_open = false;
                        self.recorded = false;
                        self.new_record = false;
                        self.banner = Some((
                            (ctx.tr)("Missione della campagna: difendi il castello"),
                            0.0,
                        ));
                        return;
                    }
                    Mode::Daily => {
                        let day = today_days();
                        let (seed, theme, length, difficulty) = daily_plan(day);
                        let config = GameConfig {
                            waves_to_win: 20,
                            lives: 20,
                            map_theme: theme as u8 + 1,
                            ..Default::default()
                        };
                        (seed, theme, length, difficulty, config)
                    }
                    Mode::BossRush => {
                        let map = &self.choices[self.pick];
                        let mut config = self.config;
                        config.waves_to_win = 10;
                        config.map_theme = map.theme as u8 + 1;
                        (map.seed, map.theme, map.length, self.difficulty, config)
                    }
                    Mode::Heroic => {
                        let map = &self.choices[self.pick];
                        let mut config = self.config;
                        config.map_theme = map.theme as u8 + 1;
                        (map.seed, map.theme, map.length, self.difficulty, config)
                    }
                    Mode::Arcade => {
                        let map = &self.choices[self.pick];
                        (
                            map.seed,
                            map.theme,
                            map.length,
                            self.difficulty,
                            self.config,
                        )
                    }
                };
                let mut sim = Sim::with_options(seed, theme, length, difficulty, config);
                if self.mode == Mode::BossRush {
                    sim.boss_rush = true;
                    sim.gold += 180;
                } else if self.mode == Mode::Heroic {
                    sim.heroic = true;
                }
                self.sim = Some(sim);
                self.speed = 1.0;
                self.paused = false;
                self.options_open = false;
                self.campaign_open = false;
                self.preview_open = false;
                self.recorded = false;
                self.new_record = false;
                let text = match self.mode {
                    Mode::Daily => "Sfida del giorno: mappa e nemici fissi per oggi",
                    Mode::BossRush => "Boss rush: un boss a ogni ondata!",
                    Mode::Heroic => "Modalità eroica: torri più care, nemici più veloci",
                    _ => "Costruisci le prime torri, poi chiama l'ondata",
                };
                self.banner = Some(((ctx.tr)(text), 0.0));
            }
            Act::ModeSelect(mode) => {
                self.mode = mode;
                self.campaign_open = false;
                if mode == Mode::Daily {
                    let day = today_days();
                    let (seed, theme, length, _) = daily_plan(day);
                    self.choices = vec![Map::generate_with(seed, theme, length)];
                    self.pick = 0;
                    self.woods = plant(&self.choices[0]);
                } else if !self.options_open && self.choices.len() < 3 {
                    self.choices = new_choices(&mut self.rng, self.length, self.config.map_theme);
                    self.pick = 0;
                    self.woods = plant(&self.choices[0]);
                }
            }
            Act::OpenCampaign => {
                self.campaign_open = true;
                self.options_open = false;
                self.bestiary_open = false;
                for (i, unlocked) in self.campaign_unlocked.iter_mut().enumerate() {
                    *unlocked = campaign::unlocked(ctx.records, i);
                }
            }
            Act::CloseCampaign => {
                self.campaign_open = false;
                if matches!(self.mode, Mode::Campaign(_)) {
                    self.mode = Mode::Arcade;
                }
            }
            Act::ResumeSaved => {
                let Some(saved) = self.saved.take() else {
                    return;
                };
                self.mode = saved.mode;
                self.sim = Some(saved.sim);
                self.speed = 1.0;
                self.paused = false;
                self.placing = None;
                self.selected = None;
                self.aiming_meteor = false;
                self.preview_open = false;
                self.recorded = false;
                self.new_record = false;
                self.autosave_tick = 0.0;
                self.banner = Some(((ctx.tr)("Partita ripristinata"), 0.0));
            }
            Act::StartCampaign(i) => {
                self.mode = Mode::Campaign(i);
                self.campaign_open = false;
                self.act(Act::Start, ctx);
            }
            Act::Options => {
                self.options_open = true;
                self.bestiary_open = false;
            }
            Act::CloseOptions => self.options_open = false,
            Act::Bestiary => {
                self.bestiary_open = true;
                self.options_open = false;
            }
            Act::CloseBestiary => self.bestiary_open = false,
            Act::BestiaryPick(delta) => {
                let n = EnemyKind::ALL.len() as i32;
                self.bestiary_index = (self.bestiary_index as i32 + delta).rem_euclid(n) as usize;
            }
            Act::ToggleUnlockAll => {
                self.config.unlock_all_paths = !self.config.unlock_all_paths;
                self.persist_config(ctx.records);
            }
            Act::ToggleTuning => {
                self.config.tuning_enabled = !self.config.tuning_enabled;
                self.persist_config(ctx.records);
            }
            Act::Tab(page) => self.options_page = page,
            Act::TowerPick(delta) => {
                let n = TowerKind::ALL.len() as i32;
                self.settings_tower = (self.settings_tower as i32 + delta).rem_euclid(n) as usize;
            }
            Act::Adjust(field, delta) => {
                adjust_option(&mut self.config, self.settings_tower, field, delta);
                if field == OptionField::MapTheme && self.sim.is_none() {
                    self.choices = new_choices(&mut self.rng, self.length, self.config.map_theme);
                    self.pick = 0;
                    self.woods = plant(&self.choices[0]);
                }
                self.persist_config(ctx.records);
            }
            Act::ResetConfig => {
                self.config = GameConfig::default();
                if self.sim.is_none() {
                    self.choices = new_choices(&mut self.rng, self.length, self.config.map_theme);
                    self.pick = 0;
                    self.woods = plant(&self.choices[0]);
                }
                self.persist_config(ctx.records);
            }
            Act::AutoStart => {
                self.config.auto_start_wave = !self.config.auto_start_wave;
                if let Some(sim) = &mut self.sim {
                    sim.config.auto_start_wave = self.config.auto_start_wave;
                    if sim.config.auto_start_wave
                        && sim.wave_ready()
                        && sim.countdown.is_finite()
                        && sim.countdown > 1.0
                    {
                        sim.countdown = 1.0;
                    }
                }
                self.persist_config(ctx.records);
            }
            Act::Kind(kind) => {
                self.placing = (self.placing != Some(kind)).then_some(kind);
                self.selected = None;
                self.aiming_meteor = false;
            }
            Act::Meteor => {
                self.aiming_meteor = !self.aiming_meteor;
                self.placing = None;
                self.selected = None;
            }
            Act::Freeze => {
                if let Some(sim) = &mut self.sim {
                    sim.cast_freeze();
                }
            }
            Act::Wave => {
                if let Some(sim) = &mut self.sim {
                    sim.next_wave();
                }
            }
            Act::Speed => {
                self.speed = match self.speed {
                    s if s < 0.75 => 1.0,
                    s if s < 1.5 => 2.0,
                    s if s < 2.5 => 3.0,
                    _ => 0.5,
                };
            }
            Act::Relic(choice) => {
                if let Some(sim) = &mut self.sim {
                    sim.choose_relic(choice);
                }
            }
            Act::Ability => {
                if let Some(sim) = &mut self.sim
                    && let Some(i) = self.selected.and_then(|cell| sim.tower_at(cell))
                {
                    sim.cast_ability(i);
                }
            }
            Act::Preview => {
                self.preview_open = !self.preview_open;
                self.placing = None;
                self.selected = None;
            }
            Act::ClosePreview => self.preview_open = false,
            Act::Pause => self.paused = true,
            Act::Resume => self.paused = false,
            Act::Again => {
                self.record(ctx.records);
                let mode = self.mode;
                self.sim = None;
                self.placing = None;
                self.selected = None;
                self.aiming_meteor = false;
                self.preview_open = false;
                self.sparks.clear();
                self.floaters.clear();
                self.flashes.clear();
                self.corpses.clear();
                self.banner = None;
                match mode {
                    Mode::Campaign(i) => {
                        self.act(Act::StartCampaign(i), ctx);
                    }
                    Mode::Daily | Mode::BossRush | Mode::Heroic => {
                        self.act(Act::Start, ctx);
                    }
                    Mode::Arcade => {
                        self.act(Act::NewMaps, ctx);
                        self.act(Act::Start, ctx);
                    }
                }
            }
            Act::Menu => {
                self.record(ctx.records);
                self.paused = self.sim.is_some();
                ctx.next = Next::Menu;
            }
            Act::Close => {
                self.record(ctx.records);
                ctx.next = Next::Close;
            }
            Act::Upgrade(_) | Act::Sell | Act::Aim => {
                let Some(sim) = &mut self.sim else { return };
                let Some(i) = self.selected.and_then(|cell| sim.tower_at(cell)) else {
                    return;
                };
                match act {
                    Act::Upgrade(path) => {
                        sim.upgrade_path(i, path as usize);
                    }
                    Act::Sell => {
                        sim.sell(i);
                        self.selected = None;
                    }
                    _ => sim.towers[i].aim = sim.towers[i].aim.next(),
                }
            }
            Act::Endless => {
                if let Some(sim) = &mut self.sim {
                    sim.continue_endless();
                }
                self.recorded = false;
            }
        }
    }

    fn record(&mut self, records: &mut Records) {
        let Some(sim) = &self.sim else { return };
        if self.config.sandbox() {
            return;
        }
        match self.mode {
            Mode::Arcade => {
                let score = records.raise(|r| &mut r.tower_score, sim.score);
                let wave = records.raise(|r| &mut r.tower_wave, sim.wave);
                let d = self.difficulty as usize;
                let level_score = records.raise(|r| &mut r.tower_best_score[d], sim.score);
                let level_wave = records.raise(|r| &mut r.tower_best_wave[d], sim.wave);
                self.new_record |= score || wave || level_score || level_wave;
            }
            Mode::Daily => {
                let day = today_days();
                let new = records.daily_score(day, sim.score);
                self.new_record |= new;
            }
            Mode::Campaign(i) => {
                let stars = campaign::stars_for(sim);
                if stars > 0 {
                    let new = records.campaign_star(i, stars);
                    self.new_record |= new;
                    for (j, unlocked) in self.campaign_unlocked.iter_mut().enumerate() {
                        *unlocked = campaign::unlocked(records, j);
                    }
                    if stars == 3 {
                        records.unlock(4);
                    }
                }
            }
            _ => {}
        }
        // Obiettivi locali.
        if sim.outcome == Outcome::Won {
            records.unlock(0);
            if sim.lives >= sim.config.lives {
                records.unlock(2);
            }
            if sim.boss_rush && sim.wave >= 10 {
                records.unlock(5);
            }
        }
        if sim.wave >= 30 {
            records.unlock(1);
        }
        if sim.score >= 10_000 {
            records.unlock(3);
        }
    }

    /// Trasforma gli eventi della partita in luci e particelle.
    fn autosave(&mut self, dt: f32) {
        let Some(path) = self.save_path.clone() else {
            return;
        };
        let Some(sim) = self.sim.as_ref() else { return };
        if sim.outcome != Outcome::Playing {
            let _ = std::fs::remove_file(&path);
            return;
        }
        if sim.wave == 0 && sim.towers.is_empty() {
            return;
        }
        self.autosave_tick += dt;
        if self.autosave_tick < 1.5 {
            return;
        }
        self.autosave_tick = 0.0;
        let mut snapshot = sim.clone();
        snapshot.fx.clear();
        let saved = SavedGame {
            sim: snapshot,
            mode: self.mode,
        };
        let Ok(bytes) = serde_json::to_vec(&saved) else {
            return;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let partial = path.with_extension("json.part");
        if std::fs::write(&partial, bytes).is_ok() {
            let _ = std::fs::rename(&partial, &path);
        }
    }

    fn show(&mut self, fx: Fx, tr: Translate) {
        let rng = &mut self.rng;
        let o = ORIGIN;
        let at = |p: (f32, f32), z: f32| {
            (
                o.0 + p.0 * CELL,
                o.1 + p.1 * CELL * SQUASH - z * CELL * RISE,
            )
        };
        match fx {
            Fx::Fired(kind, pos, angle) => {
                let z = muzzle(kind, 2);
                let tip = at((pos.0 + angle.cos() * 0.45, pos.1 + angle.sin() * 0.45), z);
                if kind == TowerKind::Cannon {
                    self.sparks.burst(rng, Glow::Fire, tip, 5, 60.0, 16.0);
                    for _ in 0..4 {
                        self.sparks.add(Spark {
                            glow: Glow::Smoke,
                            at: tip,
                            speed: (angle.cos() * rng.range(10.0, 50.0), rng.range(-30.0, 0.0)),
                            fall: -20.0,
                            size: 9.0,
                            grow: 1.4,
                            life: rng.range(0.4, 0.8),
                            age: 0.0,
                        });
                    }
                }
            }
            Fx::Hit(pos) => self
                .sparks
                .burst(rng, Glow::Gold, at(pos, 0.4), 4, 70.0, 6.0),
            Fx::Blast(pos, radius) => {
                let big = radius > 1.5;
                let center = at(pos, 0.15);
                self.flashes.push((Flash::Scorch(pos, radius * 0.75), 0.0));
                self.flashes
                    .push((Flash::Ring(pos, radius, 0xFF_B0_50), 0.0));
                let n = if big { 34 } else { 9 };
                self.sparks.burst(
                    rng,
                    Glow::Fire,
                    center,
                    n,
                    if big { 260.0 } else { 120.0 },
                    if big { 26.0 } else { 15.0 },
                );
                self.sparks.burst(
                    rng,
                    Glow::Smoke,
                    center,
                    n / 2,
                    if big { 120.0 } else { 55.0 },
                    if big { 30.0 } else { 15.0 },
                );
                self.shake = self.shake.max(if big { 1.0 } else { 0.28 });
            }
            Fx::Bolt(points) => self.flashes.push((Flash::Bolt(points), 0.0)),
            Fx::Beam(a, b) => {
                self.sparks
                    .burst(rng, Glow::Arcane, at(b, 0.4), 9, 110.0, 11.0);
                self.flashes.push((Flash::Beam(a, b), 0.0));
            }
            Fx::Pulse(pos, range) => {
                self.flashes
                    .push((Flash::Ring(pos, range, 0x9C_E0_FF), 0.0));
                for _ in 0..7 {
                    let a = rng.range(0.0, TAU);
                    let r = range * rng.range(0.3, 0.95);
                    let spot = at((pos.0 + a.cos() * r, pos.1 + a.sin() * r), 0.1);
                    self.sparks.add(Spark {
                        glow: Glow::Ice,
                        at: spot,
                        speed: (0.0, -22.0),
                        fall: 0.0,
                        size: rng.range(4.0, 9.0),
                        grow: -0.5,
                        life: 0.6,
                        age: 0.0,
                    });
                }
            }
            Fx::Flame(pos, angle, range) => {
                let from = at((pos.0 + angle.cos() * 0.4, pos.1 + angle.sin() * 0.4), 1.1);
                for _ in 0..3 {
                    let a = angle + rng.range(-0.30, 0.30);
                    let far = range * rng.range(0.75, 1.05);
                    let to = at((pos.0 + a.cos() * far, pos.1 + a.sin() * far), 0.25);
                    let life = rng.range(0.28, 0.42);
                    self.sparks.add(Spark {
                        glow: if rng.unit() < 0.3 {
                            Glow::Gold
                        } else {
                            Glow::Fire
                        },
                        at: from,
                        speed: ((to.0 - from.0) / life, (to.1 - from.1) / life),
                        fall: 0.0,
                        size: 9.0,
                        grow: 1.9,
                        life,
                        age: 0.0,
                    });
                }
            }
            Fx::Died(kind, pos, bounty) => {
                let z = if kind.stats().flies { FLIGHT } else { 0.3 };
                let glow = match kind {
                    EnemyKind::Slime
                    | EnemyKind::Slimelet
                    | EnemyKind::Troll
                    | EnemyKind::Necromancer
                    | EnemyKind::Necrocolossus => Glow::Green,
                    EnemyKind::Wyrm
                    | EnemyKind::Dreadnought
                    | EnemyKind::Leviathan
                    | EnemyKind::Harpy => Glow::Fire,
                    EnemyKind::Shaman
                    | EnemyKind::Bat
                    | EnemyKind::Cluster
                    | EnemyKind::Shard
                    | EnemyKind::Wraith => Glow::Arcane,
                    EnemyKind::Guardian | EnemyKind::Herald => Glow::Bolt,
                    EnemyKind::Golem => Glow::Smoke,
                    _ => Glow::White,
                };
                let n = if kind.boss() { 40 } else { 8 };
                self.sparks.burst(
                    rng,
                    glow,
                    at(pos, z),
                    n,
                    if kind.boss() { 240.0 } else { 90.0 },
                    if kind.boss() { 20.0 } else { 10.0 },
                );
                self.sparks
                    .burst(rng, Glow::Smoke, at(pos, z * 0.6), 5, 40.0, 13.0);
                if kind.boss() {
                    self.shake = 1.0;
                }
                self.floaters.add(
                    at(pos, z + 0.7),
                    format!("+{bounty}"),
                    GOLD,
                    if kind.boss() { 30.0 } else { 15.0 },
                );
            }
            Fx::Leaked(pos, lives) => {
                self.floaters.add(
                    at((pos.0 - 0.6, pos.1), 1.4),
                    format!("−{lives}"),
                    RED,
                    26.0,
                );
                self.sparks
                    .burst(rng, Glow::Red, at(pos, 0.6), 14, 130.0, 14.0);
                self.shake = self.shake.max(0.7);
            }
            Fx::Healed(pos) => {
                self.flashes.push((Flash::Ring(pos, 1.5, 0x80_F0_80), 0.0));
                self.sparks
                    .burst(rng, Glow::Green, at(pos, 0.5), 7, 60.0, 8.0);
            }
            Fx::Built(pos) => {
                self.sparks
                    .burst(rng, Glow::Smoke, at(pos, 0.0), 9, 70.0, 16.0);
                self.sparks
                    .burst(rng, Glow::Gold, at(pos, 0.6), 10, 90.0, 8.0);
            }
            Fx::Sold(pos, gold) => {
                self.sparks
                    .burst(rng, Glow::Gold, at(pos, 0.4), 12, 90.0, 9.0);
                self.floaters
                    .add(at(pos, 0.9), format!("+{gold}"), GOLD, 20.0);
            }
            Fx::Meteor(pos) => self.flashes.push((Flash::Meteor(pos), 0.0)),
            Fx::Nova(pos, radius) => {
                self.flashes
                    .push((Flash::Ring(pos, radius, 0xC8_70_FF), 0.0));
                let center = at(pos, 0.3);
                self.sparks
                    .burst(rng, Glow::Arcane, center, 16, 170.0, 13.0);
                self.shake = self.shake.max(0.22);
            }
            Fx::BossPhase(kind, phase) => {
                let text = trf(tr, "{}: fase {}", &[&tr(kind.name()), &phase]);
                self.banner = Some((text, 0.0));
            }
            Fx::Sandstorm => {
                self.banner = Some((tr("Tempesta di sabbia: gittata ridotta!"), 0.0));
            }
            Fx::Blizzard => {
                self.banner = Some((tr("Tormenta: i nemici rallentano!"), 0.0));
            }
            Fx::Eruption(pos) => {
                self.flashes.push((Flash::Ring(pos, 1.6, 0xFF_80_30), 0.0));
                self.sparks
                    .burst(rng, Glow::Fire, at(pos, 0.2), 24, 180.0, 18.0);
                self.shake = self.shake.max(0.35);
            }
            Fx::Shock(pos, radius) => {
                self.flashes
                    .push((Flash::Ring(pos, radius, 0x90_D0_FF), 0.0));
                let center = at(pos, 0.4);
                self.sparks.burst(rng, Glow::Bolt, center, 8, 120.0, 10.0);
            }
            Fx::Poison(pos, radius) => {
                self.flashes
                    .push((Flash::Ring(pos, radius, 0x60_F0_70), 0.0));
                let center = at(pos, 0.3);
                self.sparks.burst(rng, Glow::Green, center, 8, 90.0, 10.0);
            }
            Fx::Frozen => {
                for _ in 0..60 {
                    let p = (rng.range(0.0, COLS as f32), rng.range(0.0, ROWS as f32));
                    self.sparks.add(Spark {
                        glow: Glow::Ice,
                        at: at(p, 0.6),
                        speed: (rng.range(-14.0, 14.0), 26.0),
                        fall: 0.0,
                        size: rng.range(5.0, 14.0),
                        grow: -0.3,
                        life: rng.range(0.6, 1.8),
                        age: 0.0,
                    });
                }
            }
            Fx::WaveStart(n) => {
                let boss = n % 10 == 0;
                let text = trf(
                    tr,
                    if boss {
                        "Ondata {}: arriva il capo!"
                    } else {
                        "Ondata {}"
                    },
                    &[&n],
                );
                self.banner = Some((text, 0.0));
            }
            Fx::WaveDone(bonus) => {
                self.banner = Some((trf(tr, "Ondata respinta! +{} oro", &[&bonus]), 0.0));
            }
        }
    }
}

fn card(i: usize) -> Rect {
    rect(155.0 + 330.0 * i as f32, 170.0, 310.0, 286.0)
}

fn custom_tower(kind: TowerKind) -> bool {
    matches!(kind, TowerKind::Support | TowerKind::Alchemist)
}

fn tower_card(i: usize) -> Rect {
    let (col, row) = ((i % 4) as f32, (i / 4) as f32);
    rect(222.0 + col * 196.0, 690.0 + row * 51.0, 188.0, 46.0)
}

/// Disegno procedurale delle torri senza sprite dedicati (stendardo e
/// alchimista), con lo stesso punto d'appoggio degli sprite.
#[allow(clippy::too_many_arguments)]
fn draw_custom_tower(
    p: &mut Painter,
    kind: TowerKind,
    level: u8,
    branch: u8,
    at: (f32, f32),
    unit: f32,
    clock: f32,
    opacity: f32,
) {
    let s = unit / 64.0;
    let a = opacity;
    match kind {
        TowerKind::Support => {
            let (accent, glow) = if branch == 1 && level >= 2 {
                (0x70_D0_FF, Glow::Bolt)
            } else {
                (0xFF_CE_58, Glow::Gold)
            };
            p.oval(at.0, at.1 + 4.0 * s, 21.0 * s, 9.0 * s, hexa(0, 0.35 * a));
            p.round(
                rect(at.0 - 18.0 * s, at.1 - 5.0 * s, 36.0 * s, 12.0 * s),
                4.0 * s,
                hexa(0x4C_3A_28, a),
            );
            p.outline(
                rect(at.0 - 18.0 * s, at.1 - 5.0 * s, 36.0 * s, 12.0 * s),
                4.0 * s,
                1.5 * s,
                hexa(accent, 0.55 * a),
            );
            let top = at.1 - (40.0 + 5.0 * f32::from(level)) * s;
            p.polyline(&[(at.0, at.1), (at.0, top)], 5.0 * s, hexa(0x8A_5C_30, a));
            let flag = rect(at.0 + 2.0 * s, top + 4.0 * s, 25.0 * s, 16.0 * s);
            p.round_gradient(flag, 3.0 * s, hexa(accent, a), hexa(0x8A_5C_20, a));
            p.outline(flag, 3.0 * s, 1.4 * s, hexa(0xFF_FF_FF, 0.35 * a));
            p.glow(glow, (at.0, top + 10.0 * s), 30.0 * s, 30.0 * s, 0.35 * a);
            for i in 0..level {
                let x = at.0 + (f32::from(i) - f32::from(level - 1) / 2.0) * 9.0 * s;
                p.disc(x, at.1 + 2.0 * s, 2.4 * s, hexa(accent, a));
            }
        }
        TowerKind::Alchemist => {
            let (accent, glow) = if branch == 1 && level >= 2 {
                (0xC8_F0_50, Glow::Amber)
            } else {
                (0x50_F0_70, Glow::Green)
            };
            let r = (16.0 + 2.0 * f32::from(level)) * s;
            p.oval(at.0, at.1 + 4.0 * s, r * 1.1, 8.0 * s, hexa(0, 0.35 * a));
            p.round(
                rect(at.0 - r, at.1 - 9.0 * s, 2.0 * r, 16.0 * s),
                6.0 * s,
                hexa(0x2A_32_30, a),
            );
            p.oval(at.0, at.1 - 10.0 * s, r, 9.0 * s, hexa(0x1A_24_22, a));
            p.oval(
                at.0,
                at.1 - 12.0 * s,
                r * 0.78,
                5.5 * s,
                hexa(accent, 0.85 * a),
            );
            p.glow(glow, (at.0, at.1 - 18.0 * s), 30.0 * s, 30.0 * s, 0.45 * a);
            for i in 0..3 {
                let phase = (clock * (1.4 + i as f32 * 0.4) + i as f32 * 2.1).sin();
                let bx = at.0 + (i as f32 - 1.0) * 7.0 * s;
                let by = at.1 - (20.0 + 8.0 * (phase * 0.5 + 0.5)) * s;
                p.disc(bx, by, (2.0 + i as f32 * 0.4) * s, hexa(accent, 0.7 * a));
            }
            for i in 0..level {
                let x = at.0 + (f32::from(i) - f32::from(level - 1) / 2.0) * 9.0 * s;
                p.disc(x, at.1 + 2.0 * s, 2.3 * s, hexa(accent, a));
            }
        }
        _ => {}
    }
}

fn frame_of(enemy: &Enemy) -> usize {
    let dir = (enemy.dir / TAU * 8.0).round().rem_euclid(8.0) as usize % 8;
    dir * 8 + (enemy.walk.fract() * 8.0) as usize % 8
}

impl Game for Tower {
    fn tick(&mut self, dt: f32, ctx: &mut Ctx) {
        self.clock += dt;
        if self.paused {
            return;
        }
        self.sparks.tick(dt);
        self.floaters.tick(dt);
        self.shake = (self.shake - dt * 2.6).max(0.0);
        for (flash, age) in &mut self.flashes {
            // La meteora cade col tempo della partita, non dell'orologio.
            let falling = matches!(flash, Flash::Meteor(_));
            *age += dt * if falling { self.speed } else { 1.0 };
        }
        self.flashes.retain(|(flash, age)| {
            *age < match flash {
                Flash::Bolt(_) => 0.20,
                Flash::Beam(..) => 0.32,
                Flash::Ring(..) => 0.45,
                Flash::Scorch(..) => 2.5,
                Flash::Meteor(_) => 0.7,
            }
        });
        for corpse in &mut self.corpses {
            corpse.age += dt * 3.2;
        }
        self.corpses.retain(|c| c.age < 1.0);
        if let Some((_, age)) = &mut self.banner {
            *age += dt;
            if *age > 2.6 {
                self.banner = None;
            }
        }
        if self.preview_open {
            return;
        }
        let Some(sim) = &mut self.sim else { return };
        self.spare += dt * self.speed;
        // Se il disegno resta indietro si rallenta, non si recupera.
        let mut steps = 0;
        let mut fx = Vec::new();
        while self.spare >= STEP && steps < 20 {
            self.spare -= STEP;
            steps += 1;
            let before: Vec<(EnemyKind, (f32, f32), usize)> =
                if sim.enemies.iter().any(|e| e.hp < e.max_hp) {
                    sim.enemies
                        .iter()
                        .map(|e| (e.kind, e.pos, frame_of(e)))
                        .collect()
                } else {
                    Vec::new()
                };
            sim.step();
            for event in sim.fx.drain(..) {
                if let Fx::Died(kind, pos, _) = &event {
                    let near = before.iter().filter(|(k, _, _)| k == kind).min_by(|a, b| {
                        let d = |p: (f32, f32)| (p.0 - pos.0).abs() + (p.1 - pos.1).abs();
                        d(a.1).total_cmp(&d(b.1))
                    });
                    if let Some((_, _, frame)) = near {
                        self.corpses.push(Corpse {
                            kind: *kind,
                            pos: *pos,
                            frame: *frame,
                            age: 0.0,
                        });
                    }
                }
                fx.push(event);
            }
        }
        if steps == 20 {
            self.spare = 0.0;
        }
        if self
            .selected
            .is_some_and(|cell| sim.tower_at(cell).is_none())
        {
            self.selected = None;
        }
        // Braci, veleno e brina sui nemici colpiti.
        struct Burning {
            pos: (f32, f32),
            burn: bool,
            poison: bool,
            slow: bool,
            flies: bool,
        }
        let burning: Vec<Burning> = sim
            .enemies
            .iter()
            .filter(|e| e.burn_time > 0.0 || e.poison_time > 0.0 || e.slow_time > 0.0)
            .map(|e| Burning {
                pos: e.pos,
                burn: e.burn_time > 0.0,
                poison: e.poison_time > 0.0,
                slow: e.slow_time > 0.0,
                flies: e.kind.stats().flies,
            })
            .collect();
        let over = sim.outcome != Outcome::Playing;
        let done = fx.iter().any(|f| matches!(f, Fx::WaveDone(_)));
        for e in burning {
            if self.rng.unit() < dt * 9.0 {
                let z = if e.flies { FLIGHT } else { 0.0 } + self.rng.range(0.1, 0.7);
                let x = e.pos.0 + self.rng.range(-0.2, 0.2);
                let spot = self.at(x, e.pos.1, z);
                let (glow, rise, size) = if e.burn {
                    (Glow::Fire, -38.0, 8.0)
                } else if e.poison {
                    (Glow::Green, -22.0, 7.0)
                } else if e.slow {
                    (Glow::Ice, 14.0, 5.0)
                } else {
                    continue;
                };
                self.sparks.add(Spark {
                    glow,
                    at: spot,
                    speed: (0.0, rise),
                    fall: 0.0,
                    size,
                    grow: -0.5,
                    life: 0.5,
                    age: 0.0,
                });
            }
        }
        for event in fx {
            self.show(event, ctx.tr);
        }
        if done || (over && !self.recorded) {
            self.record(ctx.records);
        }
        if over && !self.recorded {
            self.recorded = true;
            self.placing = None;
            self.selected = None;
            self.aiming_meteor = false;
            if !self.config.sandbox()
                && self.mode == Mode::Arcade
                && self
                    .sim
                    .as_ref()
                    .is_some_and(|sim| sim.outcome == Outcome::Won)
            {
                ctx.records.win(self.difficulty as usize);
            }
            ctx.records.save();
        }
        self.autosave(dt);
    }

    fn input(&mut self, input: &Input, ctx: &mut Ctx) {
        match input {
            Input::Move | Input::Release | Input::KeyUp(_) => {}
            Input::Blur => {
                if self.playing() {
                    self.paused = true;
                }
            }
            Input::RightClick => {
                self.placing = None;
                self.aiming_meteor = false;
                self.selected = None;
            }
            Input::Click => {
                let mouse = ctx.mouse;
                let hit = self.buttons(ctx.tr).into_iter().find(|b| b.r.has(mouse));
                if let Some(button) = hit {
                    if button.enabled {
                        self.act(button.id, ctx);
                    }
                    return;
                }
                if !self.playing()
                    || Self::over_ui(mouse)
                    || self.preview_open
                    || self
                        .sim
                        .as_ref()
                        .is_some_and(|sim| sim.relic_offer.is_some())
                    || self.popup().is_some_and(|r| r.has(mouse))
                {
                    return;
                }
                let cell = Self::cell_under(mouse);
                let tower = self.tower_under(mouse);
                let Some(sim) = &mut self.sim else { return };
                if self.aiming_meteor {
                    if sim.cast_meteor(Self::world(mouse)) {
                        self.aiming_meteor = false;
                    }
                } else if let Some(kind) = self.placing {
                    // Resta in mano finché c'è oro: si costruisce in serie.
                    let cost = sim.build_cost(kind);
                    if sim.build(kind, cell) && sim.gold < cost {
                        self.placing = None;
                    } else if tower.is_some() {
                        self.placing = None;
                        self.selected = tower;
                    }
                } else {
                    self.selected = tower;
                }
            }
            Input::Key(key) => {
                let relic = self
                    .sim
                    .as_ref()
                    .is_some_and(|sim| sim.relic_offer.is_some());
                let act = if relic {
                    match key {
                        Key::Char(c @ '1'..='3') => Some(Act::Relic(*c as usize - '1' as usize)),
                        _ => None,
                    }
                } else if self.preview_open {
                    match key {
                        Key::Char('b') | Key::Char('p') | Key::Space | Key::Enter => {
                            Some(Act::ClosePreview)
                        }
                        _ => None,
                    }
                } else {
                    match key {
                        Key::Char(c @ '1'..='8') if self.playing() => TowerKind::ALL
                            .get(*c as usize - '1' as usize)
                            .copied()
                            .map(Act::Kind),
                        Key::Char('m') if self.playing() => Some(Act::Meteor),
                        Key::Char('g') if self.playing() => Some(Act::Freeze),
                        Key::Char('f') if self.playing() => Some(Act::Speed),
                        Key::Char('u') if self.playing() => Some(Act::Upgrade(0)),
                        Key::Char('t') if self.playing() => Some(Act::Aim),
                        Key::Char('v') if self.playing() => Some(Act::Sell),
                        Key::Char('q') if self.playing() => Some(Act::Ability),
                        Key::Char('b') if self.playing() => Some(Act::Preview),
                        Key::Char('a') if self.playing() => Some(Act::AutoStart),
                        Key::Char('p') if self.paused => Some(Act::Resume),
                        Key::Char('p') if self.playing() => Some(Act::Pause),
                        Key::Space | Key::Enter if self.playing() => Some(Act::Wave),
                        Key::Space | Key::Enter if self.paused => Some(Act::Resume),
                        Key::Space | Key::Enter
                            if self.sim.is_none()
                                && !self.options_open
                                && !self.bestiary_open
                                && !self.campaign_open =>
                        {
                            Some(Act::Start)
                        }
                        _ => None,
                    }
                };
                let ready = act.is_some_and(|act| {
                    matches!(act, Act::Upgrade(_) | Act::Sell | Act::Ability | Act::Aim)
                        || self
                            .buttons(ctx.tr)
                            .iter()
                            .any(|b| b.id == act && b.enabled)
                });
                if let Some(act) = act.filter(|_| ready) {
                    self.act(act, ctx);
                }
            }
        }
    }

    fn escape(&mut self) -> bool {
        if self.preview_open {
            self.preview_open = false;
            return true;
        }
        if self.campaign_open {
            self.campaign_open = false;
            return true;
        }
        if self.options_open {
            self.options_open = false;
            return true;
        }
        if self.bestiary_open {
            self.bestiary_open = false;
            return true;
        }
        if self.placing.is_some() || self.aiming_meteor || self.selected.is_some() {
            self.placing = None;
            self.aiming_meteor = false;
            self.selected = None;
            return true;
        }
        if self.playing() {
            self.paused = true;
            return true;
        }
        false
    }

    fn moving(&self) -> bool {
        self.waiting || self.playing()
    }

    fn pointing(&self, mouse: (f32, f32), tr: Translate) -> bool {
        self.buttons(tr).iter().any(|b| b.enabled && b.r.has(mouse))
            || (self.playing() && !Self::over_ui(mouse) && self.tower_under(mouse).is_some())
    }

    fn over(&self) -> bool {
        self.sim
            .as_ref()
            .is_none_or(|sim| sim.outcome != Outcome::Playing)
    }

    fn want(&mut self, assets: &mut Assets) {
        let key = terrain::battle_key(self.map());
        self.waiting = assets.ground(key).is_none();
        if self.waiting {
            // Il terreno vecchio resta finché il nuovo non è pronto.
            assets.ask_ground(Ground::Battle(Box::new(self.map().clone())));
        } else {
            let keep: Vec<u64> = if self.sim.is_some() {
                vec![key]
            } else {
                self.choices.iter().map(terrain::battle_key).collect()
            };
            assets.keep_grounds(&keep);
        }
    }

    fn draw(
        &self,
        layer: Layer,
        p: &mut Painter,
        tr: Translate,
        mouse: (f32, f32),
        records: &Records,
    ) {
        match layer {
            Layer::Ground => {
                p.flood(hex(0x1A_1C_24));
                p.ground(terrain::battle_key(self.map()), self.origin(), CELL);
            }
            Layer::Marks => self.draw_marks(p, mouse),
            Layer::Sprites => self.draw_sprites(p, mouse),
            Layer::Effects => self.draw_effects(p),
            Layer::Panels => match &self.sim {
                Some(sim) => self.draw_hud(p, tr, mouse, sim),
                None => self.draw_setup(p, tr, mouse, records),
            },
            Layer::Dialog => {
                if self.sim.is_none()
                    && !self.options_open
                    && !self.bestiary_open
                    && !self.campaign_open
                {
                    // Miniature dei temi, sopra i pannelli della scelta.
                    for (i, map) in self.choices.iter().enumerate() {
                        let r = card(i);
                        let first = map.theme as usize * 6;
                        for (k, x) in [(0, 32.0), (4, 60.0), (1, r.w - 32.0)] {
                            p.sprite("props", first + k, (r.x + x, r.y + 258.0), 26.0, 1.0);
                        }
                    }
                }
                self.draw_dialog(p, tr, mouse, records);
            }
        }
    }
}

// ── Disegno ─────────────────────────────────────────────────────────

impl Tower {
    fn draw_range(&self, p: &mut Painter, cell: Cell, range: f32, good: bool) {
        let c = self.at(cell.0 as f32 + 0.5, cell.1 as f32 + 0.5, 0.0);
        let color = if good { 0xBF_E8_FF } else { 0xFF_70_60 };
        let (rx, ry) = (range * CELL, range * CELL * SQUASH);
        p.oval(c.0, c.1, rx, ry, hexa(color, 0.13));
        p.oval_line(c.0, c.1, rx, ry, 2.0, hexa(color, 0.7));
    }

    fn draw_marks(&self, p: &mut Painter, mouse: (f32, f32)) {
        let Some(sim) = &self.sim else { return };
        for (flash, age) in &self.flashes {
            match flash {
                Flash::Scorch(at, r) => {
                    let c = self.at(at.0, at.1, 0.0);
                    p.glow(
                        Glow::Shadow,
                        c,
                        r * CELL,
                        r * CELL * SQUASH,
                        0.65 * (1.0 - age / 2.5),
                    );
                }
                Flash::Ring(at, r, color) => {
                    let t = age / 0.45;
                    let grow = r * CELL * (1.0 - (1.0 - t).powi(3));
                    let c = self.at(at.0, at.1, 0.0);
                    p.oval(
                        c.0,
                        c.1,
                        grow,
                        grow * SQUASH,
                        hexa(*color, 0.20 * (1.0 - t)),
                    );
                    p.oval_line(
                        c.0,
                        c.1,
                        grow,
                        grow * SQUASH,
                        4.0 * (1.0 - t) + 0.5,
                        hexa(*color, 0.9 * (1.0 - t)),
                    );
                }
                Flash::Meteor(at) => {
                    let c = self.at(at.0, at.1, 0.0);
                    let t = age / 0.7;
                    p.oval(
                        c.0,
                        c.1,
                        METEOR_RADIUS * CELL * t,
                        METEOR_RADIUS * CELL * SQUASH * t,
                        hexa(0xFF_50_10, 0.35),
                    );
                }
                _ => {}
            }
        }
        let cell = Self::cell_under(mouse);
        let on_field = !Self::over_ui(mouse);
        if let Some(kind) = self.placing {
            // Dove si può costruire, in chiaro.
            for r in 0..ROWS {
                for c in 0..COLS {
                    if sim.can_build((c, r)) {
                        let a = self.at(c as f32, r as f32, 0.0);
                        let tile = rect(a.0 + 3.0, a.1 + 3.0, CELL - 6.0, CELL * SQUASH - 6.0);
                        p.round(tile, 6.0, hexa(0xFF_FF_FF, 0.12));
                        p.outline(tile, 6.0, 1.2, hexa(0x20_18_10, 0.30));
                    }
                }
            }
            if on_field && sim.map.tile(cell).is_some() {
                let good = sim.can_build(cell);
                self.draw_range(p, cell, kind.base_stats().range, good);
                let a = self.at(cell.0 as f32, cell.1 as f32, 0.0);
                let tile = rect(a.0 + 2.0, a.1 + 2.0, CELL - 4.0, CELL * SQUASH - 4.0);
                p.round(
                    tile,
                    6.0,
                    hexa(if good { 0x70_F0_80 } else { 0xF0_40_30 }, 0.4),
                );
            }
        } else if let Some(i) = self.selected.and_then(|cell| sim.tower_at(cell)) {
            let tower = &sim.towers[i];
            self.draw_range(p, tower.cell, sim.effective_stats(i).range, true);
        } else if on_field
            && let Some(cell) = self.tower_under(mouse)
            && let Some(i) = sim.tower_at(cell)
        {
            let tower = &sim.towers[i];
            self.draw_range(p, tower.cell, sim.effective_stats(i).range, true);
        }
        if self.aiming_meteor && on_field {
            let (x, y) = Self::world(mouse);
            let c = self.at(x, y, 0.0);
            p.oval(
                c.0,
                c.1,
                METEOR_RADIUS * CELL,
                METEOR_RADIUS * CELL * SQUASH,
                hexa(0xFF_60_20, 0.28),
            );
            p.oval_line(
                c.0,
                c.1,
                METEOR_RADIUS * CELL,
                METEOR_RADIUS * CELL * SQUASH,
                3.0,
                hexa(0xFF_C0_60, 0.9),
            );
        }
        for e in sim.enemies.iter().filter(|e| e.kind.stats().flies) {
            let c = self.at(e.pos.0 + 0.45, e.pos.1 - 0.15, 0.0);
            let r = e.kind.stats().size * 1.25;
            p.glow(Glow::Shadow, c, r * CELL, r * CELL * SQUASH * 0.7, 0.55);
        }
    }

    fn draw_enemy(
        &self,
        p: &mut Painter,
        kind: EnemyKind,
        pos: (f32, f32),
        frame: usize,
        fade: f32,
        alpha: f32,
    ) {
        let (sheet, scale) = enemy_sheet(kind);
        let bob = 0.05 * (self.clock * 5.0 + pos.0).sin();
        let z = if kind.stats().flies {
            FLIGHT + bob
        } else {
            0.0
        };
        let c = self.at(pos.0, pos.1, z);
        let unit = CELL * scale * (1.0 - 0.35 * fade);
        let opacity = (1.0 - fade) * alpha;
        // Chi muore si schiaccia e svanisce; i tipi che riusano uno
        // sprite ricevono una tinta diversa.
        match enemy_tint(kind) {
            Some(tint) => p.sprite_tinted(sheet, frame, c, unit, opacity, tint),
            None => p.sprite(sheet, frame, c, unit, opacity),
        }
    }

    fn draw_sprites(&self, p: &mut Painter, mouse: (f32, f32)) {
        enum Item<'a> {
            Prop(usize, f32),
            Castle,
            Portal,
            Tower(&'a super::sim::Tower),
            Enemy(&'a Enemy),
            Corpse(&'a Corpse),
        }
        let map = self.map();
        let mut items: Vec<(f32, (f32, f32), Item)> = Vec::with_capacity(256);
        for (x, y, frame, scale) in &self.woods {
            items.push((*y, (*x, *y), Item::Prop(*frame, *scale)));
        }
        for r in 0..ROWS {
            for c in 0..COLS {
                if let Some(Tile::Prop(variant)) = map.tile((c, r)) {
                    let at = (c as f32 + 0.5, r as f32 + 0.62);
                    let frame = map.theme as usize * 6 + variant as usize;
                    items.push((at.1, at, Item::Prop(frame, 0.95)));
                }
            }
        }
        let entry = (-0.35, map.line[0].1);
        items.push((entry.1 + 0.15, entry, Item::Portal));
        if let Some(route) = &map.branch
            && let Some(first) = route.first()
        {
            let entry = (-0.35, first.1 as f32 + 0.5);
            items.push((entry.1 + 0.15, entry, Item::Portal));
        }
        let gate = (COLS as f32 + 0.42, map.line[map.line.len() - 1].1);
        items.push((gate.1 + 0.4, gate, Item::Castle));
        if let Some(sim) = &self.sim {
            for tower in &sim.towers {
                items.push((tower.pos().1 + 0.2, tower.pos(), Item::Tower(tower)));
            }
            for e in &sim.enemies {
                let over = if e.kind.stats().flies { 1.4 } else { 0.0 };
                items.push((e.pos.1 + over, e.pos, Item::Enemy(e)));
            }
        }
        for corpse in &self.corpses {
            items.push((corpse.pos.1, corpse.pos, Item::Corpse(corpse)));
        }
        items.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, pos, item) in items {
            let c = self.at(pos.0, pos.1, 0.0);
            match item {
                Item::Prop(frame, scale) => p.sprite("props", frame, c, CELL * scale, 1.0),
                Item::Castle => p.sprite("castle", 0, c, CELL, 1.0),
                Item::Portal => {
                    let frame = (self.clock * 11.0) as usize % 12;
                    p.sprite("portal", frame, c, CELL, 1.0);
                    let glow = 0.35 + 0.12 * (self.clock * 3.0).sin();
                    p.glow(Glow::Arcane, (c.0, c.1 - 24.0), 62.0, 62.0, glow);
                }
                Item::Tower(t) => {
                    let frame = if turret(t.kind) {
                        (t.angle / TAU * 16.0).round().rem_euclid(16.0) as usize % 16
                    } else {
                        (self.clock * 9.0 + t.cell.0 as f32) as usize % 8
                    };
                    // Appena costruita rimbalza.
                    let pop = 1.0 - 0.45 * (1.0 - t.age * 5.0).max(0.0).powi(2);
                    let mastered = (0..3)
                        .find(|path| t.paths[*path] >= 2)
                        .map_or(0, |path| path as u8);
                    if custom_tower(t.kind) {
                        draw_custom_tower(
                            p,
                            t.kind,
                            t.display_level(),
                            mastered,
                            c,
                            CELL * pop,
                            self.clock,
                            1.0,
                        );
                    } else {
                        p.sprite(
                            sheet_of(t.kind, t.display_level()),
                            frame,
                            c,
                            CELL * pop,
                            1.0,
                        );
                    }
                    // I cristalli si accendono quando scaricano.
                    let light = match t.kind {
                        TowerKind::Frost => Some(Glow::Ice),
                        TowerKind::Storm => Some(Glow::Bolt),
                        TowerKind::Arcane => Some(Glow::Arcane),
                        _ => None,
                    };
                    if let Some(light) = light {
                        let top = self.at(pos.0, pos.1, muzzle(t.kind, t.display_level()));
                        let r = 20.0 + 18.0 * t.kick;
                        p.glow(light, top, r, r, 0.25 + 0.6 * t.kick);
                    }
                    // Badge dell'abilità attiva: cerchio d'attesa o pronto.
                    let selected = self.selected == Some(t.cell);
                    if selected || t.ability_wait > 0.0 {
                        let (bx, by) = (c.0 + 22.0, c.1 - 34.0);
                        p.disc(bx, by + 2.0, 10.0, hexa(0, 0.45));
                        p.disc(bx, by, 9.0, hex(0x24_20_33));
                        if t.ability_wait > 0.0 {
                            let part = t.ability_wait / ABILITY_COOLDOWN;
                            p.pie(bx, by, 9.0, part, hexa(0x90_90_B0, 0.55));
                        } else {
                            p.disc(bx, by, 6.0, hex(GOLD));
                            p.glow(Glow::Gold, (bx, by), 16.0, 16.0, 0.55);
                        }
                    }
                }
                Item::Enemy(e) => {
                    let camo_alpha = if e.traits.camo {
                        0.52 + 0.12 * (self.clock * 7.0 + e.pos.0).sin().abs()
                    } else {
                        1.0
                    };
                    self.draw_enemy(p, e.kind, e.pos, frame_of(e), 0.0, camo_alpha);
                    let z = if e.kind.stats().flies { FLIGHT } else { 0.35 };
                    let r = e.kind.stats().size * CELL * 1.3;
                    if e.traits.camo {
                        p.glow(
                            Glow::Violet,
                            self.at(e.pos.0, e.pos.1, z),
                            r * 0.9,
                            r * 0.9,
                            0.20,
                        );
                    }
                    if e.hurt > 0.3 {
                        let glow = if e.shield > 0.0 {
                            Glow::Bolt
                        } else {
                            Glow::White
                        };
                        p.glow(glow, self.at(e.pos.0, e.pos.1, z), r, r, e.hurt * 0.45);
                    }
                    if e.traits.regrow && e.hp < e.max_hp && e.hp > 0.0 {
                        let c = self.at(e.pos.0, e.pos.1, 0.25);
                        p.glow(Glow::Green, c, 24.0, 24.0, 0.35);
                    }
                    if e.traits.enraged && e.hp / e.max_hp.max(0.01) < 0.35 {
                        let c = self.at(e.pos.0, e.pos.1, 0.25);
                        p.glow(Glow::Red, c, 26.0, 26.0, 0.40);
                    }
                    if e.kind == EnemyKind::Herald {
                        let c = self.at(e.pos.0, e.pos.1, 0.15);
                        p.glow(Glow::Amber, c, 30.0, 30.0, 0.25);
                    }
                }
                Item::Corpse(b) => self.draw_enemy(p, b.kind, b.pos, b.frame, b.age, 1.0),
            }
        }
        // Anteprima della torre in mano.
        if let (Some(kind), Some(sim)) = (self.placing, &self.sim)
            && !Self::over_ui(mouse)
        {
            let cell = Self::cell_under(mouse);
            if sim.can_build(cell) {
                let c = self.at(cell.0 as f32 + 0.5, cell.1 as f32 + 0.5, 0.0);
                if custom_tower(kind) {
                    draw_custom_tower(p, kind, 1, 0, c, CELL, self.clock, 0.7);
                } else {
                    let frame = if turret(kind) { 4 } else { 0 };
                    p.sprite(sheet_of(kind, 1), frame, c, CELL, 0.7);
                }
            }
        }
    }

    fn draw_effects(&self, p: &mut Painter) {
        let Some(sim) = &self.sim else { return };
        for shot in &sim.shots {
            let from = muzzle(shot.kind, shot.level);
            let flying = sim
                .enemies
                .iter()
                .any(|e| e.id == shot.target && e.kind.stats().flies);
            let to = if flying { FLIGHT } else { 0.35 };
            if shot.kind == TowerKind::Cannon {
                let z = from + (to - from) * shot.t + 1.5 * shot.t * (1.0 - shot.t);
                let c = self.at(shot.pos.0, shot.pos.1, z);
                p.sprite("ball", 0, c, 15.0 + 2.0 * f32::from(shot.level), 1.0);
                p.glow(Glow::Fire, c, 13.0, 13.0, 0.35);
            } else if shot.kind == TowerKind::Alchemist {
                let z = from + (to - from) * shot.t;
                let c = self.at(shot.pos.0, shot.pos.1, z);
                let r = 7.0 + 1.5 * f32::from(shot.level);
                p.disc(c.0, c.1, r, hex(0x50_F0_70));
                p.glow(Glow::Green, c, r * 2.4, r * 2.4, 0.55);
            } else {
                let z = from + (to - from) * shot.t;
                let c = self.at(shot.pos.0, shot.pos.1, z);
                let end = self.at(shot.aim_at.0, shot.aim_at.1, to);
                let (dx, dy) = (end.0 - c.0, end.1 - c.1);
                let l = (dx * dx + dy * dy).sqrt().max(1.0);
                let (ux, uy) = (dx / l, dy / l);
                let tail = (c.0 - ux * 24.0, c.1 - uy * 24.0);
                let haze = (c.0 - ux * 46.0, c.1 - uy * 46.0);
                p.polyline(&[haze, c], 2.0, hexa(0xFF_F0_C0, 0.25));
                p.polyline(&[tail, c], 3.4, hex(0x6A_42_20));
                p.polyline(
                    &[
                        (c.0 - ux * 8.0, c.1 - uy * 8.0),
                        (c.0 + ux * 3.0, c.1 + uy * 3.0),
                    ],
                    4.4,
                    hex(0xE4_E8_F0),
                );
                p.glow(Glow::Gold, c, 9.0, 9.0, 0.4);
            }
        }
        for (flash, age) in &self.flashes {
            match flash {
                Flash::Bolt(points) => {
                    let t = 1.0 - age / 0.20;
                    let mut rng = Rng::new((age * 60.0) as u64 + points.len() as u64 * 97);
                    for (i, w) in points.windows(2).enumerate() {
                        let a = self.at(w[0].0, w[0].1, if i == 0 { 1.45 } else { 0.4 });
                        let b = self.at(w[1].0, w[1].1, 0.4);
                        let mut line = vec![a];
                        for k in 1..7 {
                            let s = k as f32 / 7.0;
                            line.push((
                                a.0 + (b.0 - a.0) * s + rng.range(-9.0, 9.0),
                                a.1 + (b.1 - a.1) * s + rng.range(-9.0, 9.0),
                            ));
                        }
                        line.push(b);
                        p.polyline(&line, 10.0, hexa(0x50_90_FF, 0.22 * t));
                        p.polyline(&line, 4.5, hexa(0x90_D0_FF, 0.6 * t));
                        p.polyline(&line, 1.8, hexa(0xFF_FF_FF, t));
                        p.glow(Glow::Bolt, b, 26.0, 26.0, 0.8 * t);
                        if i == 0 {
                            p.glow(Glow::Bolt, a, 24.0, 24.0, 0.7 * t);
                        }
                    }
                }
                Flash::Beam(a, b) => {
                    let t = 1.0 - age / 0.32;
                    let (a, b) = (self.at(a.0, a.1, 1.2), self.at(b.0, b.1, 0.4));
                    p.polyline(&[a, b], 15.0 * t, hexa(0x90_30_FF, 0.25));
                    p.polyline(&[a, b], 7.0 * t, hexa(0xC8_70_FF, 0.7));
                    p.polyline(&[a, b], 2.6 * t, hexa(0xFF_F0_FF, 1.0));
                    p.glow(Glow::Arcane, a, 34.0 * t, 34.0 * t, 0.9);
                    p.glow(Glow::Arcane, b, 42.0 * t, 42.0 * t, 0.9);
                }
                Flash::Meteor(at) => {
                    let t = age / 0.7;
                    let c = self.at(at.0 + 2.4 * (1.0 - t), at.1, 11.0 * (1.0 - t));
                    for i in 0..7 {
                        let s = i as f32 * 0.035;
                        let q = self.at(at.0 + 2.4 * (1.0 - t + s), at.1, 11.0 * (1.0 - t + s));
                        let r = 44.0 - i as f32 * 4.5;
                        p.glow(Glow::Fire, q, r, r, 0.8 - i as f32 * 0.09);
                    }
                    p.sprite("ball", 0, c, 58.0, 1.0);
                    p.glow(Glow::Gold, c, 30.0, 30.0, 0.7);
                }
                _ => {}
            }
        }
        for e in &sim.enemies {
            let boss = e.kind.boss();
            let w = if boss { 74.0 } else { 34.0 };
            let h = if boss { 7.0 } else { 4.5 };
            if e.hp < e.max_hp || e.shield > 0.0 {
                let c = self.at(e.pos.0, e.pos.1, bar_height(e.kind));
                let part = e.hp / e.max_hp;
                let color = if part > 0.6 {
                    0x6C_DC_50
                } else if part > 0.3 {
                    0xF4_C0_38
                } else {
                    0xF0_50_40
                };
                p.bar(rect(c.0 - w / 2.0, c.1 - 12.0, w, h), part, hex(color));
            }
            if e.shield_max > 0.0 && e.shield > 0.0 {
                let c = self.at(e.pos.0, e.pos.1, bar_height(e.kind) + 0.26);
                let part = e.shield / e.shield_max;
                p.bar(
                    rect(c.0 - w / 2.0, c.1 - 12.0, w, h * 0.8),
                    part,
                    hex(0x4A_F0_FF),
                );
            }
            if e.traits.any() {
                let c = self.at(e.pos.0, e.pos.1, bar_height(e.kind) + 0.55);
                draw_trait_pips(p, c.0, c.1 - 12.0, e.traits);
            }
            if e.poison_time > 0.0 {
                let c = self.at(e.pos.0, e.pos.1, 0.3);
                p.glow(Glow::Green, c, 24.0, 24.0, 0.45);
            }
            if e.stun > 0.0 {
                let c = self.at(e.pos.0, e.pos.1, 0.5);
                p.glow(Glow::Ice, c, 22.0, 22.0, 0.5);
            }
        }
        self.sparks.draw(p);
        self.floaters.draw(p);
        if sim.freeze_time > 0.0 {
            p.flood(hexa(0x90_D0_FF, 0.10 * (sim.freeze_time / 0.6).min(1.0)));
        }
        if sim.sandstorm > 0.0 {
            p.flood(hexa(0xD8_98_48, 0.10));
            for i in 0..18 {
                let y = (self.clock * 90.0 + i as f32 * 47.0) % 800.0;
                let x = (i as f32 * 137.0 + self.clock * 60.0).rem_euclid(1280.0);
                p.polyline(&[(x, y), (x + 46.0, y + 16.0)], 2.0, hexa(0xFF_E0_B0, 0.22));
            }
        }
        if sim.blizzard > 0.0 {
            p.flood(hexa(0xB8_E0_FF, 0.11));
            for i in 0..26 {
                let y = (self.clock * 70.0 + i as f32 * 53.0) % 800.0;
                let x = (i as f32 * 101.0 - self.clock * 40.0).rem_euclid(1280.0);
                p.disc(x, y, 2.2, hexa(0xFF_FF_FF, 0.45));
            }
        }
    }

    fn draw_hud(&self, p: &mut Painter, tr: Translate, mouse: (f32, f32), sim: &Sim) {
        p.panel(rect(16.0, 12.0, 640.0, 46.0), 14.0);
        let waves_to_win = sim.config.waves_to_win;
        let shown = trf(
            tr,
            "Ondata {}",
            &[&if sim.wave > waves_to_win || sim.endless {
                sim.wave.to_string()
            } else {
                format!("{}/{}", sim.wave, waves_to_win)
            }],
        );
        let slots = [
            (
                "heart",
                sim.lives.to_string(),
                if sim.lives > 7 { INK } else { RED },
            ),
            ("coin", grouped(sim.gold), GOLD),
            ("skull", shown, INK),
            ("star", grouped(sim.score), INK),
        ];
        for (i, ((icon, text, color), x)) in slots
            .into_iter()
            .zip([42.0, 150.0, 285.0, 500.0])
            .enumerate()
        {
            let beat = if i == 0 && sim.lives <= 5 {
                1.0 + 0.12 * (self.clock * 7.0).sin()
            } else {
                1.0
            };
            p.sprite(icon, 0, (x, 35.0), 34.0 * beat, 1.0);
            p.text((x + 24.0, 35.0), 20.0, hex(color), Align::Left, true, text);
        }
        // Modalità e regola del tema, con il clima attivo.
        let mut theme_line = format!("{} · {}", tr(self.mode.name()), tr(sim.map.theme.rule()));
        if sim.sandstorm > 0.0 {
            theme_line.push_str(" · ");
            theme_line.push_str(&tr("Tempesta di sabbia"));
        }
        if sim.blizzard > 0.0 {
            theme_line.push_str(" · ");
            theme_line.push_str(&tr("Tormenta"));
        }
        p.round(rect(662.0, 10.0, 382.0, 42.0), 10.0, hexa(0x14_10_1E, 0.55));
        p.text(
            (672.0, 24.0),
            11.0,
            hex(DIM),
            Align::Left,
            false,
            theme_line,
        );
        if sim.sandstorm > 0.0 || sim.blizzard > 0.0 || sim.heroic || !sim.allow_magic {
            let mut tags = Vec::new();
            if sim.sandstorm > 0.0 {
                tags.push(tr("Gittata -20%"));
            }
            if sim.blizzard > 0.0 {
                tags.push(tr("Nemici -15%"));
            }
            if sim.heroic {
                tags.push(tr("Eroica"));
            }
            if !sim.allow_magic {
                tags.push(tr("Niente magie"));
            }
            p.text(
                (672.0, 40.0),
                11.0,
                hex(GOLD),
                Align::Left,
                true,
                tags.join(" · "),
            );
        }
        // Barra del boss con indicatori delle fasi.
        if let Some(boss) = sim
            .enemies
            .iter()
            .filter(|e| e.kind.boss() && e.hp > 0.0)
            .max_by(|a, b| (a.hp / a.max_hp.max(0.01)).total_cmp(&(b.hp / b.max_hp.max(0.01))))
        {
            let r = rect(380.0, 66.0, 520.0, 48.0);
            p.panel(r, 12.0);
            p.text(
                (r.x + 16.0, r.y + 15.0),
                15.0,
                hex(GOLD),
                Align::Left,
                true,
                tr(boss.kind.name()),
            );
            let max_phases = if boss.kind == EnemyKind::Leviathan {
                3
            } else {
                2
            };
            let phase_text = trf(
                tr,
                "Fase {}/{}",
                &[&(boss.phase + 1).min(max_phases), &max_phases],
            );
            p.text(
                (r.x + r.w - 55.0, r.y + 15.0),
                12.0,
                hex(DIM),
                Align::Center,
                true,
                phase_text,
            );
            let part = (boss.hp / boss.max_hp.max(0.01)).clamp(0.0, 1.0);
            p.bar(
                rect(r.x + 16.0, r.y + 28.0, r.w - 32.0, 10.0),
                part,
                hex(if part > 0.5 { 0xE0_5C_40 } else { 0xF0_40_40 }),
            );
            if boss.shield > 0.0 {
                let sp = (boss.shield / boss.shield_max.max(0.01)).clamp(0.0, 1.0);
                p.bar(
                    rect(r.x + 16.0, r.y + 39.0, r.w - 32.0, 4.0),
                    sp,
                    hex(0x4A_F0_FF),
                );
            }
            for i in 0..max_phases {
                let x = r.x + r.w - 70.0 + 22.0 * i as f32;
                let on = boss.phase > i;
                p.disc(x, r.y + 39.0, 5.0, hex(if on { GOLD } else { 0x50_4A_60 }));
            }
        }

        p.panel(rect(214.0, 684.0, 792.0, 112.0), 14.0);
        let buttons = self.controls(tr, sim);
        for b in &buttons {
            match b.id {
                Act::Kind(kind) => self.draw_card(p, tr, sim, b, kind, mouse),
                Act::Meteor => {
                    self.draw_spell(
                        p,
                        b,
                        "meteor",
                        sim.meteor_wait / METEOR_COOLDOWN,
                        sim.meteor_wait,
                        self.aiming_meteor,
                        mouse,
                    );
                }
                Act::Freeze => {
                    self.draw_spell(
                        p,
                        b,
                        "freeze",
                        sim.freeze_wait / FREEZE_COOLDOWN,
                        sim.freeze_wait,
                        sim.freeze_time > 0.0,
                        mouse,
                    );
                }
                Act::Speed | Act::Pause | Act::Wave | Act::AutoStart => b.draw(p, mouse),
                _ => {}
            }
        }

        // Prossima ondata: chi arriva e quanti.
        p.panel(rect(1022.0, 684.0, 240.0, 56.0), 10.0);
        let mut squads: Vec<(EnemyKind, EnemyTraits, usize)> = Vec::new();
        for entry in sim.wave_entries(sim.wave + 1) {
            match squads
                .iter_mut()
                .find(|(k, t, _)| *k == entry.kind && *t == entry.traits)
            {
                Some((_, _, n)) => *n += 1,
                None => squads.push((entry.kind, entry.traits, 1)),
            }
        }
        for (i, (kind, traits, n)) in squads.iter().take(4).enumerate() {
            let x = 1052.0 + 58.0 * i as f32;
            let (sheet, _) = enemy_sheet(*kind);
            let unit = if kind.boss() { 22.0 } else { 42.0 };
            let lift = if kind.stats().flies { 14.0 } else { 0.0 };
            match enemy_tint(*kind) {
                Some(tint) => p.sprite_tinted(sheet, 16, (x, 728.0 - lift), unit, 1.0, tint),
                None => p.sprite(sheet, 16, (x, 728.0 - lift), unit, 1.0),
            }
            p.text(
                (x + 16.0, 727.0),
                13.0,
                hex(INK),
                Align::Left,
                true,
                n.to_string(),
            );
            if traits.any() {
                draw_trait_pips(p, x + 16.0, 735.0, *traits);
            }
        }
        p.text(
            (1142.0, 695.0),
            9.5,
            hex(DIM),
            Align::Center,
            false,
            tr("Clic: anteprima completa"),
        );
        if squads.len() > 4 {
            p.text(
                (1142.0, 716.0),
                10.0,
                hex(DIM),
                Align::Center,
                true,
                format!("+{}", squads.len() - 4),
            );
        }

        if let Some((text, age)) = &self.banner {
            let a = (age * 4.0).min(1.0) * ((2.6 - age) * 2.0).min(1.0);
            let w = (text.chars().count() as f32 * 17.0 + 80.0).min(1000.0);
            p.round(
                rect(640.0 - w / 2.0, 122.0, w, 54.0),
                27.0,
                hexa(0x14_10_1E, 0.72 * a),
            );
            p.text(
                (640.0, 149.0),
                27.0,
                hexa(GOLD, a),
                Align::Center,
                true,
                text.clone(),
            );
        } else if sim.countdown.is_finite() {
            let text = trf(
                tr,
                "Prossima ondata tra {} s",
                &[&(sim.countdown.ceil() as u32)],
            );
            p.text((1142.0, 672.0), 13.0, hex(INK), Align::Center, true, text);
        }

        if let (Some(r), Some(i)) = (self.popup(), self.selected.and_then(|c| sim.tower_at(c))) {
            let tower = &sim.towers[i];
            let s = sim.effective_stats(i);
            p.panel(r, 12.0);
            p.text(
                (r.x + 14.0, r.y + 20.0),
                17.0,
                hex(GOLD),
                Align::Left,
                true,
                tr(tower.kind.name()),
            );
            let grade = trf(
                tr,
                "Gradi {}/{}",
                &[
                    &tower.total_ranks(),
                    &tower.max_ranks(sim.config.unlock_all_paths),
                ],
            );
            p.text(
                (r.x + r.w - 12.0, r.y + 20.0),
                11.0,
                hex(DIM),
                Align::Center,
                true,
                grade,
            );
            let dps = s.damage / s.period
                + if tower.kind == TowerKind::Alchemist {
                    s.poison
                } else {
                    0.0
                };
            let mut line = if tower.kind.is_support() {
                aura_line(tr, &s)
            } else {
                trf(
                    tr,
                    "Danno/s {}   Gittata {}",
                    &[&(dps.round() as u32), &format!("{:.1}", s.range)],
                )
            };
            if !tower.kind.is_support() {
                line.push_str(" · ");
                line.push_str(&tr(s.damage_type.name()));
            }
            if s.detects_camo {
                line.push_str(" · ");
                line.push_str(&tr("vede Camo"));
            }
            p.text(
                (r.x + 14.0, r.y + 42.0),
                12.0,
                hex(INK),
                Align::Left,
                false,
                line,
            );
            let synth = sim.synergy_names(i);
            let mut second = trf(
                tr,
                "Sconfitti {} · Danno {}",
                &[&tower.kills, &(tower.damage_done.round() as u32)],
            );
            if tower.slow_time > 0.0 {
                second.push_str(&trf(
                    tr,
                    " · Rallenta {}s",
                    &[&(tower.slow_time.round() as u32)],
                ));
            }
            if !synth.is_empty() {
                second.push_str(" · ");
                let names: Vec<String> = synth.iter().map(|n| tr(n)).collect();
                second.push_str(&names.join(", "));
            }
            p.text(
                (r.x + 14.0, r.y + 60.0),
                11.0,
                hex(DIM),
                Align::Left,
                false,
                second,
            );
            let caption = tr(if sim.config.unlock_all_paths {
                "Tutte le vie sono sbloccate fino a 5/5"
            } else {
                "Una sola via può superare il grado 2 (fino a 5/5)"
            });
            p.text(
                (r.x + r.w / 2.0, r.y + popup_caption_y(tower.path_count())),
                10.0,
                hex(DIM),
                Align::Center,
                false,
                caption,
            );
            for b in &buttons {
                if matches!(b.id, Act::Upgrade(_) | Act::Ability | Act::Sell | Act::Aim) {
                    b.draw(p, mouse);
                }
            }
        }

        // Statistiche della torre sotto il puntatore, come nel popup ma
        // senza doverla selezionare.
        if self.playing()
            && self.selected.and_then(|c| sim.tower_at(c)).is_none()
            && let Some(cell) = self.tower_under(mouse)
            && let Some(i) = sim.tower_at(cell)
        {
            let tower = &sim.towers[i];
            let s = sim.effective_stats(i);
            let mut line = if tower.kind.is_support() {
                aura_line(tr, &s)
            } else {
                let dps = s.damage / s.period
                    + if tower.kind == TowerKind::Alchemist {
                        s.poison
                    } else {
                        0.0
                    };
                trf(
                    tr,
                    "Danno/s {}   Gittata {}",
                    &[&(dps.round() as u32), &format!("{:.1}", s.range)],
                )
            };
            if s.detects_camo {
                line.push_str(" · ");
                line.push_str(&tr("vede Camo"));
            }
            let w = 300.0;
            let r = rect(
                (mouse.0 + 18.0).clamp(12.0, W - w - 12.0),
                (mouse.1 + 18.0).clamp(70.0, 552.0),
                w,
                112.0,
            );
            p.panel(r, 12.0);
            p.text(
                (r.x + 14.0, r.y + 18.0),
                17.0,
                hex(GOLD),
                Align::Left,
                true,
                tr(tower.kind.name()),
            );
            p.text(
                (r.x + 14.0, r.y + 38.0),
                12.0,
                hex(INK),
                Align::Left,
                false,
                tr(tower.kind.about()),
            );
            let active: Vec<String> = (0..tower.path_count())
                .filter_map(|path| {
                    let rank = tower.paths[path];
                    (rank > 0).then(|| format!("{} {}/5", tr(tower.kind.paths()[path].name), rank))
                })
                .collect();
            for (row, chunk) in active.chunks(3).take(2).enumerate() {
                p.text(
                    (r.x + 14.0, r.y + 58.0 + 12.0 * row as f32),
                    9.0,
                    hex(LEAF),
                    Align::Left,
                    false,
                    chunk.join(" · "),
                );
            }
            p.text(
                (r.x + 14.0, r.y + 94.0),
                12.0,
                hex(DIM),
                Align::Left,
                false,
                line,
            );
        }

        // Spiegazione della carta o della magia sotto il puntatore.
        if let Some(b) = buttons.iter().find(|b| self.playing() && b.r.has(mouse)) {
            let (title, about, extra) = match b.id {
                Act::Kind(kind) => {
                    let s = kind.base_stats();
                    let dps = (s.damage / s.period
                        + if kind == TowerKind::Alchemist {
                            s.poison
                        } else {
                            0.0
                        })
                    .round() as u32;
                    let mut extra = if kind.is_support() {
                        aura_line(tr, &s)
                    } else {
                        trf(
                            tr,
                            "Danno/s {}   Gittata {}",
                            &[&dps, &format!("{:.1}", s.range)],
                        )
                    };
                    if s.detects_camo {
                        extra.push_str(" · ");
                        extra.push_str(&tr("vede Camo"));
                    }
                    (tr(kind.name()), tr(kind.about()), extra)
                }
                Act::Upgrade(path) => {
                    let Some(tower) = self
                        .selected
                        .and_then(|c| sim.tower_at(c))
                        .and_then(|i| sim.towers.get(i))
                    else {
                        return;
                    };
                    let path = path as usize;
                    let Some(def) = tower.path_def(path) else {
                        return;
                    };
                    (
                        tr(def.name),
                        tr(def.about),
                        format!("{}/5", tower.paths[path]),
                    )
                }
                Act::Meteor => (
                    tr("Meteora (M)"),
                    tr("Distrugge tutto in un'area"),
                    String::new(),
                ),
                Act::Freeze => (
                    tr("Gelo eterno (G)"),
                    tr("Rallenta tutti i nemici per qualche secondo"),
                    String::new(),
                ),
                Act::Ability => {
                    let Some(tower) = self
                        .selected
                        .and_then(|c| sim.tower_at(c))
                        .and_then(|i| sim.towers.get(i))
                    else {
                        return;
                    };
                    (
                        tr(ability_name(tower.kind)),
                        tr("Abilità attiva della torre (Q)"),
                        trf(tr, "Ricarica {} s", &[&(ABILITY_COOLDOWN as u32)]),
                    )
                }
                _ => return,
            };
            let w = 330.0;
            let r = rect(
                (b.r.center().0 - w / 2.0).clamp(12.0, W - w - 12.0),
                594.0,
                w,
                82.0,
            );
            p.panel(r, 12.0);
            let x = r.center().0;
            p.text((x, r.y + 20.0), 17.0, hex(GOLD), Align::Center, true, title);
            p.text((x, r.y + 43.0), 13.0, hex(INK), Align::Center, false, about);
            p.text((x, r.y + 64.0), 12.0, hex(DIM), Align::Center, false, extra);
        }
    }

    fn draw_card(
        &self,
        p: &mut Painter,
        tr: Translate,
        sim: &Sim,
        b: &Button<Act>,
        kind: TowerKind,
        mouse: (f32, f32),
    ) {
        let chosen = self.placing == Some(kind);
        let hover = b.r.has(mouse);
        let (top, bottom) = if chosen {
            (0x8A_64_28, 0x4C_34_14)
        } else {
            (0x4C_46_60, 0x2A_26_38)
        };
        p.round_gradient(b.r, 9.0, hex(top), hex(bottom));
        if hover {
            p.round(b.r, 9.0, hexa(0xFF_FF_FF, 0.10));
        }
        let edge = if chosen {
            hex(GOLD)
        } else {
            hexa(0xFF_FF_FF, 0.16)
        };
        p.outline(b.r.grow(-1.0), 8.0, if chosen { 2.2 } else { 1.0 }, edge);
        let frame = if turret(kind) {
            2
        } else {
            (self.clock * 6.0) as usize % 8
        };
        let shade = if b.enabled { 1.0 } else { 0.38 };
        if custom_tower(kind) {
            draw_custom_tower(
                p,
                kind,
                1,
                0,
                (b.r.x + 30.0, b.r.y + 39.0),
                40.0,
                self.clock,
                shade,
            );
        } else {
            p.sprite(
                sheet_of(kind, 1),
                frame,
                (b.r.x + 30.0, b.r.y + 42.0),
                40.0,
                shade,
            );
        }
        let cost = sim.build_cost(kind);
        let allowed = sim.kind_allowed(kind);
        let color = if allowed && sim.gold >= cost {
            GOLD
        } else {
            RED
        };
        p.sprite("coin", 0, (b.r.x + 64.0, b.r.y + 23.0), 16.0, shade);
        p.text(
            (b.r.x + 75.0, b.r.y + 23.0),
            15.0,
            hex(color),
            Align::Left,
            true,
            cost.to_string(),
        );
        if !allowed {
            p.text(
                (b.r.x + b.r.w - 16.0, b.r.y + 36.0),
                9.0,
                hex(RED),
                Align::Center,
                true,
                tr("limite"),
            );
        }
        let n = TowerKind::ALL.iter().position(|k| *k == kind).unwrap_or(0) + 1;
        p.text(
            (b.r.x + b.r.w - 12.0, b.r.y + 15.0),
            12.0,
            hex(DIM),
            Align::Center,
            true,
            n.to_string(),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_spell(
        &self,
        p: &mut Painter,
        b: &Button<Act>,
        icon: &str,
        part: f32,
        left: f32,
        on: bool,
        mouse: (f32, f32),
    ) {
        let (x, y) = b.r.center();
        p.disc(x, y + 3.0, 43.0, hexa(0, 0.45));
        p.disc(x, y, 42.0, hex(if on { GOLD } else { 0xA0_7C_40 }));
        p.disc(x, y, 38.5, hex(0x24_20_33));
        if b.r.has(mouse) && b.enabled {
            p.disc(x, y, 38.5, hexa(0xFF_FF_FF, 0.10));
        }
        p.pie(x, y, 38.5, part, hexa(0x90_90_B0, 0.28));
        p.sprite(icon, 0, (x, y), 62.0, if b.enabled { 1.0 } else { 0.35 });
        if left > 0.0 {
            p.text(
                (x, y),
                22.0,
                hex(INK),
                Align::Center,
                true,
                (left.ceil() as u32).to_string(),
            );
        }
    }

    fn draw_setup(&self, p: &mut Painter, tr: Translate, mouse: (f32, f32), records: &Records) {
        if self.options_open {
            self.draw_options(p, tr, mouse);
            return;
        }
        if self.bestiary_open {
            self.draw_bestiary(p, tr, mouse);
            return;
        }
        if self.campaign_open {
            self.draw_campaign(p, tr, mouse, records);
            return;
        }
        p.flood(hexa(0x0C_0A_14, 0.45));
        p.panel(rect(125.0, 56.0, 1030.0, 682.0), 22.0);
        p.text(
            (640.0, 100.0),
            36.0,
            hex(GOLD),
            Align::Center,
            true,
            tr("La difesa del castello"),
        );
        p.text(
            (640.0, 138.0),
            15.0,
            hex(DIM),
            Align::Center,
            false,
            tr(self.mode.note()),
        );
        for (i, map) in self.choices.iter().enumerate() {
            let r = card(i);
            let chosen = i == self.pick;
            p.round_gradient(
                r,
                14.0,
                hex(if chosen { 0x6A_52_2C } else { 0x3E_38_50 }),
                hex(0x24_20_30),
            );
            let (w, line) = if chosen {
                (3.0, hex(GOLD))
            } else {
                (1.2, hexa(0xFF_FF_FF, if r.has(mouse) { 0.5 } else { 0.18 }))
            };
            p.outline(r, 14.0, w, line);
            draw_mini(p, map, rect(r.x + 14.0, r.y + 12.0, r.w - 28.0, 160.0));
            p.text(
                (r.center().0, r.y + 200.0),
                21.0,
                hex(INK),
                Align::Center,
                true,
                tr(map.theme.name()),
            );
            let mut info = trf(
                tr,
                "Percorso {} · curve {}",
                &[&map.path.len(), &super::map::turns(&map.path)],
            );
            if map.has_branch() {
                info.push_str(" · ");
                info.push_str(&tr("bivio"));
            }
            p.text(
                (r.center().0, r.y + 222.0),
                13.0,
                hex(DIM),
                Align::Center,
                false,
                info,
            );
            let rule = tr(map.theme.rule());
            for (line_i, line) in wrap_text(&rule, 34).into_iter().take(2).enumerate() {
                p.text(
                    (r.center().0, r.y + 242.0 + 15.0 * line_i as f32),
                    10.5,
                    hexa(GOLD, 0.85),
                    Align::Center,
                    false,
                    line,
                );
            }
        }
        p.text(
            (640.0, 470.0),
            15.0,
            hex(DIM),
            Align::Center,
            false,
            tr("Lunghezza percorso"),
        );
        p.text(
            (640.0, 534.0),
            15.0,
            hex(DIM),
            Align::Center,
            false,
            tr("Difficoltà"),
        );
        for b in self.buttons(tr) {
            if !matches!(b.id, Act::PickMap(_)) {
                b.draw(p, mouse);
            }
        }
        let d = self.difficulty as usize;
        let campaign_total: u32 = records
            .tower_campaign_stars
            .iter()
            .map(|&s| u32::from(s))
            .sum();
        let achievements = (0..6).filter(|bit| records.has_achievement(*bit)).count();
        let best = if self.mode == Mode::Daily {
            let day = today_days();
            if records.tower_daily_day == day && records.tower_daily_score > 0 {
                trf(
                    tr,
                    "Sfida del giorno {}: {} punti",
                    &[&date_label(day), &grouped(records.tower_daily_score)],
                )
            } else {
                trf(tr, "Sfida del giorno {}", &[&date_label(day)])
            }
        } else if records.tower_best_score[d] > 0 || records.tower_wins[d] > 0 {
            trf(
                tr,
                "Primato: {} punti, ondata {} · vittorie {} · Campagna {}/54 · Obiettivi {}/6",
                &[
                    &grouped(records.tower_best_score[d]),
                    &records.tower_best_wave[d],
                    &records.tower_wins[d],
                    &campaign_total,
                    &achievements,
                ],
            )
        } else {
            trf(
                tr,
                "Campagna {}/54 · Obiettivi {}/6",
                &[&campaign_total, &achievements],
            )
        };
        p.text((640.0, 642.0), 12.5, hex(LEAF), Align::Center, false, best);
    }

    fn draw_campaign(&self, p: &mut Painter, tr: Translate, mouse: (f32, f32), records: &Records) {
        p.flood(hexa(0x08_06_10, 0.72));
        p.panel(rect(150.0, 56.0, 980.0, 682.0), 20.0);
        p.text(
            (640.0, 94.0),
            28.0,
            hex(GOLD),
            Align::Center,
            true,
            tr("Campagna"),
        );
        p.text(
            (640.0, 120.0),
            12.5,
            hex(DIM),
            Align::Center,
            false,
            tr("Completa una missione per sbloccare la successiva · 3 stelle senza perdere vite"),
        );
        let buttons = self.campaign_buttons(tr);
        for b in &buttons {
            if let Act::StartCampaign(i) = b.id {
                let r = b.r;
                b.draw(p, mouse);
                let Some(mission) = MISSIONS.get(i) else {
                    continue;
                };
                let unlocked = self.campaign_unlocked[i];
                let stars = records.tower_campaign_stars[i];
                let ink = if unlocked { INK } else { 0x80_7A_80 };
                p.text(
                    (r.x + 14.0, r.y + 20.0),
                    15.0,
                    hex(if unlocked { GOLD } else { ink }),
                    Align::Left,
                    true,
                    tr(mission.name),
                );
                let info = trf(
                    tr,
                    "{} · {} · {}",
                    &[
                        &tr(mission.theme.name()),
                        &tr(mission.length.name()),
                        &tr(mission.difficulty.name()),
                    ],
                );
                p.text(
                    (r.x + 16.0, r.y + 42.0),
                    10.5,
                    hex(ink),
                    Align::Left,
                    false,
                    info,
                );
                p.text(
                    (r.x + 16.0, r.y + 61.0),
                    10.0,
                    hex(if unlocked { DIM } else { 0x6A_64_6A }),
                    Align::Left,
                    false,
                    if unlocked {
                        trf(
                            tr,
                            "{} · {} ondate",
                            &[&tr(mission.rule.name()), &mission.waves],
                        )
                    } else {
                        tr("Bloccata: supera la missione precedente")
                    },
                );
                for s in 0..3 {
                    let icon = if s < stars { "star" } else { "star_off" };
                    p.sprite(
                        icon,
                        0,
                        (r.x + r.w - 68.0 + 21.0 * s as f32, r.y + 23.0),
                        20.0,
                        1.0,
                    );
                }
                if stars > 0 {
                    p.text(
                        (r.x + r.w - 42.0, r.y + 61.0),
                        10.0,
                        hex(GOLD),
                        Align::Center,
                        true,
                        tr(campaign::medal(stars)),
                    );
                }
            } else {
                b.draw(p, mouse);
            }
        }
    }

    fn draw_relic(&self, p: &mut Painter, tr: Translate, mouse: (f32, f32), offer: &[u8]) {
        p.flood(hexa(0x08_06_10, 0.72));
        p.panel(rect(260.0, 170.0, 760.0, 380.0), 20.0);
        p.text(
            (640.0, 214.0),
            28.0,
            hex(GOLD),
            Align::Center,
            true,
            tr("Scegli una reliquia"),
        );
        p.text(
            (640.0, 248.0),
            13.0,
            hex(DIM),
            Align::Center,
            false,
            tr("Dopo ogni 5 ondate puoi scegliere un potenziamento permanente"),
        );
        for (i, id) in offer.iter().enumerate() {
            let (name, about) = RELICS[(*id as usize).min(RELICS.len().saturating_sub(1))];
            let about = tr(about);
            let r = rect(300.0 + 230.0 * i as f32, 278.0, 210.0, 124.0);
            p.panel(r, 14.0);
            p.text(
                (r.center().0, r.y + 26.0),
                18.0,
                hex(GOLD),
                Align::Center,
                true,
                tr(name),
            );
            for (j, line) in wrap_text(&about, 26).into_iter().enumerate() {
                p.text(
                    (r.center().0, r.y + 54.0 + 18.0 * j as f32),
                    12.5,
                    hex(INK),
                    Align::Center,
                    false,
                    line,
                );
            }
            p.text(
                (r.center().0, r.y + 108.0),
                11.0,
                hex(DIM),
                Align::Center,
                false,
                format!("{} / {}", i + 1, offer.len()),
            );
        }
        for b in self.relic_buttons(tr, offer) {
            b.draw(p, mouse);
        }
    }

    fn draw_preview(&self, p: &mut Painter, tr: Translate, mouse: (f32, f32), sim: &Sim) {
        let entries = sim.wave_entries(sim.wave + 1);
        let mut squads: Vec<(EnemyKind, EnemyTraits, usize)> = Vec::new();
        for entry in &entries {
            match squads
                .iter_mut()
                .find(|(k, t, _)| *k == entry.kind && *t == entry.traits)
            {
                Some((_, _, n)) => *n += 1,
                None => squads.push((entry.kind, entry.traits, 1)),
            }
        }
        p.flood(hexa(0x08_06_10, 0.72));
        p.panel(rect(190.0, 96.0, 900.0, 560.0), 20.0);
        p.text(
            (640.0, 138.0),
            28.0,
            hex(GOLD),
            Align::Center,
            true,
            trf(tr, "Anteprima ondata {}", &[&(sim.wave + 1)]),
        );
        p.text(
            (640.0, 166.0),
            12.5,
            hex(DIM),
            Align::Center,
            false,
            trf(
                tr,
                "{} nemici in {} gruppi",
                &[&entries.len(), &squads.len()],
            ),
        );
        for (i, (kind, traits, n)) in squads.iter().enumerate() {
            let col = i % 2;
            let row = i / 2;
            let x = 230.0 + 430.0 * col as f32;
            let y = 204.0 + 46.0 * row as f32;
            if y > 610.0 {
                break;
            }
            let (sheet, _) = enemy_sheet(*kind);
            let unit = if kind.boss() { 24.0 } else { 40.0 };
            let lift = if kind.stats().flies { 10.0 } else { 0.0 };
            match enemy_tint(*kind) {
                Some(tint) => p.sprite_tinted(sheet, 16, (x, y + lift), unit, 1.0, tint),
                None => p.sprite(sheet, 16, (x, y + lift), unit, 1.0),
            }
            p.text(
                (x + 30.0, y - 4.0),
                14.0,
                hex(if kind.boss() { GOLD } else { INK }),
                Align::Left,
                true,
                format!("×{} {}", n, tr(kind.name())),
            );
            if traits.any() {
                draw_trait_pips(p, x + 38.0, y + 18.0, *traits);
                let mut names = Vec::new();
                if traits.camo {
                    names.push(tr("Camo"));
                }
                if traits.fortified {
                    names.push(tr("Fortificato"));
                }
                if traits.regrow {
                    names.push(tr("Rigenerante"));
                }
                if traits.shielded {
                    names.push(tr("Scudato"));
                }
                if traits.splitter {
                    names.push(tr("Sdoppiante"));
                }
                if traits.enraged {
                    names.push(tr("Infuriato"));
                }
                p.text(
                    (x + 60.0, y + 18.0),
                    10.5,
                    hex(DIM),
                    Align::Left,
                    false,
                    names.join(" · "),
                );
            }
        }
        if entries.is_empty() {
            p.text(
                (640.0, 340.0),
                16.0,
                hex(DIM),
                Align::Center,
                false,
                tr("Nessuna ondata successiva"),
            );
        }
        for b in self.buttons(tr) {
            b.draw(p, mouse);
        }
    }

    fn draw_options(&self, p: &mut Painter, tr: Translate, mouse: (f32, f32)) {
        p.flood(hexa(0x08_06_10, 0.72));
        p.panel(rect(220.0, 80.0, 840.0, 640.0), 20.0);
        p.text(
            (640.0, 108.0),
            24.0,
            hex(GOLD),
            Align::Center,
            true,
            tr("Opzioni"),
        );
        match self.options_page {
            SettingsPage::Game => {
                let fields = [
                    OptionField::StartingGold,
                    OptionField::Lives,
                    OptionField::WaveBonus,
                    OptionField::EarlyBonus,
                    OptionField::Interest,
                    OptionField::KillReward,
                    OptionField::WavesToWin,
                    OptionField::MapTheme,
                ];
                for (i, field) in fields.into_iter().enumerate() {
                    let y = 210.0 + 54.0 * i as f32;
                    p.text(
                        (300.0, y),
                        15.0,
                        hex(INK),
                        Align::Left,
                        false,
                        tr(option_title(field)),
                    );
                    p.text(
                        (875.0, y),
                        16.0,
                        hex(GOLD),
                        Align::Center,
                        true,
                        option_display(tr, &self.config, self.settings_tower, field),
                    );
                }
            }
            SettingsPage::Enemies => {
                let fields = [
                    OptionField::EnemyHp,
                    OptionField::EnemyHpWave,
                    OptionField::EnemySpeed,
                    OptionField::EnemySpeedWave,
                ];
                for (i, field) in fields.into_iter().enumerate() {
                    let y = 210.0 + 58.0 * i as f32;
                    p.text(
                        (300.0, y),
                        15.0,
                        hex(INK),
                        Align::Left,
                        false,
                        tr(option_title(field)),
                    );
                    p.text(
                        (875.0, y),
                        16.0,
                        hex(GOLD),
                        Align::Center,
                        true,
                        option_display(tr, &self.config, self.settings_tower, field),
                    );
                }
            }
            SettingsPage::Towers => {
                p.text(
                    (640.0, 320.0),
                    14.0,
                    hex(RED),
                    Align::Center,
                    true,
                    tr("⚠ Il tuning manuale può rompere il gioco e i primati."),
                );
                p.text(
                    (640.0, 342.0),
                    12.0,
                    hex(DIM),
                    Align::Center,
                    false,
                    tr("Modifica costo, danno, raggio e cadenza di ogni torre."),
                );
                if self.config.tuning_enabled {
                    let tower = TowerKind::ALL[self.settings_tower.min(7)];
                    p.text(
                        (640.0, 384.0),
                        18.0,
                        hex(GOLD),
                        Align::Center,
                        true,
                        tr(tower.name()),
                    );
                    let fields = [
                        OptionField::TowerCost,
                        OptionField::TowerDamage,
                        OptionField::TowerRange,
                        OptionField::TowerRate,
                    ];
                    for (i, field) in fields.into_iter().enumerate() {
                        let y = 438.0 + 52.0 * i as f32;
                        p.text(
                            (300.0, y),
                            15.0,
                            hex(INK),
                            Align::Left,
                            false,
                            tr(option_title(field)),
                        );
                        p.text(
                            (875.0, y),
                            16.0,
                            hex(GOLD),
                            Align::Center,
                            true,
                            option_display(tr, &self.config, self.settings_tower, field),
                        );
                    }
                } else {
                    p.text(
                        (640.0, 400.0),
                        14.0,
                        hex(DIM),
                        Align::Center,
                        false,
                        tr("Attiva il tuning per modificare i valori delle singole torri."),
                    );
                }
                p.text(
                    (640.0, 622.0),
                    10.0,
                    hexa(RED, 0.9),
                    Align::Center,
                    false,
                    tr("Le partite con sblocco o tuning attivo non aggiornano i primati."),
                );
            }
        }
        for b in self.option_buttons(tr) {
            b.draw(p, mouse);
        }
    }

    fn draw_bestiary(&self, p: &mut Painter, tr: Translate, mouse: (f32, f32)) {
        p.flood(hexa(0x08_06_10, 0.75));
        p.panel(rect(260.0, 70.0, 760.0, 660.0), 20.0);
        p.text(
            (640.0, 108.0),
            28.0,
            hex(GOLD),
            Align::Center,
            true,
            tr("Bestiario"),
        );
        let idx = self.bestiary_index % EnemyKind::ALL.len();
        let kind = EnemyKind::ALL[idx];
        p.text(
            (640.0, 146.0),
            12.0,
            hex(DIM),
            Align::Center,
            false,
            format!("{} / {}", idx + 1, EnemyKind::ALL.len()),
        );
        p.text(
            (640.0, 196.0),
            22.0,
            hex(GOLD),
            Align::Center,
            true,
            tr(kind.name()),
        );
        let preview = rect(300.0, 230.0, 220.0, 190.0);
        p.round(preview, 12.0, hex(0x1A_1826));
        p.outline(preview, 12.0, 1.2, hexa(0xFF_FF_FF, 0.14));
        let (sheet, scale) = enemy_sheet(kind);
        let unit = (140.0 * scale).min(190.0);
        let lift = if kind.stats().flies { -18.0 } else { 0.0 };
        match enemy_tint(kind) {
            Some(tint) => p.sprite_tinted(sheet, 16, (410.0, 350.0 + lift), unit, 1.0, tint),
            None => p.sprite(sheet, 16, (410.0, 350.0 + lift), unit, 1.0),
        }
        let inherent = kind.inherent_traits();
        if inherent.any() {
            draw_trait_pips(p, 410.0, 404.0, inherent);
        }
        let s = kind.stats();
        let rows = [
            ("Vita", format!("{:.0}", s.hp)),
            ("Velocità", format!("{:.2}", s.speed)),
            ("Corazza", format!("{:.0}", s.armor)),
            ("Ricompensa", format!("{} {}", s.bounty, tr("oro"))),
            ("Vite perse", s.lives.to_string()),
            (
                "Tipo",
                format!(
                    "{} · {}",
                    if s.flies {
                        tr("Volante")
                    } else {
                        tr("Terrestre")
                    },
                    if kind.boss() {
                        tr("Boss")
                    } else {
                        tr("Nemico")
                    }
                ),
            ),
        ];
        for (i, (label, value)) in rows.into_iter().enumerate() {
            let y = 258.0 + 29.0 * i as f32;
            p.text((560.0, y), 14.0, hex(DIM), Align::Left, false, tr(label));
            p.text((770.0, y), 14.0, hex(GOLD), Align::Left, true, value);
        }
        let notes = kind.resist_notes();
        let resist_line = if notes.is_empty() {
            tr("Nessuna resistenza o debolezza particolare")
        } else {
            let parts: Vec<String> = notes
                .iter()
                .map(|(dtype, mult)| trf(tr, "{} ×{}", &[&tr(dtype.name()), &format!("{mult:.2}")]))
                .collect();
            format!("{}: {}", tr("Resistenze"), parts.join(" · "))
        };
        for (i, line) in wrap_text(&resist_line, 82).into_iter().take(2).enumerate() {
            p.text(
                (640.0, 408.0 + 16.0 * i as f32),
                11.5,
                hex(if notes.is_empty() { DIM } else { GOLD }),
                Align::Center,
                false,
                line,
            );
        }
        for (i, line) in wrap_text(&tr(kind.about()), 76).into_iter().enumerate() {
            p.text(
                (640.0, 456.0 + 20.0 * i as f32),
                13.0,
                hex(INK),
                Align::Center,
                false,
                line,
            );
        }
        let legend = [
            [
                (0xB8_58_FF, "Camo"),
                (0xFF_9A_40, "Fortificato"),
                (0x60_F0_70, "Rigenerante"),
            ],
            [
                (0x4A_F0_FF, "Scudato"),
                (0xF0_D0_40, "Sdoppiante"),
                (0xFF_40_40, "Infuriato"),
            ],
        ];
        for (row, items) in legend.into_iter().enumerate() {
            for (col, (color, label)) in items.into_iter().enumerate() {
                let x = 336.0 + 230.0 * col as f32;
                let y = 520.0 + 30.0 * row as f32;
                p.disc(x, y, 6.0, hex(color));
                p.text((x + 14.0, y), 13.0, hex(INK), Align::Left, false, tr(label));
            }
        }
        for (i, line) in wrap_text(
            &tr("I tratti possono combinarsi tra loro nelle ondate avanzate; le torri con rilevamento vedono i nemici Camo."),
            82,
        )
        .into_iter()
        .enumerate()
        {
            p.text(
                (640.0, 592.0 + 19.0 * i as f32),
                11.5,
                hex(DIM),
                Align::Center,
                false,
                line,
            );
        }
        for b in self.bestiary_buttons(tr) {
            b.draw(p, mouse);
        }
    }

    fn draw_dialog(&self, p: &mut Painter, tr: Translate, mouse: (f32, f32), records: &Records) {
        let Some(sim) = &self.sim else { return };
        if self.preview_open {
            self.draw_preview(p, tr, mouse, sim);
            return;
        }
        if let Some(offer) = &sim.relic_offer {
            self.draw_relic(p, tr, mouse, offer);
            return;
        }
        let (title, color) = match sim.outcome {
            Outcome::Won => ("Vittoria!", GOLD),
            Outcome::Lost => ("Il castello è caduto", RED),
            Outcome::Playing if self.paused => ("In pausa", INK),
            Outcome::Playing => return,
        };
        p.flood(hexa(0x08_06_10, 0.6));
        p.panel(rect(400.0, 170.0, 480.0, 420.0), 20.0);
        p.text(
            (640.0, 216.0),
            36.0,
            hex(color),
            Align::Center,
            true,
            tr(title),
        );
        if sim.outcome == Outcome::Playing {
            p.text(
                (640.0, 262.0),
                13.0,
                hex(DIM),
                Align::Center,
                false,
                tr("1-8 torri · Spazio ondata · F velocità · M meteora · G gelo"),
            );
            p.text(
                (640.0, 284.0),
                13.0,
                hex(DIM),
                Align::Center,
                false,
                tr("Q abilità · T mira · U potenzia · V vendi · B anteprima · tasto destro annulla"),
            );
        } else {
            let stars = match self.mode {
                Mode::Campaign(_) => campaign::stars_for(sim),
                _ if sim.outcome == Outcome::Lost => 0,
                _ if sim.lives >= 18 => 3,
                _ if sim.lives >= 10 => 2,
                _ if sim.outcome == Outcome::Won => 1,
                _ => 0,
            };
            for i in 0..3 {
                let icon = if i < stars { "star" } else { "star_off" };
                let y = if i == 1 { 262.0 } else { 270.0 };
                p.sprite(icon, 0, (580.0 + 60.0 * i as f32, y), 58.0, 1.0);
            }
            let line = trf(
                tr,
                "Punti {} · ondata {}",
                &[&grouped(sim.score), &sim.wave],
            );
            p.text(
                (640.0, 300.0),
                13.0,
                hex(DIM),
                Align::Center,
                false,
                tr(self.mode.name()),
            );
            p.text((640.0, 324.0), 20.0, hex(INK), Align::Center, true, line);
            let best = records.tower_best_score[self.difficulty as usize];
            let (text, color) = match self.mode {
                Mode::Campaign(_) => {
                    let s = campaign::stars_for(sim);
                    (
                        trf(
                            tr,
                            "Medaglia: {} · stelle {}/3",
                            &[&tr(campaign::medal(s)), &s],
                        ),
                        if s > 0 { GOLD } else { DIM },
                    )
                }
                Mode::Daily => {
                    let day = today_days();
                    (
                        if self.new_record {
                            tr("Nuovo record giornaliero!")
                        } else {
                            let s = if records.tower_daily_day == day {
                                records.tower_daily_score
                            } else {
                                0
                            };
                            // testo semplice, senza prestiti temporanei
                            let _ = s;
                            tr("Record della sfida del giorno")
                        },
                        if self.new_record { LEAF } else { DIM },
                    )
                }
                _ => {
                    if self.new_record {
                        (tr("Nuovo primato!"), LEAF)
                    } else {
                        (trf(tr, "Primato: {}", &[&grouped(best)]), DIM)
                    }
                }
            };
            p.text((640.0, 354.0), 15.0, hex(color), Align::Center, false, text);
        }
        for b in self.buttons(tr) {
            b.draw(p, mouse);
        }
    }
}

fn wrap_text(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > max_chars {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Mappa in miniatura per la scelta.
fn draw_mini(p: &mut Painter, map: &Map, r: Rect) {
    let (ground, road, rim, dot, water) = match map.theme {
        Theme::Meadow => (0x6C_A0_40, 0xD8_B8_88, 0x7A_58_38, 0x2E_6A_2C, 0x40_A8_D0),
        Theme::Desert => (0xDC_B0_70, 0xA0_6C_44, 0x74_48_2C, 0x5A_90_48, 0x40_B8_B0),
        Theme::Snow => (0xDC_E8_F6, 0x84_8E_A6, 0x5C_66_80, 0x3E_7C_65, 0x80_C8_EC),
        Theme::Volcano => (0x4A_3C_40, 0x9A_8C_88, 0x26_1C_20, 0x1E_16_1A, 0xFF_78_20),
    };
    p.round(r, 8.0, hex(ground));
    let k = ((r.w - 12.0) / COLS as f32).min((r.h - 10.0) / ROWS as f32);
    let o = (
        r.center().0 - k * COLS as f32 / 2.0,
        r.center().1 - k * ROWS as f32 / 2.0,
    );
    let at = |x: f32, y: f32| (o.0 + x.clamp(0.0, COLS as f32) * k, o.1 + y * k);
    if let Some(branch) = &map.branch_line {
        let bline: Vec<(f32, f32)> = branch.iter().map(|(x, y)| at(*x, *y)).collect();
        p.polyline(&bline, k * 1.0, hex(rim));
        p.polyline(&bline, k * 0.72, hex(road));
    }
    let line: Vec<(f32, f32)> = map.line.iter().map(|(x, y)| at(*x, *y)).collect();
    p.polyline(&line, k * 1.0, hex(rim));
    p.polyline(&line, k * 0.72, hex(road));
    for row in 0..ROWS {
        for c in 0..COLS {
            let (x, y) = at(c as f32 + 0.5, row as f32 + 0.5);
            match map.tile((c, row)) {
                Some(Tile::Prop(_)) => p.disc(x, y, k * 0.32, hex(dot)),
                Some(Tile::Water) => p.disc(x, y, k * 0.62, hex(water)),
                _ => {}
            }
        }
    }
    let (first, last) = (line[0], line[line.len() - 1]);
    p.disc(first.0, first.1, k * 0.6, hex(0xB0_60_F0));
    if let Some(branch) = &map.branch_line
        && let Some(b) = branch.first()
    {
        let (x, y) = at(b.0, b.1);
        p.disc(x, y, k * 0.5, hex(0xB0_60_F0));
    }
    p.disc(last.0, last.1, k * 0.6, hex(0x40_90_F0));
}
