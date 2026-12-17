//! Scoperta delle attività di progetto (port di
//! `BuildManager.discover_tasks`): Makefile, script npm, taskipy,
//! comandi Cargo fissi, Go (go.mod), TypeScript (tsconfig.json), CMake,
//! Docker e justfile nella directory del progetto.

use std::fs;
use std::path::Path;

/// Un'attività eseguibile scoperta in un progetto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectTask {
    pub name: String,
    pub cmd: String,
    pub source: &'static str,
}

fn target_of(line: &str) -> Option<String> {
    let mut chars = line.chars().peekable();
    let mut name = String::new();
    while let Some(ch) = chars.peek() {
        if ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '-' {
            name.push(*ch);
            chars.next();
        } else {
            break;
        }
    }
    if name.is_empty() {
        return None;
    }
    let rest: String = chars.collect();
    if rest.trim_start().starts_with(':') {
        Some(name)
    } else {
        None
    }
}

fn targets_in_file(path: &Path) -> Vec<String> {
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    content
        .lines()
        .filter_map(target_of)
        .filter(|target| !matches!(target.as_str(), "all" | "PHONY" | ".PHONY"))
        .collect()
}

/// Scopre le attività nella directory `directory`, nell'ordine
/// upstream: Makefile, npm, taskipy, Cargo, Go, TypeScript, CMake,
/// Docker, just.
#[must_use]
pub fn discover_tasks(directory: &Path) -> Vec<ProjectTask> {
    let mut tasks = Vec::new();
    let push = |tasks: &mut Vec<ProjectTask>, name: &str, cmd: &str, source: &'static str| {
        tasks.push(ProjectTask {
            name: name.to_string(),
            cmd: cmd.to_string(),
            source,
        });
    };

    let makefile = ["Makefile", "makefile"]
        .iter()
        .map(|name| directory.join(name))
        .find(|path| path.exists());
    if let Some(makefile) = makefile {
        for target in targets_in_file(&makefile) {
            push(
                &mut tasks,
                &format!("make {target}"),
                &format!("make {target}"),
                "Makefile",
            );
        }
    }

    let package_json = directory.join("package.json");
    if package_json.exists()
        && let Ok(content) = fs::read_to_string(&package_json)
        && let Ok(value) = serde_json::from_str::<serde_json::Value>(&content)
        && let Some(scripts) = value.get("scripts").and_then(|s| s.as_object())
    {
        for name in scripts.keys() {
            push(
                &mut tasks,
                &format!("npm run {name}"),
                &format!("npm run {name}"),
                "package.json",
            );
        }
    }

    let pyproject = directory.join("pyproject.toml");
    if pyproject.exists()
        && let Ok(content) = fs::read_to_string(&pyproject)
    {
        let mut in_tasks = false;
        for line in content.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                in_tasks = line == "[tool.taskipy.tasks]";
                continue;
            }
            if in_tasks && let Some((name, command)) = line.split_once('=') {
                let name = name.trim().trim_matches(['"', '\'']);
                let command = command.trim().trim_matches(['"', '\'']);
                if !name.is_empty() && !command.is_empty() {
                    push(&mut tasks, name, command, "pyproject.toml");
                }
            }
        }
    }

    if directory.join("Cargo.toml").exists() {
        for command in [
            "cargo build",
            "cargo run",
            "cargo test",
            "cargo check",
            "cargo fmt",
            "cargo clippy",
            "cargo clean",
        ] {
            push(&mut tasks, command, command, "Cargo.toml");
        }
    }

    if directory.join("go.mod").exists() {
        for command in [
            "go build ./...",
            "go run .",
            "go test ./...",
            "go vet ./...",
            "gofmt -w .",
        ] {
            push(&mut tasks, command, command, "go.mod");
        }
    }

    if directory.join("tsconfig.json").exists() {
        for command in ["tsc --noEmit", "tsc --watch"] {
            push(&mut tasks, command, command, "tsconfig.json");
        }
    }

    if directory.join("CMakeLists.txt").exists() {
        push(
            &mut tasks,
            "cmake: configure",
            "cmake -S . -B build -DCMAKE_EXPORT_COMPILE_COMMANDS=ON",
            "CMake",
        );
        push(
            &mut tasks,
            "cmake --build build",
            "cmake --build build",
            "CMake",
        );
    }

    let compose = ["docker-compose.yml", "docker-compose.yaml"]
        .iter()
        .map(|name| directory.join(name))
        .find(|path| path.exists());
    if compose.is_some() {
        for command in [
            "docker compose up",
            "docker compose up -d",
            "docker compose down",
            "docker compose build",
            "docker compose restart",
        ] {
            push(&mut tasks, command, command, "Docker");
        }
    }

    if directory.join("Dockerfile").exists() {
        push(
            &mut tasks,
            "docker build -t app .",
            "docker build -t app .",
            "Docker",
        );
    }

    let justfile = ["justfile", ".justfile"]
        .iter()
        .map(|name| directory.join(name))
        .find(|path| path.exists());
    if let Some(justfile) = justfile {
        for target in targets_in_file(&justfile) {
            push(
                &mut tasks,
                &format!("just {target}"),
                &format!("just {target}"),
                "justfile",
            );
        }
    }

    tasks
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("oxipad-tasks-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn discovers_make_npm_cargo_and_taskipy() {
        let dir = temp("mixed");
        fs::write(
            dir.join("Makefile"),
            "all:\n\techo all\nbuild:\n\tcargo build\n",
        )
        .unwrap();
        fs::write(
            dir.join("package.json"),
            r#"{"scripts": {"dev": "vite", "test": "vitest"}}"#,
        )
        .unwrap();
        fs::write(dir.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        fs::write(dir.join("go.mod"), "module example.com/x\n").unwrap();
        fs::write(dir.join("tsconfig.json"), "{}\n").unwrap();
        fs::write(
            dir.join("pyproject.toml"),
            "[tool.taskipy.tasks]\nlint = \"ruff check .\"\n[build-system]\nfoo = \"ignore\"\n",
        )
        .unwrap();
        let tasks = discover_tasks(&dir);
        let names: Vec<&str> = tasks.iter().map(|task| task.name.as_str()).collect();
        assert!(names.contains(&"make build"), "{names:?}");
        assert!(!names.contains(&"make all"), "{names:?}");
        assert!(names.contains(&"npm run dev"), "{names:?}");
        assert!(names.contains(&"cargo test"), "{names:?}");
        assert!(names.contains(&"go test ./..."), "{names:?}");
        assert!(names.contains(&"tsc --noEmit"), "{names:?}");
        assert!(names.contains(&"lint"), "{names:?}");
        assert!(!names.contains(&"foo"), "{names:?}");
        let lint = tasks.iter().find(|task| task.name == "lint").unwrap();
        assert_eq!(lint.cmd, "ruff check .");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn empty_directory_has_no_tasks() {
        let dir = temp("empty");
        assert!(discover_tasks(&dir).is_empty());
        fs::remove_dir_all(dir).unwrap();
    }
}
