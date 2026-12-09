//! Command/environment classification tables, shared by the LaTeX lexer and
//! parser (single source of truth).
//!
//! The data comes from `core/latex_commands.py` (single source of truth) via
//! `tools/oracle/gen_command_tables.py`.  It is embedded as text and parsed
//! once; the build has no dependency on Python, so cross-compilation works.

use std::sync::OnceLock;

const COMMANDS_TXT: &str = include_str!("../data/latex_commands.txt");

/// Sorted name lists, one per table.  Sorted slices give `O(log n)` lookups
/// with no hashing cost on the hot path.
pub struct CommandTables {
    structure: Vec<&'static str>,
    reference: Vec<&'static str>,
    math_envs: Vec<&'static str>,
    verbatim_envs: Vec<&'static str>,
}

impl CommandTables {
    fn parse(source: &'static str) -> Self {
        let mut tables = CommandTables {
            structure: Vec::new(),
            reference: Vec::new(),
            math_envs: Vec::new(),
            verbatim_envs: Vec::new(),
        };
        let mut current: Option<&mut Vec<&'static str>> = None;
        for line in source.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                current = Some(match name {
                    "structure" => &mut tables.structure,
                    "reference" => &mut tables.reference,
                    "math" => &mut tables.math_envs,
                    "verbatim" => &mut tables.verbatim_envs,
                    other => panic!("unknown table section: {other}"),
                });
            } else if let Some(table) = current.as_mut() {
                table.push(line);
            }
        }
        for table in [
            &mut tables.structure,
            &mut tables.reference,
            &mut tables.math_envs,
            &mut tables.verbatim_envs,
        ] {
            table.sort_unstable();
            table.dedup();
        }
        tables
    }

    /// Classification tables, initialized on first use.
    pub fn get() -> &'static CommandTables {
        static TABLES: OnceLock<CommandTables> = OnceLock::new();
        TABLES.get_or_init(|| CommandTables::parse(COMMANDS_TXT))
    }

    pub fn is_structure(&self, name: &str) -> bool {
        self.structure.binary_search(&name).is_ok()
    }

    pub fn is_reference(&self, name: &str) -> bool {
        self.reference.binary_search(&name).is_ok()
    }

    pub fn is_math_env(&self, name: &str) -> bool {
        self.math_envs.binary_search(&name).is_ok()
    }

    pub fn is_verbatim_env(&self, name: &str) -> bool {
        self.verbatim_envs.binary_search(&name).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_loaded_and_sorted() {
        let t = CommandTables::get();
        assert!(t.is_structure("begin"));
        assert!(t.is_structure("section"));
        assert!(t.is_reference("cite"));
        assert!(t.is_math_env("equation"));
        assert!(t.is_verbatim_env("verbatim"));
        assert!(!t.is_structure("cite"));
        assert!(!t.is_math_env("verbatim"));
        assert!(!t.is_reference("begin"));
    }
}
