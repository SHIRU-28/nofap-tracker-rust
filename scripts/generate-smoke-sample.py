#!/usr/bin/env python3
"""Generate app/smoke-sample-data.json deterministically (seed 42).

The committed sample is SYNTHETIC: it exists only so CI smoke screenshots
and local visual QA have interesting data to render. It is generated —
never copied from anyone's real tracking file. Re-run to regenerate:

    python3 scripts/generate-smoke-sample.py

Months are pinned (2026-9..11) so screenshots stay comparable across runs.
States are weighted random per day: clean 60%, edge 10%, relapse 10%,
unmarked 20% (unmarked days are omitted, matching the app's sparse format).
"""
import json
import random
from pathlib import Path

rng = random.Random(42)
MONTHS = [("2026-9", 30), ("2026-10", 31), ("2026-11", 30)]
STATES = ["clean"] * 6 + ["edge", "relapse"] + [None] * 2  # /10 per day

out = {}
for key, days in MONTHS:
    month = {}
    for day in range(1, days + 1):
        state = rng.choice(STATES)
        if state is not None:
            month[str(day)] = state
    out[key] = month

dest = Path(__file__).resolve().parent.parent / "app" / "smoke-sample-data.json"
dest.write_text(json.dumps(out, indent=1, sort_keys=True) + "\n")
print(f"wrote {dest} ({sum(len(m) for m in out.values())} entries, seed 42)")
