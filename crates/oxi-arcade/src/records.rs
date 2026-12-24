//! Primati, in un piccolo JSON nella cartella dei dati.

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
    /// Vittorie a Facile, Normale, Difficile.
    pub tower_wins: [u32; 3],
    pub snake_best: u32,
    pub blocks_best: u32,
    pub blocks_lines: u32,
    /// Ultimo livello iniziale scelto e livello del primato corrente.
    pub blocks_start_level: u32,
    pub blocks_best_level: u32,
    pub g2048_best: u32,
    pub g2048_tile: u32,
}

impl Records {
    pub fn load(path: PathBuf) -> Self {
        let mut records: Self = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        records.path = Some(path);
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
}
