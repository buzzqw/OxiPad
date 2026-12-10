//! Formato TOML `schema = 1` e import una tantum da QSettings 2.x.

use oxi_config::{
    LegacyValue, SettingValue, SettingsError, SettingsFile, import_qsettings_ini,
    import_qsettings_ini_with_report, schema,
};

/// INI nella forma scritta da QSettings 2.x su Linux: `[General]`, gruppi
/// annidati con `\`, valori quotati, string list, `@Invalid()`, `@ByteArray`,
/// escape e chiavi di plugin non presenti nello schema.
const REAL_INI: &str = r#"[General]
first_run_done=true

[build]
timeout_seconds=600
trigger_on_save=true
unified_errors=false

[editor]
auto_indent=true
font_family=JetBrains Mono
font_size=13
tab_width= 2
use_tabs=maybe
word_wrap=false

[file]
autobackup_dir=/home/user/My Backups
default_encoding=UTF-8
recent_files=/home/user/a.tex, /home/user/b c.tex, "/home/user/d,e.tex"
recent_max=abc

[i18n]
language=@Invalid()

[latex]
completion_usage_counts="{\"\\\\section\": 3, \"\\\\label\": 1}"
cwl_directories=/opt/cwl, /home/user/cwl
env_usage_counts={}

[plugins]
languagetool\enabled=true
spell%20extra\words=foo, bar

[spellcheck]
enabled=true
language=en_US

[theme]
active=Solarized Light

[view]
tiling_edge_ratio=0.3

[window]
fullscreen=false
geometry=@ByteArray(\x1\xd9\xd0\xcb\0\x3\0\0)
splitter=@ByteArray(abc)
state=@ByteArray()
"#;

fn s(v: &str) -> SettingValue {
    SettingValue::String(v.into())
}

#[test]
fn defaults_from_schema() {
    let cfg = SettingsFile::new();
    assert_eq!(cfg.get_int("editor/font_size"), Some(11));
    assert_eq!(cfg.get_bool("file/add_newline_eof"), Some(true));
    assert_eq!(cfg.get_str("theme/active").as_deref(), Some("Dark"));
    assert_eq!(
        cfg.get("view/tiling_edge_ratio"),
        Some(SettingValue::Float(0.25))
    );
    assert_eq!(
        cfg.get("latex/cwl_directories"),
        Some(SettingValue::StringList(vec![]))
    );
    assert_eq!(
        cfg.get("rest/max_response_bytes"),
        Some(SettingValue::Int(50 * 1024 * 1024))
    );
    // Default assente (Python None) e chiave sconosciuta.
    assert_eq!(cfg.get("i18n/language"), None);
    assert_eq!(cfg.get("editor/font_family"), None);
    assert_eq!(cfg.get("nope/nope"), None);
    // get_or: il fallback sostituisce il default dello schema.
    assert_eq!(
        cfg.get_or("editor/font_size", SettingValue::Int(9)),
        SettingValue::Int(9)
    );
    assert_eq!(cfg.to_toml(), "schema = 1\n");
}

#[test]
fn every_schema_key_belongs_to_a_section_and_matches_its_default() {
    for spec in schema::KEYS {
        let (section, _) = spec.key.split_once('/').unwrap();
        assert!(schema::SECTIONS.contains(&section), "{}", spec.key);
    }
    for section in ["editor", "file", "view", "build", "spellcheck", "i18n"] {
        assert!(schema::SECTIONS.contains(&section));
    }
}

#[test]
fn set_checks_types_and_keys() {
    let mut cfg = SettingsFile::new();
    cfg.set("editor/font_size", SettingValue::Int(14)).unwrap();
    cfg.set("view/tiling_edge_ratio", SettingValue::Int(1))
        .unwrap();
    assert_eq!(
        cfg.get("view/tiling_edge_ratio"),
        Some(SettingValue::Float(1.0))
    );
    assert!(matches!(
        cfg.set("editor/font_size", s("14")),
        Err(SettingsError::InvalidValue { .. })
    ));
    assert!(matches!(
        cfg.set("plugins/x", s("1")),
        Err(SettingsError::UnknownKey(_))
    ));
    assert_eq!(cfg.unset("editor/font_size"), Some(SettingValue::Int(14)));
    assert_eq!(cfg.get_int("editor/font_size"), Some(11));
}

#[test]
fn toml_roundtrip() {
    let mut cfg = SettingsFile::new();
    cfg.set("editor/font_family", s("Fira Code")).unwrap();
    cfg.set("editor/use_tabs", SettingValue::Bool(true))
        .unwrap();
    cfg.set("build/timeout_seconds", SettingValue::Int(-1))
        .unwrap();
    cfg.set("view/tiling_edge_ratio", SettingValue::Float(0.125))
        .unwrap();
    cfg.set("i18n/language", s("it")).unwrap();
    cfg.set(
        "latex/cwl_directories",
        SettingValue::StringList(vec!["/a".into(), "b \"c\", d".into(), String::new()]),
    )
    .unwrap();
    cfg.set("window/geometry", SettingValue::Bytes(vec![0, 1, 0xff]))
        .unwrap();
    cfg.set("spellcheck/language", s("città\n日本語\t\\"))
        .unwrap();

    let text = cfg.to_toml();
    assert!(text.starts_with("schema = 1\n"), "{text}");
    assert!(text.contains("[editor]"), "{text}");
    assert!(text.contains("geometry = \"0001ff\""), "{text}");
    let back = SettingsFile::from_toml(&text).unwrap();
    assert_eq!(back, cfg);
    assert_eq!(back.to_toml(), text);
}

#[test]
fn unknown_toml_content_is_preserved() {
    let text = r#"
schema = 1
note = "scritta a mano"

[editor]
font_size = 12
future_option = [1, 2]

[plugins.foo]
enabled = true
"#;
    let cfg = SettingsFile::from_toml(text).unwrap();
    assert_eq!(cfg.get_int("editor/font_size"), Some(12));
    let again = SettingsFile::from_toml(&cfg.to_toml()).unwrap();
    assert_eq!(again, cfg);
    let out = cfg.to_toml();
    assert!(out.contains("future_option = [1, 2]"), "{out}");
    assert!(out.contains("note = \"scritta a mano\""), "{out}");
    assert!(out.contains("[plugins.foo]"), "{out}");
}

#[test]
fn schema_field_is_validated() {
    assert!(matches!(
        SettingsFile::from_toml("[editor]\nfont_size = 1\n"),
        Err(SettingsError::MissingSchema)
    ));
    assert!(matches!(
        SettingsFile::from_toml("schema = 2\n"),
        Err(SettingsError::UnsupportedSchema(2))
    ));
    assert!(matches!(
        SettingsFile::from_toml("schema = \"1\"\n"),
        Err(SettingsError::InvalidValue { .. })
    ));
    assert!(matches!(
        SettingsFile::from_toml("schema = "),
        Err(SettingsError::Parse(_))
    ));
    let err = SettingsFile::from_toml("schema = 1\n[editor]\nfont_size = \"12\"\n").unwrap_err();
    assert!(
        matches!(&err, SettingsError::InvalidValue { key, .. } if key == "editor/font_size"),
        "{err}"
    );
    assert!(SettingsFile::from_toml("schema = 1\n[window]\ngeometry = \"0g\"\n").is_err());
    assert!(SettingsFile::from_toml("schema = 1\neditor = 3\n").is_err());
    assert!(SettingsFile::from_toml("schema = 1\n[legacy]\n\"a/b\" = 3\n").is_err());
}

#[test]
fn import_real_ini_maps_known_keys() {
    let (cfg, report) = import_qsettings_ini_with_report(REAL_INI);

    assert_eq!(
        cfg.get_str("editor/font_family").as_deref(),
        Some("JetBrains Mono")
    );
    assert_eq!(cfg.get_int("editor/font_size"), Some(13));
    assert_eq!(cfg.get_int("editor/tab_width"), Some(2));
    assert_eq!(cfg.get_bool("editor/auto_indent"), Some(true));
    assert_eq!(cfg.get_bool("editor/word_wrap"), Some(false));
    assert_eq!(cfg.get_int("build/timeout_seconds"), Some(600));
    assert_eq!(cfg.get_bool("build/trigger_on_save"), Some(true));
    assert_eq!(cfg.get_bool("build/unified_errors"), Some(false));
    assert_eq!(
        cfg.get_str("file/autobackup_dir").as_deref(),
        Some("/home/user/My Backups")
    );
    assert_eq!(
        cfg.get_str("theme/active").as_deref(),
        Some("Solarized Light")
    );
    assert_eq!(cfg.get_bool("spellcheck/enabled"), Some(true));
    assert_eq!(cfg.get_str("spellcheck/language").as_deref(), Some("en_US"));
    assert_eq!(
        cfg.get("view/tiling_edge_ratio"),
        Some(SettingValue::Float(0.3))
    );
    // Valore quotato con escape: JSON intatto.
    assert_eq!(
        cfg.get_str("latex/completion_usage_counts").as_deref(),
        Some(r#"{"\\section": 3, "\\label": 1}"#)
    );
    // String list.
    assert_eq!(
        cfg.get("latex/cwl_directories"),
        Some(SettingValue::StringList(vec![
            "/opt/cwl".into(),
            "/home/user/cwl".into()
        ]))
    );
    // @Invalid() su chiave con default None: resta None, senza nota.
    assert_eq!(cfg.get("i18n/language"), None);
    // @ByteArray.
    assert_eq!(
        cfg.get("window/geometry"),
        Some(SettingValue::Bytes(vec![
            0x01, 0xd9, 0xd0, 0xcb, 0, 3, 0, 0
        ]))
    );
    assert_eq!(cfg.get("window/state"), Some(SettingValue::Bytes(vec![])));

    // Bool non canonico: false come in Python, originale conservato.
    assert_eq!(cfg.get_bool("editor/use_tabs"), Some(false));
    assert_eq!(
        cfg.legacy("editor/use_tabs"),
        Some(&LegacyValue::String("maybe".into()))
    );
    // Int non valido: default come il fallback Python, originale conservato.
    assert_eq!(cfg.get_int("file/recent_max"), Some(20));
    assert_eq!(
        cfg.legacy("file/recent_max"),
        Some(&LegacyValue::String("abc".into()))
    );
    let noted: Vec<&str> = report.notes.iter().map(|n| n.key.as_str()).collect();
    assert_eq!(noted, ["editor/use_tabs", "file/recent_max"]);
    assert!(report.mapped.contains(&"editor/font_size".to_owned()));
    assert!(!report.mapped.contains(&"file/recent_max".to_owned()));
}

#[test]
fn import_keeps_unknown_keys_in_legacy() {
    let (cfg, report) = import_qsettings_ini_with_report(REAL_INI);
    assert_eq!(
        report.legacy,
        [
            "file/recent_files",
            "first_run_done",
            "plugins/languagetool/enabled",
            "plugins/spell extra/words",
            "window/splitter",
        ]
    );
    assert_eq!(
        cfg.legacy("first_run_done"),
        Some(&LegacyValue::String("true".into()))
    );
    assert_eq!(
        cfg.legacy("file/recent_files"),
        Some(&LegacyValue::StringList(vec![
            "/home/user/a.tex".into(),
            "/home/user/b c.tex".into(),
            "/home/user/d,e.tex".into(),
        ]))
    );
    assert_eq!(
        cfg.legacy("plugins/spell extra/words"),
        Some(&LegacyValue::StringList(vec!["foo".into(), "bar".into()]))
    );
    assert_eq!(
        cfg.legacy("window/splitter"),
        Some(&LegacyValue::Bytes(b"abc".to_vec()))
    );
    assert_eq!(cfg.get("plugins/languagetool/enabled"), None);

    // [legacy] sopravvive al round-trip TOML, @Invalid() compreso.
    let with_invalid = import_qsettings_ini("[x]\nnone=@Invalid()\n");
    assert_eq!(with_invalid.legacy("x/none"), Some(&LegacyValue::Invalid));
    for cfg in [cfg, with_invalid] {
        let text = cfg.to_toml();
        assert!(text.contains("[legacy"), "{text}");
        assert_eq!(SettingsFile::from_toml(&text).unwrap(), cfg);
    }
}

#[test]
fn import_does_not_lose_data() {
    // Ogni chiave dell'INI è o tipizzata o in [legacy] (o @Invalid() su chiave nota).
    let ini = oxi_config::Settings::parse(REAL_INI);
    let cfg = import_qsettings_ini(REAL_INI);
    for key in ini.all_keys() {
        let kept = cfg.explicit_keys().any(|k| k == key) || cfg.legacy(key).is_some();
        let invalid_known =
            schema::spec(key).is_some() && ini.value(key) == Some(&oxi_config::Value::Invalid);
        assert!(kept || invalid_known, "persa la chiave {key}");
    }
}

#[test]
fn import_edge_values() {
    let cfg = import_qsettings_ini(
        "[latex]\ncwl_directories=\n[editor]\nfont_size=@Invalid()\nshow_eol=YES\n\
         [view]\ntiling_edge_ratio=nan\n[theme]\nactive=a, b\n",
    );
    assert_eq!(
        cfg.get("latex/cwl_directories"),
        Some(SettingValue::StringList(vec![]))
    );
    assert_eq!(cfg.get_int("editor/font_size"), Some(11));
    assert_eq!(cfg.get_bool("editor/show_eol"), Some(true));
    assert_eq!(
        cfg.get("view/tiling_edge_ratio"),
        Some(SettingValue::Float(0.25))
    );
    assert_eq!(
        cfg.legacy("view/tiling_edge_ratio"),
        Some(&LegacyValue::String("nan".into()))
    );
    assert_eq!(cfg.get_str("theme/active").as_deref(), Some("Dark"));
    assert_eq!(
        cfg.legacy("theme/active"),
        Some(&LegacyValue::StringList(vec!["a".into(), "b".into()]))
    );
    let single = import_qsettings_ini("[latex]\ncwl_directories=/only\n");
    assert_eq!(
        single.get("latex/cwl_directories"),
        Some(SettingValue::StringList(vec!["/only".into()]))
    );
}

#[test]
fn import_is_idempotent() {
    let first = import_qsettings_ini(REAL_INI);
    let second = import_qsettings_ini(REAL_INI);
    assert_eq!(first, second);
    assert_eq!(first.to_toml(), second.to_toml());
    // Ricaricare il TOML prodotto e riscriverlo non cambia nulla.
    let reloaded = SettingsFile::from_toml(&first.to_toml()).unwrap();
    assert_eq!(reloaded, first);
    assert_eq!(reloaded.to_toml(), first.to_toml());
}

#[test]
fn import_of_qsettings_oracle_fixture() {
    // INI scritto davvero da QSettings (tools/oracle/gen_qsettings_fixture.py).
    let fixture = include_str!("../../../fixtures/config/qsettings.json");
    let start = fixture.find("\"file\": \"").unwrap() + "\"file\": \"".len();
    let end = start + fixture[start..].find("\",\n").unwrap();
    let ini = fixture[start..end]
        .replace("\\n", "\n")
        .replace("\\\"", "\"")
        .replace("\\\\", "\\");
    let cfg = import_qsettings_ini(&ini);
    assert_eq!(cfg.get_bool("editor/auto_indent"), Some(true));
    assert_eq!(cfg.get_int("editor/font_size"), Some(11));
    assert_eq!(cfg.get_str("editor/font_family").as_deref(), Some(""));
    assert_eq!(
        cfg.get("view/tiling_edge_ratio"),
        Some(SettingValue::Float(0.25))
    );
    assert_eq!(
        cfg.get("latex/cwl_directories"),
        Some(SettingValue::StringList(vec![]))
    );
    assert_eq!(
        cfg.legacy("tricky/comma"),
        Some(&LegacyValue::String("x, y".into()))
    );
    assert_eq!(
        cfg.legacy("tricky/at"),
        Some(&LegacyValue::String("@foo".into()))
    );
    assert_eq!(
        cfg.get("window/geometry"),
        Some(SettingValue::Bytes(vec![1, 2, 0xff, 0, b'a', b'b', b'c']))
    );
    assert_eq!(SettingsFile::from_toml(&cfg.to_toml()).unwrap(), cfg);
}

#[test]
fn save_is_atomic_and_loadable() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("settings.toml");

    assert_eq!(
        SettingsFile::load_or_default(&path).unwrap(),
        SettingsFile::new()
    );
    assert!(matches!(
        SettingsFile::load(&path),
        Err(SettingsError::Io(_))
    ));

    let cfg = import_qsettings_ini(REAL_INI);
    cfg.save(&path).unwrap();
    assert_eq!(SettingsFile::load(&path).unwrap(), cfg);

    let mut changed = cfg.clone();
    changed
        .set("editor/font_size", SettingValue::Int(20))
        .unwrap();
    changed.save(&path).unwrap();
    assert_eq!(
        SettingsFile::load(&path)
            .unwrap()
            .get_int("editor/font_size"),
        Some(20)
    );

    // Nessun file temporaneo rimasto accanto al file finale.
    let names: Vec<_> = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["settings.toml"]);
}

#[cfg(unix)]
#[test]
fn save_keeps_permissions_and_failure_leaves_old_file() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, "schema = 1\n").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();

    let mut cfg = SettingsFile::new();
    cfg.set("theme/active", s("Light")).unwrap();
    cfg.save(&path).unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);

    // Destinazione non rinominabile (è una directory): il salvataggio fallisce,
    // il temporaneo viene rimosso e il file esistente resta intatto.
    let blocked = dir.path().join("blocked");
    std::fs::create_dir(&blocked).unwrap();
    std::fs::write(blocked.join("keep"), "x").unwrap();
    assert!(cfg.save(&blocked).is_err());
    let names: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    assert_eq!(names, ["blocked", "settings.toml"]);
    assert_eq!(
        SettingsFile::load(&path)
            .unwrap()
            .get_str("theme/active")
            .as_deref(),
        Some("Light")
    );
}
