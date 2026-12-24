//! Campagna: scenari fissi con stelle, medaglie e sblocco progressivo.

use super::map::{PathLength, Theme};
use super::sim::{Difficulty, Sim, WAVES};
use crate::config::GameConfig;
use crate::records::Records;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    Standard,
    NoMagic,
    ThreeKinds,
}

impl Rule {
    pub fn name(self) -> &'static str {
        match self {
            Rule::Standard => "Regola standard",
            Rule::NoMagic => "Niente magie",
            Rule::ThreeKinds => "Solo 3 tipi di torre",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Mission {
    pub name: &'static str,
    pub theme: Theme,
    pub length: PathLength,
    pub difficulty: Difficulty,
    pub seed: u64,
    pub waves: u32,
    pub lives: u32,
    pub rule: Rule,
}

pub const MISSIONS: [Mission; 18] = [
    Mission {
        name: "I cancelli del prato",
        theme: Theme::Meadow,
        length: PathLength::Short,
        difficulty: Difficulty::Easy,
        seed: 101,
        waves: 15,
        lives: 20,
        rule: Rule::Standard,
    },
    Mission {
        name: "Il sentiero dei predoni",
        theme: Theme::Meadow,
        length: PathLength::Medium,
        difficulty: Difficulty::Easy,
        seed: 102,
        waves: 20,
        lives: 20,
        rule: Rule::Standard,
    },
    Mission {
        name: "La radura contesa",
        theme: Theme::Meadow,
        length: PathLength::Medium,
        difficulty: Difficulty::Normal,
        seed: 103,
        waves: 20,
        lives: 18,
        rule: Rule::Standard,
    },
    Mission {
        name: "Doline di sabbia",
        theme: Theme::Desert,
        length: PathLength::Short,
        difficulty: Difficulty::Easy,
        seed: 104,
        waves: 18,
        lives: 20,
        rule: Rule::Standard,
    },
    Mission {
        name: "La carovana",
        theme: Theme::Desert,
        length: PathLength::Medium,
        difficulty: Difficulty::Normal,
        seed: 105,
        waves: 22,
        lives: 18,
        rule: Rule::NoMagic,
    },
    Mission {
        name: "Miraggio rosso",
        theme: Theme::Desert,
        length: PathLength::Long,
        difficulty: Difficulty::Normal,
        seed: 106,
        waves: 25,
        lives: 16,
        rule: Rule::Standard,
    },
    Mission {
        name: "Passo ghiacciato",
        theme: Theme::Snow,
        length: PathLength::Short,
        difficulty: Difficulty::Normal,
        seed: 107,
        waves: 18,
        lives: 18,
        rule: Rule::Standard,
    },
    Mission {
        name: "Il lago silenzioso",
        theme: Theme::Snow,
        length: PathLength::Medium,
        difficulty: Difficulty::Normal,
        seed: 108,
        waves: 24,
        lives: 16,
        rule: Rule::ThreeKinds,
    },
    Mission {
        name: "Bufera eterna",
        theme: Theme::Snow,
        length: PathLength::Long,
        difficulty: Difficulty::Hard,
        seed: 109,
        waves: 25,
        lives: 15,
        rule: Rule::Standard,
    },
    Mission {
        name: "Cratere fumante",
        theme: Theme::Volcano,
        length: PathLength::Short,
        difficulty: Difficulty::Normal,
        seed: 110,
        waves: 20,
        lives: 16,
        rule: Rule::NoMagic,
    },
    Mission {
        name: "Fiumi di magma",
        theme: Theme::Volcano,
        length: PathLength::Medium,
        difficulty: Difficulty::Hard,
        seed: 111,
        waves: 25,
        lives: 15,
        rule: Rule::ThreeKinds,
    },
    Mission {
        name: "Il cuore del vulcano",
        theme: Theme::Volcano,
        length: PathLength::Long,
        difficulty: Difficulty::Hard,
        seed: 112,
        waves: 30,
        lives: 12,
        rule: Rule::Standard,
    },
    Mission {
        name: "Sfida dei tre stendardi",
        theme: Theme::Meadow,
        length: PathLength::Long,
        difficulty: Difficulty::Normal,
        seed: 113,
        waves: 22,
        lives: 18,
        rule: Rule::ThreeKinds,
    },
    Mission {
        name: "Notti senza luna",
        theme: Theme::Meadow,
        length: PathLength::Long,
        difficulty: Difficulty::Hard,
        seed: 114,
        waves: 20,
        lives: 14,
        rule: Rule::NoMagic,
    },
    Mission {
        name: "Dune senza fine",
        theme: Theme::Desert,
        length: PathLength::Long,
        difficulty: Difficulty::Hard,
        seed: 115,
        waves: 28,
        lives: 14,
        rule: Rule::ThreeKinds,
    },
    Mission {
        name: "Ghiaccio sottile",
        theme: Theme::Snow,
        length: PathLength::Medium,
        difficulty: Difficulty::Hard,
        seed: 116,
        waves: 26,
        lives: 14,
        rule: Rule::NoMagic,
    },
    Mission {
        name: "Fornace antica",
        theme: Theme::Volcano,
        length: PathLength::Long,
        difficulty: Difficulty::Normal,
        seed: 117,
        waves: 28,
        lives: 16,
        rule: Rule::NoMagic,
    },
    Mission {
        name: "L'ultima difesa",
        theme: Theme::Volcano,
        length: PathLength::Long,
        difficulty: Difficulty::Hard,
        seed: 118,
        waves: 30,
        lives: 10,
        rule: Rule::Standard,
    },
];

pub fn unlocked(records: &Records, index: usize) -> bool {
    index == 0
        || records
            .tower_campaign_stars
            .get(index - 1)
            .copied()
            .unwrap_or(0)
            > 0
}

pub fn stars_for(sim: &Sim) -> u8 {
    if sim.outcome != super::sim::Outcome::Won {
        return 0;
    }
    let start = sim.config.lives.max(1);
    if sim.lives >= start {
        3
    } else if sim.lives * 2 >= start {
        2
    } else {
        1
    }
}

pub fn medal(stars: u8) -> &'static str {
    match stars {
        3 => "Oro",
        2 => "Argento",
        1 => "Bronzo",
        _ => "—",
    }
}

pub fn start(index: usize) -> Option<Sim> {
    let mission = *MISSIONS.get(index)?;
    let config = GameConfig {
        waves_to_win: mission.waves.min(WAVES.max(mission.waves)),
        lives: mission.lives,
        map_theme: mission.theme as u8 + 1,
        ..Default::default()
    };
    let mut sim = Sim::with_options(
        mission.seed,
        mission.theme,
        mission.length,
        mission.difficulty,
        config,
    );
    match mission.rule {
        Rule::Standard => {}
        Rule::NoMagic => sim.allow_magic = false,
        Rule::ThreeKinds => sim.max_tower_kinds = 3,
    }
    Some(sim)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::td::sim::Outcome;

    #[test]
    fn campaign_has_eighteen_progressive_missions_and_rules() {
        assert_eq!(MISSIONS.len(), 18);
        let mut records = Records::default();
        assert!(unlocked(&records, 0));
        assert!(!unlocked(&records, 1));
        assert!(records.campaign_star(0, 2));
        assert!(unlocked(&records, 1));
        assert!(!records.campaign_star(0, 1), "le stelle non scendono");
        assert!(records.campaign_star(0, 3));

        for (i, mission) in MISSIONS.iter().enumerate() {
            let sim = start(i).expect("missione");
            assert_eq!(sim.map.theme, mission.theme);
            assert_eq!(sim.map.seed, mission.seed);
            assert_eq!(sim.config.waves_to_win, mission.waves);
            assert_eq!(sim.config.lives, mission.lives);
            match mission.rule {
                Rule::NoMagic => assert!(!sim.allow_magic),
                Rule::ThreeKinds => assert_eq!(sim.max_tower_kinds, 3),
                Rule::Standard => assert!(sim.allow_magic && sim.max_tower_kinds == 8),
            }
        }
    }

    #[test]
    fn stars_depend_on_remaining_lives() {
        let mut sim = start(0).unwrap();
        assert_eq!(stars_for(&sim), 0);
        sim.outcome = Outcome::Won;
        sim.lives = sim.config.lives;
        assert_eq!(stars_for(&sim), 3);
        sim.lives = sim.config.lives / 2;
        assert_eq!(stars_for(&sim), 2);
        sim.lives = 1;
        assert_eq!(stars_for(&sim), 1);
        assert_eq!(medal(3), "Oro");
        assert_eq!(medal(0), "—");
    }
}
