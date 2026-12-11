#!/usr/bin/env python3
"""Generate crates/oxi-desktop/src/completion_data.rs from upstream 2.3.0 data.

Reads (via ast.literal_eval, no imports of the Qt modules):
- editor/autocomplete.py: _API_* lists and _LANGUAGE_APIS mapping
- editor/snippets.py: BUILTIN_SNIPPETS
- editor/latex_support.py: STANDARD_ENVIRONMENTS, PACKAGE_ENVIRONMENTS,
  PACKAGE_COMMANDS, COMMAND_OPTIONS, PACKAGE_OPTIONS, ENVIRONMENT_OPTIONS

Usage: python3 tools/oracle/gen_completion_data.py <upstream-root> <out.rs>
"""
import ast
import sys
from pathlib import Path


def rust_str(text: str) -> str:
    out = []
    for ch in text:
        if ch == "\\":
            out.append("\\\\")
        elif ch == '"':
            out.append('\\"')
        elif ch == "\n":
            out.append("\\n")
        elif ch == "\r":
            out.append("\\r")
        elif ch == "\t":
            out.append("\\t")
        else:
            out.append(ch)
    return '"' + "".join(out) + '"'


def literal_assignments(path: Path) -> dict:
    tree = ast.parse(path.read_text(encoding="utf-8"))
    values = {}
    for node in tree.body:
        target = None
        value_node = None
        if isinstance(node, ast.Assign) and len(node.targets) == 1 and isinstance(node.targets[0], ast.Name):
            target = node.targets[0].id
            value_node = node.value
        elif isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name) and node.value is not None:
            target = node.target.id
            value_node = node.value
        if target is not None and value_node is not None:
            try:
                values[target] = ast.literal_eval(value_node)
            except Exception:
                # sorted([...]) wrappers (STANDARD_ENVIRONMENTS upstream).
                if (
                    isinstance(value_node, ast.Call)
                    and isinstance(value_node.func, ast.Name)
                    and value_node.func.id == "sorted"
                    and value_node.args
                ):
                    try:
                        values[target] = ast.literal_eval(value_node.args[0])
                    except Exception:
                        pass
    # Second pass: dicts whose values are names of other literal
    # assignments (upstream _LANGUAGE_APIS maps language -> _API_* list).
    for node in tree.body:
        if not (
            isinstance(node, ast.AnnAssign)
            and isinstance(node.target, ast.Name)
            and isinstance(node.value, ast.Dict)
        ):
            continue
        resolved = {}
        ok = True
        for key_node, value_node in zip(node.value.keys, node.value.values):
            try:
                key = ast.literal_eval(key_node)
            except Exception:
                ok = False
                break
            if isinstance(value_node, ast.Name) and value_node.id in values:
                resolved[key] = values[value_node.id]
            else:
                try:
                    resolved[key] = ast.literal_eval(value_node)
                except Exception:
                    ok = False
                    break
        if ok and resolved:
            values[node.target.id] = resolved
    return values


def emit_str_slice(lines, var, values):
    lines.append(f"pub static {var}: &[&str] = &[")
    for v in values:
        lines.append(f"    {rust_str(str(v))},")
    lines.append("];")


def emit_map(lines, var, mapping):
    lines.append(f"pub static {var}: &[(&str, &[&str])] = &[")
    for key in sorted(mapping):
        vals = mapping[key]
        inner = ", ".join(rust_str(str(v)) for v in vals)
        lines.append(f"    ({rust_str(str(key))}, &[{inner}]),")
    lines.append("];")


def main():
    upstream = Path(sys.argv[1])
    out_path = Path(sys.argv[2])
    ac = literal_assignments(upstream / "editor" / "autocomplete.py")
    sn = literal_assignments(upstream / "editor" / "snippets.py")
    ls = literal_assignments(upstream / "editor" / "latex_support.py")
    lang_apis = ac.get("_LANGUAGE_APIS", {})
    api_names = {}
    for lang, terms in lang_apis.items():
        var = "API_" + lang.upper().replace("/", "_").replace("+", "P").replace("#", "SH").replace(" ", "_")
        api_names[lang] = (var, terms)

    lines = [
        "//! Dati statici di completamento generati da upstream 2.3.0 da",
        "//! `tools/oracle/gen_completion_data.py` (liste `_API_*`, snippet",
        "//! builtin e tabelle pacchetti/opzioni di `latex_support.py`).",
        "//! Non modificare a mano: rigenerare dallo script.",
        "",
        "pub struct SnippetDef {",
        "    pub trigger: &'static str,",
        "    pub description: &'static str,",
        "    pub body: &'static str,",
        "}",
        "",
    ]
    emitted = set()
    for lang in sorted(api_names):
        var, terms = api_names[lang]
        if var in emitted:
            continue
        emitted.add(var)
        emit_str_slice(lines, var, terms)
        lines.append("")
    lines.append("pub static API_TERMS: &[(&str, &[&str])] = &[")
    for lang in sorted(api_names):
        var, _ = api_names[lang]
        lines.append(f"    ({rust_str(lang)}, {var}),")
    lines.append("];")
    lines.append("")
    # Snippets per language
    snippets = sn.get("BUILTIN_SNIPPETS", {})
    lines.append("pub static SNIPPETS: &[(&str, &[SnippetDef])] = &[")
    for lang in sorted(snippets):
        lines.append("    (")
        lines.append(f"        {rust_str(lang)},")
        lines.append("        &[")
        for _key, snip in snippets[lang].items():
            lines.append(
                "            SnippetDef { trigger: "
                + rust_str(str(snip.get("trigger", "")))
                + ", description: "
                + rust_str(str(snip.get("description", "")))
                + ", body: "
                + rust_str(str(snip.get("body", "")))
                + " },"
            )
        lines.append("        ],")
        lines.append("    ),")
    lines.append("];")
    lines.append("")
    for name in [
        "STANDARD_ENVIRONMENTS",
        "PACKAGE_ENVIRONMENTS",
        "PACKAGE_COMMANDS",
        "COMMAND_OPTIONS",
        "PACKAGE_OPTIONS",
        "ENVIRONMENT_OPTIONS",
    ]:
        data = ls.get(name)
        if data is None:
            continue
        if isinstance(data, list):
            emit_str_slice(lines, name, data)
        elif isinstance(data, dict):
            emit_map(lines, name, data)
        lines.append("")
    out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {out_path}")


if __name__ == "__main__":
    main()
