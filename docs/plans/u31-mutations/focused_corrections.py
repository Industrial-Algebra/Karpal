#!/usr/bin/env python3
"""Focused corrected drivers/controls for the four R5 #34/#32 corrections.

Usage: python3 focused_corrections.py [u17|u19|u20|u21 ...]
Each case runs in its own fresh disposable clone and fresh non-overwriting
output directory under target/u31-mutations, with exact named/abort/anchor
classification checks and preserved per-case logs.
"""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from mutation_support import HISTORICAL_REV, run_suite
import replay_u17, replay_u19, replay_u20, replay_u21

CASES = {
    "u17": ("u31-focused-u17", replay_u17.MUTANTS, replay_u17.EXPECTED, "lean_json_substring_fields", None),
    "u19": ("u31-focused-u19", replay_u19.MUTANTS, replay_u19.EXPECTED, "drop_recursive", None),
    "u20": ("u31-focused-u20", replay_u20.MUTANTS, replay_u20.EXPECTED, "ring_right_in", None),
    "u21": ("u31-focused-u21", replay_u21.MUTANTS, replay_u21.EXPECTED, "expiry_after_completion",
            ("append", "karpal-verify/src/runner.rs", replay_u21.FOCUSED_TEST)),
}

def main():
    wanted = sys.argv[1:] or ["u17", "u19", "u20", "u21"]
    for key in wanted:
        if key not in CASES:
            raise SystemExit(f"unknown focused case {key}")
        label, mutants, expected, only, injected = CASES[key]
        print(f"=== focused {key} ===", flush=True)
        run_suite(label, HISTORICAL_REV, mutants, expected, injected_edit=injected, only={only})

if __name__ == "__main__":
    main()
