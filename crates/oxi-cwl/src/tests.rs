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

mod prop_tests {
    use super::*;
    use proptest::prelude::*;
    use std::collections::HashSet;

    fn bounded_chars(max: usize) -> impl Strategy<Value = String> {
        proptest::collection::vec(any::<char>(), 0..=max)
            .prop_map(|chars| chars.into_iter().collect())
    }

    fn word<F>(min: usize, max: usize, alphabet: F) -> impl Strategy<Value = String>
    where
        F: Strategy<Value = char>,
    {
        proptest::collection::vec(alphabet, min..=max).prop_map(|chars| chars.into_iter().collect())
    }

    fn letters(min: usize, max: usize) -> impl Strategy<Value = String> {
        word(
            min,
            max,
            (0u8..52).prop_map(|i| {
                if i < 26 {
                    char::from(b'a' + i)
                } else {
                    char::from(b'A' + i - 26)
                }
            }),
        )
    }

    fn lower_word(min: usize, max: usize) -> impl Strategy<Value = String> {
        word(min, max, (0u8..26).prop_map(|i| char::from(b'a' + i)))
    }

    fn arg_name() -> impl Strategy<Value = String> {
        word(
            1,
            8,
            (0u8..64).prop_map(|i| match i {
                0..=25 => char::from(b'a' + i),
                26..=51 => char::from(b'A' + i - 26),
                52..=61 => char::from(b'0' + i - 52),
                62 => '_',
                _ => '-',
            }),
        )
    }

    fn assert_package_invariants(package: &CwlPackage) {
        let mut command_names = HashSet::new();
        for command in &package.commands {
            assert!(command.name.starts_with('\\'), "{command:?}");
            assert!(command.name.len() > 1, "{command:?}");
            assert!(command.signature.starts_with(&command.name), "{command:?}");
            assert!(
                command.completion().starts_with(&command.name),
                "{command:?}"
            );
            assert_eq!(command.package, package.name, "{command:?}");
            assert!(command_names.insert(command.name.clone()), "{command:?}");
            for argument in &command.arguments {
                assert!(
                    matches!(
                        (argument.opening, argument.closing),
                        ('{', '}') | ('[', ']') | ('(', ')') | ('<', '>')
                    ),
                    "{argument:?}"
                );
            }
        }

        let mut variant_keys = HashSet::new();
        for (key, group) in &package.variants {
            assert!(key.starts_with('\\') && key.len() > 1, "{key}");
            assert!(variant_keys.insert(key.clone()), "duplicate variant {key}");
            assert!(!group.is_empty(), "empty variant group {key}");
            for command in group {
                assert_eq!(&command.name, key);
                assert!(command.signature.starts_with(&command.name));
            }
        }
        for command in &package.commands {
            assert!(
                package.variants_for(&command.name).is_some(),
                "missing variants for {}",
                command.name
            );
        }

        let mut env_names = HashSet::new();
        for environment in &package.environments {
            assert!(!environment.name.is_empty());
            assert_eq!(environment.package, package.name);
            assert!(env_names.insert(casefold(&environment.name)));
        }

        let unique_includes: HashSet<&String> = package.includes.iter().collect();
        assert_eq!(unique_includes.len(), package.includes.len());
        assert!(package.includes.iter().all(|include| !include.is_empty()));
        let unique_conditional: HashSet<_> = package.conditional_includes.iter().collect();
        assert_eq!(unique_conditional.len(), package.conditional_includes.len());
    }

    fn assert_model_usable(package: &CwlPackage) {
        let model = CwlModel::from_packages(vec![package.clone()], &[]);
        for command in model.commands_for(&[]) {
            assert!(command.name.starts_with('\\') && command.name.len() > 1);
        }
        let _ = model.environments_for(&[]);
        let _ = model.package_names();
        for command in &package.commands {
            let _ = model.command(&command.name);
            let _ = model.option_candidates_for(&command.name, &[&package.name]);
        }
        // A self-include is a cycle resolve_package must not loop on.
        let mut cyclic = package.clone();
        cyclic.includes.push(package.name.clone());
        let _ = CwlModel::from_packages(vec![cyclic], &[]);
    }

    proptest! {
        #[test]
        fn prop_parse_cwl_never_panics_on_arbitrary_text(
            text in bounded_chars(384),
            package in bounded_chars(24),
        ) {
            let parsed = parse_cwl(&text, &package, Some(&package));
            assert_eq!(parsed.name, package.trim());
            assert_package_invariants(&parsed);
            assert_model_usable(&parsed);
        }
    }

    #[derive(Debug, Clone)]
    enum CwlLine {
        Command {
            name: String,
            star: bool,
            args: Vec<(char, char, String)>,
            description: Option<String>,
        },
        Environment {
            name: String,
            description: Option<String>,
        },
        Include(String),
        Description(String),
        Comment(String),
        Keyvals {
            context: String,
            entry: String,
        },
    }

    fn render(line: &CwlLine) -> String {
        match line {
            CwlLine::Command {
                name,
                star,
                args,
                description,
            } => {
                let mut out = format!("\\{name}");
                if *star {
                    out.push('*');
                }
                for (opening, closing, arg) in args {
                    out.push(*opening);
                    out.push_str(arg);
                    out.push(*closing);
                }
                if let Some(description) = description {
                    out.push_str(&format!("#D{{{description}}}"));
                }
                out
            }
            CwlLine::Environment { name, description } => {
                let mut out = format!("\\begin{{{name}}}");
                if let Some(description) = description {
                    out.push_str(&format!("#D{{{description}}}"));
                }
                out
            }
            CwlLine::Include(name) => format!("#include:{name}"),
            CwlLine::Description(text) => format!("# description: {text}"),
            CwlLine::Comment(text) => format!("# {text}"),
            CwlLine::Keyvals { context, entry } => {
                format!("#keyvals:\\{context}\n{entry}\n#endkeyvals")
            }
        }
    }

    fn command_line() -> impl Strategy<Value = CwlLine> {
        let name =
            letters(1, 8).prop_filter("not begin/end", |name| name != "begin" && name != "end");
        let args = proptest::collection::vec(
            (
                prop_oneof![
                    Just(('{', '}')),
                    Just(('[', ']')),
                    Just(('(', ')')),
                    Just(('<', '>')),
                ],
                arg_name(),
            )
                .prop_map(|((opening, closing), name)| (opening, closing, name)),
            0..=3,
        );
        (
            name,
            any::<bool>(),
            args,
            proptest::option::of(lower_word(1, 10)),
        )
            .prop_map(|(name, star, args, description)| CwlLine::Command {
                name,
                star,
                args,
                description,
            })
    }

    fn cwl_line() -> impl Strategy<Value = CwlLine> {
        prop_oneof![
            command_line().boxed(),
            (lower_word(1, 10), proptest::option::of(lower_word(1, 10)))
                .prop_map(|(name, description)| CwlLine::Environment { name, description })
                .boxed(),
            lower_word(1, 10).prop_map(CwlLine::Include).boxed(),
            lower_word(1, 10).prop_map(CwlLine::Description).boxed(),
            lower_word(1, 10).prop_map(CwlLine::Comment).boxed(),
            (
                letters(1, 8)
                    .prop_filter("not begin/end", |name| { name != "begin" && name != "end" }),
                lower_word(1, 10)
            )
                .prop_map(|(context, entry)| CwlLine::Keyvals { context, entry })
                .boxed(),
        ]
    }

    proptest! {
        #[test]
        fn prop_structured_cwl_lines_round_trip(
            lines in proptest::collection::vec(cwl_line(), 0..=8),
        ) {
            let text = lines.iter().map(render).collect::<Vec<_>>().join("\n");
            let package = parse_cwl(&text, "prop", None);
            assert_package_invariants(&package);
            assert_model_usable(&package);

            for line in &lines {
                match line {
                    CwlLine::Command { name, star, args, description } => {
                        let mut signature = format!("\\{name}");
                        if *star {
                            signature.push('*');
                        }
                        for (opening, closing, arg) in args {
                            signature.push(*opening);
                            signature.push_str(arg);
                            signature.push(*closing);
                        }
                        let variants = package
                            .variants_for(&format!("\\{name}"))
                            .expect("generated command must parse");
                        assert!(
                            variants.iter().any(|variant| {
                                variant.signature == signature
                                    && variant.description
                                        == description.as_deref().unwrap_or("")
                            }),
                            "signature {signature} in {variants:?}"
                        );
                    }
                    CwlLine::Environment { name, .. } => {
                        assert!(package.environment(name).is_some(), "env {name}");
                    }
                    CwlLine::Include(name) => {
                        assert!(package.includes.contains(name), "include {name}");
                    }
                    CwlLine::Keyvals { context, entry } => {
                        assert!(
                            package
                                .keyval(&format!("\\{context}"))
                                .is_some_and(|entries| entries.contains(entry)),
                            "keyvals for \\{context}"
                        );
                    }
                    CwlLine::Description(_) | CwlLine::Comment(_) => {}
                }
            }
        }
    }

    #[test]
    fn multibyte_after_comment_marker_does_not_panic() {
        // `rest[..kind.len()]` in parse_package_header must not slice in the
        // middle of a multi-byte char.
        for text in ["#ééééé package: x\n\\demo\n", "%éééééééé\n\\demo\n"] {
            let package = parse_cwl(text, "demo", None);
            assert!(package.command("\\demo").is_some(), "{text:?}");
        }
    }
}
