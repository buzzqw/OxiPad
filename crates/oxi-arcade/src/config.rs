//! Opzioni di partita e tuning delle torri, ispirate a `games.js`.
//!
//! I valori sono percentuali o numeri interi semplici, salvati in
//! `arcade.json` insieme ai primati. I default riproducono il
//! bilanciamento classico di OxiTD.

use serde::{Deserialize, Serialize};

/// Modificatori per una singola torre (percentuali, 100 = normale).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TowerTuning {
    pub cost_pct: u32,
    pub damage_pct: u32,
    pub range_pct: u32,
    /// Cadenza di tiro: 200 = il doppio di veloce, 50 = metà.
    pub rate_pct: u32,
}

impl Default for TowerTuning {
    fn default() -> Self {
        Self {
            cost_pct: 100,
            damage_pct: 100,
            range_pct: 100,
            rate_pct: 100,
        }
    }
}

/// Configurazione della partita e della sala giochi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameConfig {
    /// Percentuale dell'oro iniziale della difficoltà scelta.
    pub starting_gold_pct: u32,
    /// Vite iniziali.
    pub lives: u32,
    /// Percentuale del bonus di fine ondata.
    pub wave_bonus_pct: u32,
    /// Percentuale del bonus per aver chiamato l'ondata in anticipo.
    pub early_bonus_pct: u32,
    /// Interesse sull'oro posseduto a fine ondata (0 = nessuno).
    pub interest_pct: u32,
    /// Percentuale dell'oro guadagnato per ogni nemico sconfitto.
    pub kill_reward_pct: u32,
    /// Ondate da superare per vincere (poi si può continuare all'infinito).
    pub waves_to_win: u32,
    /// Percentuale della vita dei nemici.
    pub enemy_hp_pct: u32,
    /// Quanto cresce la vita con le ondate (100 = bilanciamento classico).
    pub enemy_hp_wave_pct: u32,
    /// Percentuale della velocità dei nemici.
    pub enemy_speed_pct: u32,
    /// Velocità aggiuntiva per ondata, in punti percentuali (0 = nessuna).
    pub enemy_speed_wave_pct: u32,
    /// Tema della mappa: 0 = casuale, 1..4 = Prateria, Deserto, Ghiacci, Vulcano.
    pub map_theme: u8,
    /// Avvia automaticamente le ondate; si attiva dalla mappa, non da qui.
    pub auto_start_wave: bool,
    /// Sblocca tutte le vie di potenziamento fino a 5/5 (sandbox).
    pub unlock_all_paths: bool,
    /// Abilita il tuning manuale delle torri (avanzato, rischioso).
    pub tuning_enabled: bool,
    pub tower_tuning: [TowerTuning; 8],
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            starting_gold_pct: 100,
            lives: 20,
            wave_bonus_pct: 100,
            early_bonus_pct: 100,
            interest_pct: 0,
            kill_reward_pct: 100,
            waves_to_win: 30,
            enemy_hp_pct: 100,
            enemy_hp_wave_pct: 100,
            enemy_speed_pct: 100,
            enemy_speed_wave_pct: 0,
            map_theme: 0,
            auto_start_wave: false,
            unlock_all_paths: false,
            tuning_enabled: false,
            tower_tuning: [TowerTuning::default(); 8],
        }
    }
}

impl GameConfig {
    /// Vero se sono attive opzioni sandbox/tuning: niente primati ufficiali.
    pub fn sandbox(&self) -> bool {
        self.unlock_all_paths || self.tuning_enabled
    }

    pub fn tuning(&self, index: usize) -> TowerTuning {
        if self.tuning_enabled {
            self.tower_tuning.get(index).copied().unwrap_or_default()
        } else {
            TowerTuning::default()
        }
    }
}
