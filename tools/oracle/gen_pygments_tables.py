#!/usr/bin/env python3
"""Export the Pygments ``RegexLexer`` tables used by the editor (unit U0).

``editor/lexers.py`` (``_PYGMENTS_EXT_MAP``) maps 16 extensions to 12 Pygments
aliases, highlighted by ``editor/pygments_lexer.py``.  The future ``oxi-syntax``
interpreter (``docs/analisi/syntax-highlight.md``, option D) needs the exact
tables Pygments uses; this script dumps them, by introspection, into
deterministic JSON fixtures under ``fixtures/syntax/``:

``lexers.json``
    For every alias: lexer class, ``flags``, initial stack, and every state
    with its rules *in definition order* (after Pygments' ``inherit``
    resolution, before ``include`` expansion).  Actions are described
    structurally (token, ``bygroups``, ``using``, ``default``, ``#push``,
    ``#pop[:n]``, ``combined`` ...).  Patterns built with ``words()`` are
    stored both as the generated regex and as the source word list.  Also
    ``post_filters`` (overrides of ``get_tokens_unprocessed`` and editor-side
    logic, with file/line references) and ``unsupported_patterns`` (patterns
    rejected by ``core.pq_regex_native.classify``, when importable).

``post_filters.json``
    The word tables used by the three Pygments post-filters (PHP builtin
    functions, Swift Cocoa names, Elixir name tables).

The output contains no timestamps and no absolute paths; keys are sorted and
sets are sorted, so two runs with the same Pygments version are identical.

Usage::

    python3 tools/oracle/gen_pygments_tables.py            # write fixtures
    python3 tools/oracle/gen_pygments_tables.py --check    # compare, exit 1 if stale
    python3 tools/oracle/gen_pygments_tables.py --strict   # exit 1 on unsupported
                                                           # patterns or actions
"""

from __future__ import annotations

import argparse
import ast
import inspect
import json
import re
import sys
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
if str(_ROOT) not in sys.path:
    sys.path.insert(0, str(_ROOT))

import pygments  # noqa: E402
from pygments.lexer import (  # noqa: E402
    Future,
    RegexLexer,
    _inherit,
    combined,
    default,
    include,
    this,
    words,
)
from pygments.lexers import get_lexer_by_name  # noqa: E402
from pygments.token import _TokenType  # noqa: E402

try:  # optional: Rust regex classifier (crates/oxi-regex-py)
    from core import pq_regex_native as _regex_native
except ImportError:  # pragma: no cover - module not built
    _regex_native = None

_OUT_DIR = _ROOT / "fixtures" / "syntax"
_LEXERS_JSON = _OUT_DIR / "lexers.json"
_FILTERS_JSON = _OUT_DIR / "post_filters.json"

# Same order as editor/lexers.py::_PYGMENTS_EXT_MAP (first occurrence).
ALIASES = (
    "go", "rust", "php", "swift", "kotlin", "scala",
    "dart", "r", "haskell", "elixir", "julia", "toml",
)

# Options used by editor/pygments_lexer.py::_load_lexer.
EDITOR_OPTIONS = {"stripnl": False, "stripall": False, "ensurenl": False}

_FLAG_NAMES = (
    ("ASCII", re.ASCII),
    ("DOTALL", re.DOTALL),
    ("IGNORECASE", re.IGNORECASE),
    ("LOCALE", re.LOCALE),
    ("MULTILINE", re.MULTILINE),
    ("UNICODE", re.UNICODE),
    ("VERBOSE", re.VERBOSE),
)


class Unrepresentable(Exception):
    """An action outside the subset this exporter describes."""


# ─── Helpers ──────────────────────────────────────────────────────────────────


def _flag_list(value: int) -> list[str]:
    return [name for name, bit in _FLAG_NAMES if value & bit]


def _token_name(ttype: _TokenType) -> str:
    # str(Token.Name.Builtin) == "Token.Name.Builtin"
    return str(ttype)


def _closure(fn) -> dict:
    cells = fn.__closure__ or ()
    return dict(zip(fn.__code__.co_freevars, (c.cell_contents for c in cells)))


def _pygments_relpath(path: str) -> str:
    """``/usr/lib/.../pygments/lexers/php.py`` -> ``pygments/lexers/php.py``."""
    parts = Path(path).parts
    if "pygments" in parts:
        idx = len(parts) - 1 - parts[::-1].index("pygments")
        return "/".join(parts[idx:])
    return Path(path).name


def _source_ref(obj) -> dict:
    lines, start = inspect.getsourcelines(obj)
    return {
        "file": _pygments_relpath(inspect.getsourcefile(obj)),
        "lines": [start, start + len(lines) - 1],
    }


# ─── Actions and state transitions ────────────────────────────────────────────


def _describe_action(action, problems: list[str], where: str):
    """Structural description of the second element of a rule tuple."""
    if action is None:
        return {"kind": "none"}
    if type(action) is _TokenType:
        return {"kind": "token", "token": _token_name(action)}
    if callable(action):
        qual = getattr(action, "__qualname__", "")
        if qual == "bygroups.<locals>.callback":
            groups = _closure(action)["args"]
            return {
                "kind": "bygroups",
                "groups": [
                    _describe_action(g, problems, f"{where} group {i + 1}")
                    for i, g in enumerate(groups)
                ],
            }
        if qual == "using.<locals>.callback":
            env = _closure(action)
            other = env.get("_other", this)
            kwargs = dict(env.get("kwargs", {}))
            gt_kwargs = dict(env.get("gt_kwargs", {}))
            desc = {"kind": "using"}
            if other is this:
                desc["lexer"] = "this"
            else:
                desc["lexer"] = f"{other.__module__}.{other.__qualname__}"
                problems.append(f"{where}: using() with another lexer ({desc['lexer']})")
            if "stack" in gt_kwargs:
                desc["stack"] = list(gt_kwargs["stack"])
            if kwargs:
                desc["options"] = {k: repr(v) for k, v in sorted(kwargs.items())}
            return desc
        # Any other callback is arbitrary Python code.
        ref = None
        try:
            ref = _source_ref(action)
        except (OSError, TypeError):
            pass
        problems.append(f"{where}: unrepresentable callback {qual or action!r}")
        return {"kind": "callback", "name": qual or repr(action), "source": ref}
    problems.append(f"{where}: unknown action {action!r}")
    return {"kind": "unknown", "repr": repr(action)}


def _describe_new_state(new_state, problems: list[str], where: str):
    """Structural description of the third element (or ``default(...)``)."""
    if new_state is None:
        return None
    if isinstance(new_state, combined):
        return {"kind": "combined", "states": list(new_state)}
    if isinstance(new_state, str):
        if new_state == "#pop":
            return {"kind": "pop", "count": 1}
        if new_state.startswith("#pop:"):
            return {"kind": "pop", "count": int(new_state[5:])}
        if new_state == "#push":
            return {"kind": "push_current"}
        if new_state.startswith("#"):
            problems.append(f"{where}: unknown transition {new_state!r}")
            return {"kind": "unknown", "repr": new_state}
        return {"kind": "push", "states": [new_state]}
    if isinstance(new_state, tuple):
        # Pygments allows '#pop' / '#push' inside tuples: keep them verbatim.
        for item in new_state:
            if not isinstance(item, str):
                problems.append(f"{where}: non-string state in tuple {new_state!r}")
        return {"kind": "push", "states": list(new_state)}
    problems.append(f"{where}: unknown transition {new_state!r}")
    return {"kind": "unknown", "repr": repr(new_state)}


# ─── Lexer export ─────────────────────────────────────────────────────────────


def _classify(pattern: str):
    """``("linear"|"fancy", None)`` or ``(None, error)``; ``None`` if absent."""
    if _regex_native is None:
        return None
    try:
        engine, _translated = _regex_native.classify(pattern)
    except Exception as err:  # noqa: BLE001 - report, never fail
        return None, f"{type(err).__name__}: {err}"
    return engine, None


def _export_rule(rule, problems: list[str], where: str) -> dict:
    if isinstance(rule, include):
        return {"kind": "include", "state": str(rule)}
    if isinstance(rule, _inherit):
        # Left over by get_tokendefs() only when there is nothing to inherit;
        # Pygments skips it at processing time.
        return {"kind": "inherit"}
    if isinstance(rule, default):
        return {
            "kind": "default",
            "new_state": _describe_new_state(rule.state, problems, where),
        }
    if type(rule) is not tuple or len(rule) not in (2, 3):
        problems.append(f"{where}: unknown rule {rule!r}")
        return {"kind": "unknown", "repr": repr(rule)}
    regex = rule[0]
    out: dict = {"kind": "match"}
    if isinstance(regex, words):
        out["words"] = {
            "prefix": regex.prefix,
            "suffix": regex.suffix,
            "words": sorted(regex.words) if isinstance(regex.words, (set, frozenset))
            else list(regex.words),
        }
        regex = regex.get()
    elif isinstance(regex, Future):
        regex = regex.get()
    out["pattern"] = regex
    out["action"] = _describe_action(rule[1], problems, where)
    out["new_state"] = (
        _describe_new_state(rule[2], problems, where) if len(rule) == 3 else None
    )
    return out


def _initial_stack(alias: str) -> list[str]:
    # RegexLexer.get_tokens_unprocessed(text, stack=('root',)); PhpLexer
    # overrides it and pushes 'php' when startinline is set.
    return ["root"]


def _editor_source_refs() -> dict[str, list[int]]:
    """Line ranges of the editor functions that shape the token stream."""
    path = _ROOT / "editor" / "pygments_lexer.py"
    tree = ast.parse(path.read_text(encoding="utf-8"))
    refs: dict[str, list[int]] = {}
    for node in ast.walk(tree):
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            refs[node.name] = [node.lineno, node.end_lineno]
    return refs


def _post_filters(alias: str, cls, editor_refs: dict) -> list[dict]:
    filters: list[dict] = []
    if "get_tokens_unprocessed" in cls.__dict__:
        entry = {
            "kind": "get_tokens_unprocessed_override",
            "source": _source_ref(cls.__dict__["get_tokens_unprocessed"]),
        }
        if alias == "php":
            entry["rules"] = [
                "initial stack is ['root', 'php'] when startinline is true",
                "Token.Name.Other whose value is in php.functions -> Token.Name.Builtin",
            ]
            entry["tables"] = ["php.functions"]
            entry["init_source"] = _source_ref(cls.__dict__["__init__"])
        elif alias == "swift":
            entry["rules"] = [
                "Token.Name or Token.Name.Class (identity, not subtypes) whose value is in "
                "COCOA_INTERFACES | COCOA_PROTOCOLS | COCOA_PRIMITIVES -> Token.Name.Builtin.Pseudo",
            ]
            entry["tables"] = [
                "swift.COCOA_INTERFACES", "swift.COCOA_PROTOCOLS", "swift.COCOA_PRIMITIVES",
            ]
        elif alias == "elixir":
            entry["rules"] = [
                "only Token.Name (identity); first table that contains the value wins:",
                "KEYWORD -> Token.Keyword",
                "KEYWORD_OPERATOR -> Token.Operator.Word",
                "BUILTIN -> Token.Keyword",
                "BUILTIN_DECLARATION -> Token.Keyword.Declaration",
                "BUILTIN_NAMESPACE -> Token.Keyword.Namespace",
                "CONSTANT -> Token.Name.Constant",
                "PSEUDO_VAR -> Token.Name.Builtin.Pseudo",
            ]
            entry["tables"] = [
                f"elixir.{n}" for n in (
                    "KEYWORD", "KEYWORD_OPERATOR", "BUILTIN", "BUILTIN_DECLARATION",
                    "BUILTIN_NAMESPACE", "CONSTANT", "PSEUDO_VAR",
                )
            ]
        else:
            entry["rules"] = ["not described: inspect the source"]
        filters.append(entry)
    if alias == "php":
        filters.append({
            "kind": "editor_inline_lexer",
            "source": {
                "file": "editor/pygments_lexer.py",
                "functions": {
                    name: editor_refs[name]
                    for name in ("_load_lexer", "_lexer_for") if name in editor_refs
                },
            },
            "rules": [
                "a second PhpLexer with startinline=True is created",
                "when restarting at offset > 0, the inline lexer is used if the last "
                "of b'<?php', b'<?=', b'<?\\n', b'<? ' in the previous 256 KiB is after "
                "the last b'?>'",
            ],
        })
    return filters


def export_lexer(alias: str, editor_refs: dict) -> tuple[dict, list[str]]:
    lexer = get_lexer_by_name(alias, **EDITOR_OPTIONS)
    cls = type(lexer)
    if not isinstance(lexer, RegexLexer):
        raise TypeError(f"{alias}: {cls.__name__} is not a RegexLexer")
    problems: list[str] = []
    tokendefs = cls.get_tokendefs()  # inherit resolved, includes untouched
    states: dict[str, list] = {}
    unsupported: list[dict] = []
    engines = {"linear": 0, "fancy": 0}
    n_rules = 0
    for state, rules in tokendefs.items():
        exported = []
        for i, rule in enumerate(rules):
            where = f"{alias}:{state}[{i}]"
            item = _export_rule(rule, problems, where)
            exported.append(item)
            n_rules += 1
            if item["kind"] == "match":
                result = _classify(item["pattern"])
                if result is None:
                    continue
                engine, error = result
                if engine is not None:
                    engines[engine] = engines.get(engine, 0) + 1
                else:
                    unsupported.append({
                        "state": state, "index": i,
                        "pattern": item["pattern"], "error": error,
                    })
        states[state] = exported
    flags = int(cls.flags)
    data = {
        "alias": alias,
        "lexer_class": f"{cls.__module__}.{cls.__qualname__}",
        "flags": _flag_list(flags),
        "flags_value": flags,
        "initial_stack": _initial_stack(alias),
        "state_order": list(tokendefs),
        "states": states,
        "counts": {"states": len(states), "rules": n_rules},
        "post_filters": _post_filters(alias, cls, editor_refs),
        "unrepresentable_actions": problems,
    }
    if alias == "php":
        data["options"] = {
            "funcnamehighlighting": lexer.funcnamehighlighting,
            "disabledmodules": list(lexer.disabledmodules),
            "startinline_initial_stack": ["root", "php"],
        }
    if _regex_native is not None:
        data["regex_engines"] = engines
        data["unsupported_patterns"] = unsupported
    else:
        data["regex_engines"] = None
        data["unsupported_patterns"] = None
    return data, problems + [
        f"{alias}:{u['state']}[{u['index']}]: unsupported {u['pattern']!r} ({u['error']})"
        for u in unsupported
    ]


def export_filter_tables() -> dict:
    from pygments.lexers._cocoa_builtins import (
        COCOA_INTERFACES, COCOA_PRIMITIVES, COCOA_PROTOCOLS,
    )
    from pygments.lexers._php_builtins import MODULES
    from pygments.lexers.erlang import ElixirLexer

    php = get_lexer_by_name("php", **EDITOR_OPTIONS)

    def _sorted(values) -> list[str]:
        return sorted(set(values))

    return {
        "elixir": {
            name: _sorted(getattr(ElixirLexer, name))
            for name in (
                "KEYWORD", "KEYWORD_OPERATOR", "BUILTIN", "BUILTIN_DECLARATION",
                "BUILTIN_NAMESPACE", "CONSTANT", "PSEUDO_VAR",
            )
        },
        "php": {
            "disabledmodules": list(php.disabledmodules),
            "functions": _sorted(php._functions),
            "modules": {name: _sorted(funcs) for name, funcs in MODULES.items()},
        },
        "swift": {
            "COCOA_INTERFACES": _sorted(COCOA_INTERFACES),
            "COCOA_PRIMITIVES": _sorted(COCOA_PRIMITIVES),
            "COCOA_PROTOCOLS": _sorted(COCOA_PROTOCOLS),
        },
    }


# ─── Rendering ────────────────────────────────────────────────────────────────


def _dump(obj) -> str:
    return json.dumps(obj, indent=1, sort_keys=True, ensure_ascii=False) + "\n"


def render() -> tuple[dict[Path, str], list[str]]:
    editor_refs = _editor_source_refs()
    lexers = []
    problems: list[str] = []
    for alias in ALIASES:
        data, issues = export_lexer(alias, editor_refs)
        lexers.append(data)
        problems.extend(issues)
    header = {
        "generator": "tools/oracle/gen_pygments_tables.py",
        "pygments_version": pygments.__version__,
        "regex_classifier": (
            "core.pq_regex_native.classify" if _regex_native is not None else None
        ),
        "editor_options": EDITOR_OPTIONS,
    }
    lexers_doc = {**header, "aliases": list(ALIASES), "lexers": lexers}
    filters_doc = {**header, "tables": export_filter_tables()}
    return {_LEXERS_JSON: _dump(lexers_doc), _FILTERS_JSON: _dump(filters_doc)}, problems


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true",
                        help="do not write; exit 1 if the fixtures are stale")
    parser.add_argument("--strict", action="store_true",
                        help="exit 1 on unsupported patterns or actions")
    args = parser.parse_args(argv)

    outputs, problems = render()
    status = 0
    for path, content in outputs.items():
        rel = path.relative_to(_ROOT)
        if args.check:
            current = path.read_text(encoding="utf-8") if path.exists() else None
            if current != content:
                print(f"stale: {rel}")
                status = 1
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(content, encoding="utf-8")
            print(f"wrote {rel}")
    for problem in problems:
        print(f"warning: {problem}", file=sys.stderr)
    if args.strict and problems:
        status = 1
    return status


if __name__ == "__main__":
    sys.exit(main())
