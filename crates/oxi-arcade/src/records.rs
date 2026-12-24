//! Primati, in un piccolo JSON nella cartella dei dati.

use crate::config::GameConfig;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Records {
    #[serde(skip)]
    path: Option<PathBuf>,
    #[serde(skip)]
    changed: bool,
    pub tower_score: u32,
    pub tower_wave: u32,
    /// Vittorie e primati per Facile, Normale, Difficile.
    pub tower_wins: [u32; 3],
    pub tower_best_score: [u32; 3],
    pub tower_best_wave: [u32; 3],
    /// Stelle conquistate nelle 18 missioni della campagna (0-3).
    pub tower_campaign_stars: [u8; 18],
    /// Miglior punteggio della sfida del giorno: giorno e punti.
    pub tower_daily_day: u32,
    pub tower_daily_score: u32,
    /// Obiettivi locali sbloccati (bitmask).
    pub tower_achievements: u32,
    pub snake_best: u32,
    pub blocks_best: u32,
    pub blocks_lines: u32,
    /// Ultimo livello iniziale scelto e livello del primato corrente.
    pub blocks_start_level: u32,
    pub blocks_best_level: u32,
    pub g2048_best: u32,
    pub g2048_tile: u32,
    /// Opzioni di partita e tuning torri del Tower Defense.
    pub config: GameConfig,
}

impl Records {
    pub fn load(path: PathBuf) -> Self {
        let mut records: Self = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        records.path = Some(path);
        // I primati salvati prima dei record per difficoltà restano sul
        // livello Normale, che era quello predefinito.
        if records.tower_score > 0 && records.tower_best_score == [0; 3] {
            records.tower_best_score[1] = records.tower_score;
            records.tower_best_wave[1] = records.tower_wave;
            records.changed = true;
        }
        records
    }

    /// Ricorda il livello iniziale scelto per i blocchi.
    pub fn set_blocks_level(&mut self, level: u32) {
        if self.blocks_start_level != level {
            self.blocks_start_level = level;
            self.changed = true;
        }
    }

    pub fn note_blocks_record_level(&mut self, level: u32) {
        if self.blocks_best_level != level {
            self.blocks_best_level = level;
            self.changed = true;
        }
    }

    /// Percorso del salvataggio automatico della partita in corso.
    pub fn save_path(&self) -> Option<PathBuf> {
        self.path
            .as_ref()
            .and_then(|p| p.parent().map(|dir| dir.join("tower_save.json")))
    }

    /// Alza un primato; vero se è nuovo.
    pub fn raise(&mut self, pick: impl Fn(&mut Self) -> &mut u32, value: u32) -> bool {
        let slot = pick(self);
        let better = value > *slot;
        if better {
            *slot = value;
            self.changed = true;
        }
        better
    }

    pub fn win(&mut self, difficulty: usize) {
        self.tower_wins[difficulty.min(2)] += 1;
        self.changed = true;
    }

    pub fn campaign_star(&mut self, mission: usize, stars: u8) -> bool {
        let Some(slot) = self.tower_campaign_stars.get_mut(mission) else {
            return false;
        };
        if stars > *slot {
            *slot = stars;
            self.changed = true;
            true
        } else {
            false
        }
    }

    pub fn daily_score(&mut self, day: u32, score: u32) -> bool {
        if self.tower_daily_day != day {
            self.tower_daily_day = day;
            self.tower_daily_score = score;
            self.changed = true;
            true
        } else if score > self.tower_daily_score {
            self.tower_daily_score = score;
            self.changed = true;
            true
        } else {
            false
        }
    }

    pub fn unlock(&mut self, bit: u8) -> bool {
        let mask = 1u32 << bit.min(31);
        if self.tower_achievements & mask == 0 {
            self.tower_achievements |= mask;
            self.changed = true;
            true
        } else {
            false
        }
    }

    pub fn has_achievement(&self, bit: u8) -> bool {
        self.tower_achievements & (1u32 << bit.min(31)) != 0
    }

    pub fn set_config(&mut self, config: GameConfig) {
        if self.config != config {
            self.config = config;
            self.changed = true;
        }
    }

    /// Scrive solo se qualcosa è cambiato; un disco pieno non ferma il
    /// gioco, si riprova al prossimo primato.
    pub fn save(&mut self) {
        let Some(path) = self.path.clone().filter(|_| self.changed) else {
            return;
        };
        let Ok(bytes) = serde_json::to_vec_pretty(self) else {
            return;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let partial = path.with_extension("json.part");
        if std::fs::write(&partial, bytes).is_ok() && std::fs::rename(&partial, &path).is_ok() {
            self.changed = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_survive_a_round_trip_and_only_rise() {
        let dir = std::env::temp_dir().join(format!("oxi-arcade-{}", std::process::id()));
        let path = dir.join("arcade.json");
        let mut records = Records::load(path.clone());
        assert!(records.raise(|r| &mut r.snake_best, 40));
        assert!(!records.raise(|r| &mut r.snake_best, 30));
        records.save();
        assert_eq!(Records::load(path).snake_best, 40);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn old_global_tower_records_migrate_to_normal_and_per_difficulty_records_are_separate() {
        let dir = std::env::temp_dir().join(format!("oxi-arcade-{}-b", std::process::id()));
        let path = dir.join("arcade.json");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            &path,
            r#"{"tower_score": 1200, "tower_wave": 15, "tower_wins": [0, 0, 0]}"#,
        )
        .unwrap();
        let mut records = Records::load(path.clone());
        assert_eq!(records.tower_best_score, [0, 1200, 0]);
        assert_eq!(records.tower_best_wave, [0, 15, 0]);
        records.win(2);
        assert!(records.raise(|r| &mut r.tower_best_score[0], 300));
        assert_eq!(records.tower_best_score, [300, 1200, 0]);
        assert_eq!(records.tower_wins, [0, 0, 1]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
