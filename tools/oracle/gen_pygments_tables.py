#!/usr/bin/env python3
"""Export the Pygments ``RegexLexer`` tables used by the editor.

The Rust crate ``oxi-syntax`` interprets Pygments' ``RegexLexer`` state tables
instead of calling Python at runtime.  This script dumps those tables, by
introspection, into deterministic JSON fixtures under ``fixtures/syntax/``:

``lexers.json``
    For every alias: lexer class, ``flags``, initial stack, and every state
    with its rules *in definition order* (after Pygments' ``inherit``
    resolution, before ``include`` expansion).  Actions are described
    structurally (token, ``bygroups``, ``using``, ``default``, ``#push``,
    ``#pop[:n]``, ``combined`` ...).  Patterns built with ``words()`` are
    stored both as the generated regex and as the source word list.
    ``ExtendedRegexLexer`` lexers are marked ``extended``; the Ruby and YAML
    callbacks that need a mutable context are exported as structured
    ``ruby_*``/``yaml_*`` actions instead of opaque callables.
    Lexers that are not ``RegexLexer`` subclasses (``json`` and ``make`` in
    Pygments 2.21) are marked ``manual``; ``make`` additionally exports the
    tables of its ``BaseMakefileLexer``.

``post_filters.json``
    The word tables used by Pygments' post-filters (PHP builtin functions,
    Swift Cocoa names, Elixir name tables, Lua builtin functions) plus the
    structural description of the hand-written filters (JSON, Makefile,
    YAML, Ruby, RST).

``differential.json``
    Token streams produced by Pygments itself for the corpus in
    ``fixtures/syntax/corpus.json``.  A Rust test compares
    ``oxi_syntax::engine::Lexer::tokenize`` token by token against this file,
    so a parser change that changes a token type or a span fails loudly.

The output contains no timestamps and no absolute paths; keys are sorted and
sets are sorted, so two runs with the same Pygments version are identical.

Usage::

    python3 tools/oracle/gen_pygments_tables.py            # write fixtures
    python3 tools/oracle/gen_pygments_tables.py --check    # compare, exit 1 if stale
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

import pygments  # noqa: E402
from pygments.lexer import (  # noqa: E402
    ExtendedRegexLexer,
    Future,
    Lexer,
    RegexLexer,
    _inherit,
    combined,
    default,
    include,
    this,
    words,
)
from pygments.lexers import get_lexer_by_name  # noqa: E402
from pygments.token import String, _TokenType  # noqa: E402

_OUT_DIR = _ROOT / "fixtures" / "syntax"
_LEXERS_JSON = _OUT_DIR / "lexers.json"
_FILTERS_JSON = _OUT_DIR / "post_filters.json"
_DIFFERENTIAL_JSON = _OUT_DIR / "differential.json"
_CORPUS_JSON = _OUT_DIR / "corpus.json"

# The 12 languages already shipped plus the file types exposed by
# Documento › Linguaggio.  Keep this order: it is the menu order.
ALIASES = (
    "go", "rust", "php", "swift", "kotlin", "scala",
    "dart", "r", "haskell", "elixir", "julia", "toml",
    "bash", "csharp", "cpp", "cmake", "css", "diff", "html", "ini", "json",
    "java", "javascript", "lua", "make", "python", "ruby", "sql",
    "typescript", "xml", "yaml", "rst",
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


_CLASS_TO_ALIAS: dict[str, str] = {}


def _build_class_aliases() -> None:
    for alias in ALIASES:
        try:
            lexer = get_lexer_by_name(alias, **EDITOR_OPTIONS)
        except Exception:  # noqa: BLE001 - report per alias later
            continue
        cls = type(lexer)
        _CLASS_TO_ALIAS[f"{cls.__module__}.{cls.__qualname__}"] = alias


# ─── Actions and state transitions ────────────────────────────────────────────


def _describe_known_callback(action, qual: str):
    """Callbacks the Rust interpreter implements natively.

    Only callbacks whose behaviour is fixed by Pygments 2.21 and that need no
    arbitrary Python are exported structurally.  Anything else is reported by
    `_describe_action` as unrepresentable.
    """
    if qual == "RubyLexer.heredoc_callback":
        return {"kind": "ruby_heredoc", "name": qual}
    if qual.endswith(".intp_regex_callback"):
        return {
            "kind": "ruby_interpolated",
            "name": qual,
            "begin": _token_name(String.Regex),
            "end": _token_name(String.Regex),
            "state": "interpolated-regex",
        }
    if qual.endswith(".intp_string_callback"):
        return {
            "kind": "ruby_interpolated",
            "name": qual,
            "begin": _token_name(String.Other),
            "end": _token_name(String.Other),
            "state": "interpolated-string",
        }
    yaml_qual = qual.removeprefix("YamlLexer.").removesuffix(".<locals>.callback")
    if not qual.startswith("YamlLexer.") or yaml_qual == qual:
        return None
    env = _closure(action)
    if yaml_qual == "parse_block_scalar_empty_line":
        return {
            "kind": "yaml_block_scalar_empty_line",
            "name": qual,
            "indent_token": _token_name(env["indent_token_class"]),
            "content_token": _token_name(env["content_token_class"]),
        }
    if "token_class" not in env:
        return None
    token = _token_name(env["token_class"])
    if yaml_qual == "something":
        return {"kind": "yaml_something", "name": qual, "token": token}
    if yaml_qual == "reset_indent":
        return {"kind": "yaml_reset_indent", "name": qual, "token": token}
    if yaml_qual == "save_indent":
        return {
            "kind": "yaml_save_indent",
            "name": qual,
            "token": token,
            "start": bool(env.get("start", False)),
        }
    if yaml_qual == "set_indent":
        return {
            "kind": "yaml_set_indent",
            "name": qual,
            "token": token,
            "implicit": bool(env.get("implicit", False)),
        }
    if yaml_qual == "set_block_scalar_indent":
        return {"kind": "yaml_set_block_scalar_indent", "name": qual, "token": token}
    if yaml_qual == "parse_block_scalar_indent":
        return {"kind": "yaml_block_scalar_indent", "name": qual, "token": token}
    if yaml_qual == "parse_plain_scalar_indent":
        return {"kind": "yaml_plain_scalar_indent", "name": qual, "token": token}
    return None


def _describe_action(action, problems: list[str], where: str):
    """Structural description of the second element of a rule tuple."""
    if action is None:
        return {"kind": "none"}
    if type(action) is _TokenType:
        return {"kind": "token", "token": _token_name(action)}
    if callable(action):
        qual = getattr(action, "__qualname__", "")
        described = _describe_known_callback(action, qual)
        if described is not None:
            return described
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
                name = f"{other.__module__}.{other.__qualname__}"
                alias = _CLASS_TO_ALIAS.get(name)
                if alias is None:
                    desc["lexer"] = name
                    problems.append(f"{where}: using() with another lexer ({name})")
                else:
                    desc["lexer"] = alias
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


def _tokendefs(lexer) -> dict:
    cls = type(lexer)
    if getattr(cls, "token_variants", False):
        # CSharpLexer keeps one tokens dict per unicodelevel.  The selected
        # level is already stored in lexer.options; inherits are not used by
        # these lexers (and Pygments itself skips the class-level
        # get_tokendefs in this case).
        level = lexer.options.get("unicodelevel") or next(iter(cls.tokens))
        return cls.tokens[level]
    return cls.get_tokendefs()


def _post_filters(alias: str, cls, lexer, editor_refs) -> list[dict]:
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
        elif alias == "lua":
            entry["rules"] = [
                "Token.Name.Builtin whose value is not in lua.functions -> Token.Name",
                "a dotted Token.Name.Builtin 'a.b' outside lua.functions becomes "
                "Token.Name 'a', Token.Punctuation '.', Token.Name 'b'",
            ]
            entry["tables"] = ["lua.functions"]
        elif alias == "yaml":
            entry["rules"] = [
                "ExtendedRegexLexer with a mutable YamlLexerContext; the callbacks "
                "reset/save/set the indentation stack and the block-scalar "
                "indentation and are interpreted natively by oxi-syntax",
            ]
        elif alias == "ruby":
            entry["rules"] = [
                "heredoc and interpolated-string callbacks recursively lex the rest "
                "of the current line and nested contexts; oxi-syntax implements "
                "them with an explicit lexer context",
            ]
        elif alias == "rst":
            entry["rules"] = [
                "RstLexer._handle_sourcecode highlights '.. code:: language' blocks "
                "with the lexer named by the directive",
                "not representable by the current Rust interpreter",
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
    if alias == "make":
        filters.append({
            "kind": "line_wrapper",
            "wrapper_class": "pygments.lexers.make.MakefileLexer",
            "base_lexer": "pygments.lexers.make.BaseMakefileLexer",
            "rules": [
                "lines matching r_special or following a backslash continuation are "
                "replaced by Token.Comment.Preproc; backslashflag is updated from the "
                "line",
                "lines matching r_comment (^\\s*@?#) are replaced by Token.Comment",
                "all other lines are concatenated and lexed by BaseMakefileLexer",
            ],
            "r_special": getattr(lexer, "r_special", None).pattern if getattr(lexer, "r_special", None) else None,
            "r_comment": getattr(lexer, "r_comment", None).pattern if getattr(lexer, "r_comment", None) else None,
        })
    if alias == "json":
        filters.append({
            "kind": "manual_lexer",
            "lexer_class": "pygments.lexers.data.JsonLexer",
            "rules": [
                "not a RegexLexer: a small character state machine distinguishes "
                "strings, object keys (Name.Tag), numbers, constants, punctuation, "
                "// and /* */ comments and Error characters",
            ],
        })
    return filters


def export_lexer(alias: str, editor_refs: dict) -> tuple[dict, list[str]]:
    lexer = get_lexer_by_name(alias, **EDITOR_OPTIONS)
    cls = type(lexer)
    problems: list[str] = []
    if not isinstance(lexer, RegexLexer):
        data = {
            "alias": alias,
            "lexer_class": f"{cls.__module__}.{cls.__qualname__}",
            "flags": [],
            "flags_value": 0,
            "extended": False,
            "initial_stack": ["root"],
            "state_order": [],
            "states": {},
            "counts": {"states": 0, "rules": 0},
            "post_filters": _post_filters(alias, cls, lexer, editor_refs),
            "unrepresentable_actions": [],
            "manual": (
                "json" if alias == "json"
                else "makefile" if alias == "make"
                else f"{cls.__module__}.{cls.__qualname__}"
            ),
            "regex_engines": None,
            "unsupported_patterns": None,
        }
        if alias == "make":
            # Export BaseMakefileLexer's RegexLexer tables, then apply the
            # line wrapper in Rust.
            from pygments.lexers.make import BaseMakefileLexer

            base = BaseMakefileLexer(**EDITOR_OPTIONS)
            base_cls = type(base)
            tokendefs = base_cls.get_tokendefs()
            states, unsupported, engines, n_rules, action_problems = _export_states(
                alias, tokendefs, problems
            )
            data.update({
                "lexer_class": f"{cls.__module__}.{cls.__qualname__}",
                "base_lexer_class": f"{base_cls.__module__}.{base_cls.__qualname__}",
                "flags": _flag_list(int(base_cls.flags)),
                "flags_value": int(base_cls.flags),
                "state_order": list(tokendefs),
                "states": states,
                "counts": {"states": len(states), "rules": n_rules},
                "unrepresentable_actions": action_problems,
                "regex_engines": None,
                "unsupported_patterns": None,
            })
        return data, problems + (data.get("unrepresentable_actions") or [])

    tokendefs = _tokendefs(lexer)
    states, unsupported, engines, n_rules, action_problems = _export_states(
        alias, tokendefs, problems
    )
    flags = int(cls.flags)
    data = {
        "alias": alias,
        "lexer_class": f"{cls.__module__}.{cls.__qualname__}",
        "flags": _flag_list(flags),
        "flags_value": flags,
        "extended": isinstance(lexer, ExtendedRegexLexer),
        "initial_stack": _initial_stack(alias),
        "state_order": list(tokendefs),
        "states": states,
        "counts": {"states": len(states), "rules": n_rules},
        "post_filters": _post_filters(alias, cls, lexer, editor_refs),
        "unrepresentable_actions": action_problems,
        "regex_engines": None,
        "unsupported_patterns": None,
    }
    if alias == "php":
        data["options"] = {
            "funcnamehighlighting": lexer.funcnamehighlighting,
            "disabledmodules": list(lexer.disabledmodules),
            "startinline_initial_stack": ["root", "php"],
        }
    if alias == "csharp":
        data["unicodelevel"] = lexer.options.get("unicodelevel", "basic")
    return data, problems + [
        f"{alias}:{u['state']}[{u['index']}]: unsupported {u['pattern']!r} ({u['error']})"
        for u in unsupported
    ]


def _export_states(alias: str, tokendefs: dict, problems: list[str]):
    states: dict[str, list] = {}
    unsupported: list[dict] = []
    engines = {"linear": 0, "fancy": 0}
    n_rules = 0
    action_problems: list[str] = []
    for state, rules in tokendefs.items():
        exported = []
        for i, rule in enumerate(rules):
            where = f"{alias}:{state}[{i}]"
            item = _export_rule(rule, action_problems, where)
            exported.append(item)
            n_rules += 1
        states[state] = exported
    return states, unsupported, engines, n_rules, action_problems


def _expand_combined(data: dict) -> None:
    """Replace Pygments ``combined`` transitions with real synthetic states.

    Pygments materializes a temporary state that concatenates the listed
    states.  The Rust interpreter does not know about ``combined``; expanding
    it here keeps the fixture declarative and the engine simple.
    """
    states = data["states"]
    synth: dict[str, list] = {}
    by_fingerprint: dict[tuple[str, ...], str] = {}

    def name_for(names: tuple[str, ...]) -> str:
        if names in by_fingerprint:
            return by_fingerprint[names]
        name = f"_combined_{len(by_fingerprint) + 1}"
        by_fingerprint[names] = name
        synth[name] = []
        for source in names:
            synth[name].extend(states.get(source, []))
        return name

    for state_name in list(states):
        for rule in states[state_name]:
            new_state = rule.get("new_state")
            if new_state and new_state.get("kind") == "combined":
                names = tuple(new_state["states"])
                rule["new_state"] = {"kind": "push", "states": [name_for(names)]}

    if synth:
        for name, rules in synth.items():
            states[name] = rules
            data["state_order"].append(name)
        data["counts"]["states"] = len(states)
        data["counts"]["rules"] = sum(len(rules) for rules in states.values())


def export_filter_tables() -> dict:
    from pygments.lexers._cocoa_builtins import (
        COCOA_INTERFACES, COCOA_PRIMITIVES, COCOA_PROTOCOLS,
    )
    from pygments.lexers._php_builtins import MODULES
    from pygments.lexers.erlang import ElixirLexer

    php = get_lexer_by_name("php", **EDITOR_OPTIONS)
    lua = get_lexer_by_name("lua", **EDITOR_OPTIONS)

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
        "lua": {
            "functions": _sorted(lua._functions),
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


# ─── Differential corpus ──────────────────────────────────────────────────────


def _byte_offsets(text: str) -> list[int]:
    offsets = [0]
    total = 0
    for char in text:
        total += len(char.encode("utf-8"))
        offsets.append(total)
    return offsets


def _token_stream(alias: str, text: str) -> list[list]:
    lexer = get_lexer_by_name(alias, **EDITOR_OPTIONS)
    offsets = _byte_offsets(text)
    tokens = []
    for start, token_type, value in lexer.get_tokens_unprocessed(text):
        end = start + len(value)
        tokens.append([offsets[start], offsets[end], _token_name(token_type)])
    return tokens


def random_corpus(alias: str) -> list[dict]:
    corpus_path = _CORPUS_JSON
    if corpus_path.exists():
        data = json.loads(corpus_path.read_text(encoding="utf-8"))
        return list(data.get(alias, []))
    return []


def export_differential() -> dict:
    languages = {}
    for alias in ALIASES:
        samples = []
        for item in random_corpus(alias):
            source = item["source"] if isinstance(item, dict) else item
            samples.append({
                "source": source,
                "tokens": _token_stream(alias, source),
            })
        languages[alias] = samples
    return {
        "generator": "tools/oracle/gen_pygments_tables.py",
        "pygments_version": pygments.__version__,
        "editor_options": EDITOR_OPTIONS,
        "languages": languages,
    }


# ─── Rendering ────────────────────────────────────────────────────────────────


def _dump(obj) -> str:
    return json.dumps(obj, indent=1, sort_keys=True, ensure_ascii=False) + "\n"


def _editor_source_refs() -> dict[str, list[int]]:
    """Line ranges of the editor functions that shape the token stream.

    The Python editor was removed from this repository; the references are
    kept optional so the generator still works in a clean checkout.
    """
    return {}


def render() -> tuple[dict[Path, str], list[str]]:
    _build_class_aliases()
    editor_refs = _editor_source_refs()
    lexers = []
    problems: list[str] = []
    for alias in ALIASES:
        data, issues = export_lexer(alias, editor_refs)
        _expand_combined(data)
        lexers.append(data)
        problems.extend(issues)
    header = {
        "generator": "tools/oracle/gen_pygments_tables.py",
        "pygments_version": pygments.__version__,
        "regex_classifier": None,
        "editor_options": EDITOR_OPTIONS,
    }
    lexers_doc = {**header, "aliases": list(ALIASES), "lexers": lexers}
    filters_doc = {**header, "tables": export_filter_tables()}
    differential_doc = export_differential()
    return {
        _LEXERS_JSON: _dump(lexers_doc),
        _FILTERS_JSON: _dump(filters_doc),
        _DIFFERENTIAL_JSON: _dump(differential_doc),
    }, problems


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
