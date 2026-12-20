#!/usr/bin/env python3
"""Reproducible implementation-side mutation audit for the RES-1 checker.

This is a development/diagnostic tool, not a gate. It mutates a few exact
source locations in `src/res1_check.rs`, runs the focused RES-1 checker tests,
restores the source in a finally block, and reports killed/survived mutants.
All results are `mechanism_demo` / `diagnostic_only`: a mutation score must not
be used to claim that an oracle is strong (RES-1 design §5.3).
"""

from __future__ import annotations

import json
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
TARGET = ROOT / "crates/rsi-eval-demo/src/res1_check.rs"
TEST_ARGS = [
    "test",
    "-p",
    "rsi-eval-demo",
    "--test",
    "res1_check",
    "--test",
    "res1_golden",
    "--offline",
    "--quiet",
]

MUTANTS = [
    {
        "id": "M01-claim-schema-name",
        "description": "wrong CLAIM_SCHEMA constant",
        "old": 'pub const CLAIM_SCHEMA: &str = "res1-claim-1";',
        "new": 'pub const CLAIM_SCHEMA: &str = "res1-claim-2";',
    },
    {
        "id": "M02-judge-advisory-condition",
        "description": "invert advisory-only check",
        "old": "if judge.advisory_only != Some(true) {",
        "new": "if judge.advisory_only == Some(true) {",
    },
    {
        "id": "M03-c4-closed-condition",
        "description": "invert C4 closed check",
        "old": "if claim.family == ClaimFamily::Improvement && claim.declared_grade == Grade::C(4) {",
        "new": "if claim.family == ClaimFamily::Improvement && claim.declared_grade != Grade::C(4) {",
    },
    {
        "id": "M04-grade-family-check",
        "description": "disable grade-family mismatch check",
        "old": "if !claim.declared_grade.matches_family(claim.family) {",
        "new": "if false && !claim.declared_grade.matches_family(claim.family) {",
    },
]


def cargo_command() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    fallback = Path.home() / ".cargo/bin/cargo"
    if fallback.is_file():
        return str(fallback)
    raise SystemExit("cargo not found in PATH or ~/.cargo/bin")


def main() -> int:
    if not TARGET.is_file():
        raise SystemExit(f"target source not found: {TARGET}")
    original = TARGET.read_text(encoding="utf-8")
    cargo = cargo_command()
    results = []
    try:
        for mutant in MUTANTS:
            occurrences = original.count(mutant["old"])
            if occurrences != 1:
                results.append(
                    {
                        "id": mutant["id"],
                        "status": "invalid_mutant",
                        "detail": f"anchor occurs {occurrences} times",
                    }
                )
                continue
            mutated = original.replace(mutant["old"], mutant["new"], 1)
            TARGET.write_text(mutated, encoding="utf-8")
            try:
                proc = subprocess.run(
                    [cargo, *TEST_ARGS],
                    cwd=ROOT,
                    text=True,
                    capture_output=True,
                )
            finally:
                TARGET.write_text(original, encoding="utf-8")
            status = "killed" if proc.returncode != 0 else "survived"
            results.append(
                {
                    "id": mutant["id"],
                    "description": mutant["description"],
                    "status": status,
                    "returncode": proc.returncode,
                }
            )
    finally:
        # Never leave a mutated source behind, including on interrupt.
        if TARGET.read_text(encoding="utf-8") != original:
            TARGET.write_text(original, encoding="utf-8")

    killed = sum(1 for item in results if item["status"] == "killed")
    print(
        json.dumps(
            {
                "tool": "verifier_mutation_audit.py",
                "scope": "implementation-side checker source mutations",
                "claim": "mechanism_demo/diagnostic_only; mutation score is not oracle strength",
                "killed": killed,
                "total": len(results),
                "results": results,
            },
            ensure_ascii=False,
            indent=2,
        )
    )
    return 0 if killed == len(results) and results else 1


if __name__ == "__main__":
    sys.exit(main())
