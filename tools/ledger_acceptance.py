#!/usr/bin/env python3
"""Acceptance smoke check for docs/ledger.toml.

For every feature entry it verifies:
- required fields and unique ids
- source and test paths exist
- the referenced crate directory exists under crates/
- the state is one of the known values

This is not the full acceptance suite: it checks that every ledger item has a
real, discoverable implementation/test surface before a deeper test is run.
"""

from __future__ import annotations

import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LEDGER = ROOT / "docs" / "ledger.toml"
KNOWN_STATES = {"port", "oracle", "done", "blocked", "planned", "cut"}


def main() -> int:
    data = tomllib.loads(LEDGER.read_text())
    features = data.get("feature", [])
    errors: list[str] = []
    seen: set[str] = set()

    for index, feature in enumerate(features, 1):
        feature_id = feature.get("id")
        if not feature_id:
            errors.append(f"#{index}: manca id")
            continue
        if feature_id in seen:
            errors.append(f"#{index}: id duplicato {feature_id}")
        seen.add(feature_id)

        state = feature.get("state", "")
        if state not in KNOWN_STATES:
            errors.append(f"{feature_id}: stato sconosciuto {state!r}")

        crate = feature.get("crate")
        if crate and not (ROOT / "crates" / crate).exists():
            errors.append(f"{feature_id}: crate mancante crates/{crate}")

        for key in ("source", "tests"):
            for path in feature.get(key, []):
                if not (ROOT / path).exists():
                    errors.append(f"{feature_id}: {key} mancante {path}")

    if errors:
        print(f"ledger acceptance: {len(errors)} errori")
        for error in errors:
            print(f" - {error}")
        return 1

    print(f"ledger acceptance: {len(features)} voci, 0 errori")
    return 0


if __name__ == "__main__":
    sys.exit(main())
