//! Behavioural ports of the pure cases in `tests/test_cwl.py`, plus a corpus
//! check against the bundled `editor/cwl/*.cwl` files.

use super::*;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

fn parse(text: &str, package: &str) -> CwlPackage {
    parse_cwl(text, package, None)
}

fn model_of(package: &CwlPackage) -> CwlModel {
    CwlModel {
        packages: vec![package.clone()],
        commands: package.commands.clone(),
        ..CwlModel::default()
    }
}

fn command_names(commands: &[CwlCommand]) -> Vec<&str> {
    commands
        .iter()
        .map(|command| command.name.as_str())
        .collect()
}

fn environment_names(environments: &[CwlEnvironment]) -> Vec<&str> {
    environments
        .iter()
        .map(|environment| environment.name.as_str())
        .collect()
}

#[test]
fn parser_reads_commands_arguments_descriptions_and_environments() {
    let package = parse(
        "# package: Demo package\n\
         \\demo[option]{input}#D{Run the demo}\n\
         \\begin{demoenv}#D{Demo environment}\n",
        "demo",
    );

    assert_eq!(package.description, "Demo package");
    let command = package.command("\\demo").expect("command parsed");
    assert_eq!(command.signature, "\\demo[option]{input}");
    let arguments: Vec<(&str, bool)> = command
        .arguments
        .iter()
        .map(|argument| (argument.name.as_str(), argument.optional))
        .collect();
    assert_eq!(arguments, vec![("option", true), ("input", false)]);
    assert_eq!(command.completion(), "\\demo[]{}");
    assert!(command.as_api_term().contains("Run the demo"));
    assert_eq!(
        package
            .environment("demoenv")
            .map(|environment| environment.name.as_str()),
        Some("demoenv")
    );
}

#[test]
fn optional_arguments_expose_key_value_hints() {
    let package = parse("\\custom[width][mode]{value}", "custom");
    let model = model_of(&package);

    assert_eq!(
        model.option_candidates_for("\\custom", &["custom"]),
        vec!["mode=", "width="]
    );
}

#[test]
fn package_queries_support_manually_constructed_models() {
    let package = parse("\\custom{value}\n\\begin{customenv}\n", "custom");

    let command_model = CwlModel {
        commands: package.commands.clone(),
        ..CwlModel::default()
    };
    assert_eq!(
        command_names(&command_model.commands_for(&["custom"])),
        vec!["\\custom"]
    );

    let environment_model = CwlModel {
        environments: package.environments.clone(),
        ..CwlModel::default()
    };
    assert_eq!(
        environment_names(&environment_model.environments_for(&["custom"])),
        vec!["customenv"]
    );
}

#[test]
fn keyvals_blocks_expose_flags_values_and_typed_options() {
    let package = parse(
        "#keyvals:\\rotatebox\n\
         origin=\n\
         units=%<number%>\n\
         direction#left,right\n\
         draft\n\
         #endkeyvals\n\
         \\rotatebox[options]{angle}{content}",
        "graphicx",
    );
    let model = model_of(&package);

    assert_eq!(
        model.option_candidates_for("\\rotatebox", &["graphicx"]),
        vec![
            "direction=left",
            "direction=right",
            "draft",
            "origin=",
            "units="
        ]
    );
}

#[test]
fn metadata_and_non_brace_arguments_are_parsed() {
    let package = parse(
        "\\sqrt{arg}#m\n\
         \\line(xslope,yslope){length}#*/picture\n\
         \\alt<overlay spec>{a}{b}\n\
         \\tag_attr_new:nn {%<name%>} {%<content%>}#/%expl3\n\
         \\verb{verbatimSymbol}#S\n",
        "demo",
    );

    assert_eq!(
        package
            .command("\\sqrt")
            .map(|command| command.signature.as_str()),
        Some("\\sqrt{arg}")
    );
    let line = package.command("\\line").expect("line parsed");
    let arguments: Vec<(&str, bool)> = line
        .arguments
        .iter()
        .map(|argument| (argument.name.as_str(), argument.optional))
        .collect();
    assert_eq!(arguments, vec![("xslope,yslope", false), ("length", false)]);
    assert_eq!(line.completion(), "\\line(){}");
    assert_eq!(
        package.command("\\alt").map(CwlCommand::completion),
        Some("\\alt<>{}{}".to_string())
    );
    assert!(package.command("\\tag_attr_new:nn").is_some());
    assert!(package.command("\\verb").is_none());
}

#[test]
fn argument_count_metadata_creates_empty_arguments() {
    let package = parse("\\cmd#N{2}\n", "demo");
    let command = package.command("\\cmd").expect("command parsed");
    assert_eq!(command.arguments.len(), 2);
    assert!(
        command
            .arguments
            .iter()
            .all(|argument| argument.name.is_empty())
    );
    assert_eq!(command.completion(), "\\cmd{}{}");
}

#[test]
fn keyval_enumerations_and_context_selectors_are_preserved() {
    let package = parse(
        "#keyvals:\\foo#o1,\\foo#o2\n\
         backend=#bibtex,biber\n\
         draft\n\
         #endkeyvals\n",
        "demo",
    );
    let model = CwlModel {
        packages: vec![package.clone()],
        ..CwlModel::default()
    };

    assert_eq!(
        model.option_candidates_for("\\foo", &["demo"]),
        vec!["backend=biber", "backend=bibtex", "draft"]
    );
    assert!(package.keyval("\\foo#o1").is_some());
    assert!(package.keyval("\\foo#o2").is_some());
}

#[test]
fn keyvals_header_ignores_metadata_and_supports_multiple_contexts() {
    let package = parse(
        "#keyvals:\\foo,\\bar#c\n\
         mode#fast,slow\n\
         #endkeyvals\n",
        "demo",
    );
    let model = CwlModel {
        packages: vec![package.clone()],
        ..CwlModel::default()
    };
    assert_eq!(
        model.option_candidates_for("\\foo", &["demo"]),
        vec!["mode=fast", "mode=slow"]
    );
    assert_eq!(
        model.option_candidates_for("\\bar", &["demo"]),
        vec!["mode=fast", "mode=slow"]
    );

    let package = parse(
        "#keyvals:\\usepackage/demo#c\n\
         draft\n\
         #endkeyvals\n",
        "demo",
    );
    let model = CwlModel {
        packages: vec![package],
        ..CwlModel::default()
    };
    assert_eq!(
        model.option_candidates_for("\\usepackage", &["demo"]),
        vec!["draft"]
    );
}

#[test]
fn description_header_wins_over_package_header() {
    let package = parse(
        "# package: demo\n# description: Useful description\n\\demo\n",
        "demo",
    );
    assert_eq!(package.description, "Useful description");
}

#[test]
fn environment_with_options_keeps_the_environment_name() {
    let package = parse(
        "\\begin{frame}[fragile]{title}#D{A slide}\n\
         \\begin{column}{width}#D{A column}\n",
        "demo",
    );
    let names: HashSet<&str> = package
        .environments
        .iter()
        .map(|environment| environment.name.as_str())
        .collect();
    assert_eq!(names, HashSet::from(["frame", "column"]));
}

#[test]
fn directory_precedence_is_deterministic_and_package_scoped() {
    let built_in = parse_cwl("\\demo{old}", "demo", Some("/root/built-in/demo.cwl"));
    let user = parse_cwl("\\demo{user}", "demo", Some("/root/user/demo.cwl"));
    let project = parse_cwl("\\demo{project}", "demo", Some("/root/project/demo.cwl"));

    let model = CwlModel::from_packages(vec![built_in, user, project], &[]);

    assert_eq!(
        model
            .command("\\demo")
            .map(|command| command.signature.as_str()),
        Some("\\demo{project}")
    );
    assert_eq!(
        model
            .package("demo")
            .and_then(|package| package.source.as_deref()),
        Some("/root/project/demo.cwl")
    );
}

#[test]
fn includes_merge_entries_into_the_including_package() {
    let base = parse(
        "#keyvals:\\derivedcommand\n\
         baseflag\n\
         #endkeyvals\n\
         \\basecommand{value}\n\
         \\begin{baseenvironment}\n",
        "base",
    );
    let derived = parse(
        "#include:base\n\
         \\derivedcommand[customoption]{value}\n\
         \\basecommand{local-value}\n",
        "derived",
    );

    let model = CwlModel::from_packages(vec![base, derived], &[]);

    assert_eq!(
        model
            .package("derived")
            .map(|package| package.includes.clone()),
        Some(vec!["base".to_string()])
    );
    let commands: HashMap<String, CwlCommand> = model
        .commands_for(&["derived"])
        .into_iter()
        .map(|command| (command.name.clone(), command))
        .collect();
    assert_eq!(
        commands["\\basecommand"].signature,
        "\\basecommand{local-value}"
    );
    assert_eq!(commands["\\derivedcommand"].package, "derived");
    assert_eq!(
        environment_names(&model.environments_for(&["derived"])),
        vec!["baseenvironment"]
    );
    assert_eq!(
        model.option_candidates_for("\\derivedcommand", &["derived"]),
        vec!["baseflag", "customoption="]
    );
}

#[test]
fn included_keyvals_are_merged_on_collision() {
    let first = parse("#keyvals:\\command\nfirst\n#endkeyvals\n", "first");
    let second = parse("#keyvals:\\command\nsecond\n#endkeyvals\n", "second");
    let derived = parse("#include:first\n#include:second\n", "derived");

    let model = CwlModel::from_packages(vec![first, second, derived], &[]);

    assert_eq!(
        model.option_candidates_for("\\command", &["derived"]),
        vec!["first", "second"]
    );
}

#[test]
fn conditional_includes_follow_package_options() {
    let skins = parse("\\skincommand\n", "skins");
    let plain = parse("\\plaincommand\n", "plain");
    let tcolorbox = parse(
        "#ifOption:skins\n\
         #include:skins\n\
         #else\n\
         #include:plain\n\
         #endif\n\
         \\boxcommand\n",
        "tcolorbox",
    );

    let without_option =
        CwlModel::from_packages(vec![skins.clone(), plain.clone(), tcolorbox.clone()], &[]);
    let with_option =
        CwlModel::from_packages(vec![skins, plain, tcolorbox], &[("tcolorbox", &["skins"])]);

    let without_names: HashSet<String> = without_option
        .commands_for(&["tcolorbox"])
        .into_iter()
        .map(|command| command.name)
        .collect();
    assert!(!without_names.contains("\\skincommand"));
    assert!(without_names.contains("\\plaincommand"));

    let with_names: HashSet<String> = with_option
        .commands_for(&["tcolorbox"])
        .into_iter()
        .map(|command| command.name)
        .collect();
    assert!(with_names.contains("\\skincommand"));
}

#[test]
fn include_cycles_are_ignored_without_recursing_forever() {
    let first = parse("#include:second\n\\firstcommand\n", "first");
    let second = parse("#include:first\n\\secondcommand\n", "second");

    let model = CwlModel::from_packages(vec![first, second], &[]);

    let expected: HashSet<String> =
        HashSet::from(["\\firstcommand".to_string(), "\\secondcommand".to_string()]);
    for package in ["first", "second"] {
        let names: HashSet<String> = model
            .commands_for(&[package])
            .into_iter()
            .map(|command| command.name)
            .collect();
        assert_eq!(names, expected, "package {package}");
    }
}

#[test]
fn malformed_packages_are_skipped_without_losing_lower_precedence_data() {
    let lower = parse("\\demo{input}", "demo");
    let higher = parse("not a command\n{broken", "other");

    let model = CwlModel::from_packages(vec![lower, higher], &[]);

    assert_eq!(
        model
            .command("\\demo")
            .map(|command| command.signature.as_str()),
        Some("\\demo{input}")
    );
    assert!(model.package("other").is_none());
}

#[test]
fn split_lines_matches_python_boundaries() {
    assert_eq!(split_lines(""), Vec::<&str>::new());
    assert_eq!(split_lines("a\n"), vec!["a"]);
    assert_eq!(split_lines("a\r\nb"), vec!["a", "b"]);
    assert_eq!(split_lines("a\n\n"), vec!["a", ""]);
    assert_eq!(split_lines("a\u{2028}b\u{85}c"), vec!["a", "b", "c"]);
}

fn corpus_files() -> Vec<PathBuf> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/cwl");
    let mut files: Vec<PathBuf> = fs::read_dir(directory)
        .expect("bundled cwl directory")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("cwl"))
        })
        .collect();
    files.sort_by_key(|path| {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        (casefold(&name), name)
    });
    files
}

fn corpus_model() -> CwlModel {
    let packages = corpus_files()
        .into_iter()
        .map(|path| {
            let text = fs::read_to_string(&path).expect("read cwl file");
            let stem = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default();
            parse_cwl(&text, &stem, path.to_str())
        })
        .collect();
    CwlModel::from_packages(packages, &[])
}

#[test]
fn bundled_cwl_files_expose_common_packages() {
    let model = corpus_model();

    let expected = [
        "amsmath",
        "amssymb",
        "amsthm",
        "mathtools",
        "graphicx",
        "hyperref",
        "booktabs",
        "tabularray",
        "siunitx",
        "tikz",
        "pgfplots",
        "biblatex",
        "natbib",
        "cleveref",
        "enumitem",
        "geometry",
        "xcolor",
        "listings",
        "minted",
        "tcolorbox",
        "beamer",
        "fontspec",
        "microtype",
        "csquotes",
        "subcaption",
        "multirow",
        "longtable",
        "algorithm2e",
        "algpseudocode",
        "glossaries",
        "fancyhdr",
        "titlesec",
        "caption",
        "float",
        "setspace",
        "ulem",
        "todonotes",
        "pdfpages",
        "babel",
        "multicoltab",
        "multicol",
        "tabularx",
        "array",
        "tikz-cd",
        "mhchem",
        "physics",
        "imakeidx",
        "etoolbox",
        "xparse",
        "soul",
        "wrapfig",
        "rotating",
        "placeins",
        "appendix",
        "varioref",
        "fancyvrb",
        "tocloft",
        "bm",
        "textcomp",
        "makecell",
        "tasks",
        "unicode-math",
        "polyglossia",
        "fontenc",
        "inputenc",
        "forest",
        "colortbl",
        "hhline",
        "xltabular",
        "threeparttable",
        "pdflscape",
        "paralist",
    ];
    let names: HashSet<&str> = model.package_names().into_iter().collect();
    for package in expected {
        assert!(names.contains(package), "missing package {package}");
    }
    assert!(
        model.commands.len() > 680,
        "commands: {}",
        model.commands.len()
    );
    assert!(
        model.environments.len() > 105,
        "environments: {}",
        model.environments.len()
    );

    let booktabs: HashSet<String> = model
        .commands_for(&["booktabs"])
        .into_iter()
        .map(|command| command.name)
        .collect();
    assert!(booktabs.contains("\\toprule"));

    let tabularray: HashSet<String> = model
        .environments_for(&["tabularray"])
        .into_iter()
        .map(|environment| environment.name)
        .collect();
    assert!(tabularray.contains("tblr"));
    assert!(tabularray.contains("longtblr"));

    let multicoltab: HashSet<String> = model
        .environments_for(&["multicoltab"])
        .into_iter()
        .map(|environment| environment.name)
        .collect();
    assert!(multicoltab.contains("multicoltab"));

    let multicoltab_commands: HashSet<String> = model
        .commands_for(&["multicoltab"])
        .into_iter()
        .map(|command| command.name)
        .collect();
    for expected in ["\\mchead", "\\mcheadrepeat", "\\multicoltabbreak"] {
        assert!(
            multicoltab_commands.contains(expected),
            "missing {expected}"
        );
    }

    let options = model.option_candidates_for("\\begin{multicoltab}", &["multicoltab"]);
    assert!(options.contains(&"width=".to_string()));
    assert!(options.contains(&"natural-widths=global".to_string()));
}

#[test]
fn bundled_graphicx_keyvals_reach_option_completion() {
    let model = corpus_model();
    assert_eq!(
        model.option_candidates_for("\\rotatebox", &["graphicx"]),
        vec!["origin=", "units="]
    );
}
