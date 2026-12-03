#!/usr/bin/env python3
"""Fail-closed structural guard for AGY preparation; no device/network access."""
import argparse
import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
STATE = "agy/readiness.json"
PLAN = "docs/agy-readiness-plan.md"
PROTECTED = (PLAN, "agy/validate_readiness.py", "agy/test_readiness.py",
             ".github/workflows/agy-readiness.yml")
BOOTSTRAP = "6a96a5783add3eca8839832a484572170c9413c3"
IDS = ("G0.1", "G0.2", "G0.3", "G0.4", "G1.1", "G1.2", "G1.3",
       "G2.1", "G2.2", "G3.1", "G3.2", "G3.3", "G4.1", "G4.2",
       "G5.1", "G5.2", "G5.3", "G6.1", "G6.2")
META = {"plan": "AGY-PREP-01", "integration_pr": 3,
        "prep_branch": "prep/agy-oneshot"}
SHA = re.compile(r"[0-9a-f]{40}")
PREFIX = "https://github.com/LMhdez/zapfast-legacy/"
PIN = re.compile(re.escape(PREFIX) + r"(commit|tree|blob)/([0-9a-f]{40})(?:/([A-Za-z0-9_.\-/]+))?")
SUPPLEMENT = re.compile(re.escape(PREFIX) + r"(?:pull|actions/runs)/[1-9][0-9]*")

def require(ok, message):
    if not ok:
        raise ValueError(message)

def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True,
                                   stderr=subprocess.DEVNULL).strip()

def exists(sha, path=None):
    if git("cat-file", "-t", sha) != "commit":
        return False
    return path is None or git("cat-file", "-t", sha + ":" + path) == "blob"

def check_evidence(ref, lookup):
    require(isinstance(ref, str), "non-string evidence")
    m = PIN.fullmatch(ref)
    if m:
        kind, sha, path = m.groups()
        require((kind == "blob") == (path is not None), "invalid permalink path")
        require(path is None or all(p not in ("", ".", "..") for p in path.split("/")),
                "invalid path component")
        require(lookup(sha, path), "missing Git object: " + ref)
        return True
    require(SUPPLEMENT.fullmatch(ref) is not None, "unrecognized/unpinned reference: " + ref)
    return False

def validate(data, lookup=exists):
    require(isinstance(data, dict), "state must be object")
    require(set(data) == set(META) | {"baseline", "decision", "next_step", "steps", "observed_blockers"},
            "unexpected or absent state fields")
    require(all(data.get(k) == v for k, v in META.items()), "wrong plan/repository metadata")
    require(isinstance(data["baseline"], str) and SHA.fullmatch(data["baseline"])
            and lookup(data["baseline"]), "invalid/missing baseline")
    steps = data["steps"]
    require(isinstance(steps, list) and all(isinstance(s, dict) for s in steps)
            and tuple(s.get("id") for s in steps) == IDS, "step inventory/order changed")
    first = None
    for s in steps:
        status = s.get("status")
        require(status in ("PENDING", "BLOCKED", "PASS"), "invalid status")
        require(set(s) == ({"id", "status", "evidence", "reason"} if status == "BLOCKED"
                           else {"id", "status", "evidence"}), "unexpected step fields")
        ev = s["evidence"]
        require(isinstance(ev, list), "evidence must be a list")
        pinned = [check_evidence(ref, lookup) for ref in ev]
        if status == "PASS":
            require(first is None, "PASS after unmet step: " + s["id"])
            require(any(pinned), "PASS without immutable Git evidence: " + s["id"])
        else:
            if first is None:
                first = s["id"]
            else:
                require(status == "PENDING" and not ev, "work recorded beyond first unmet step")
            if status == "BLOCKED":
                require(isinstance(s["reason"], str) and bool(s["reason"].strip()), "missing blocker reason")
            else:
                require(not ev, "PENDING may not carry evidence")
    blockers = data["observed_blockers"]
    require(isinstance(blockers, list) and all(isinstance(b, str) and b.strip() for b in blockers),
            "invalid blocker list")
    require(data["next_step"] == first, "next_step does not match first unmet step")
    require(data["decision"] == ("GO" if first is None and not blockers else "NO-GO"),
            "invalid readiness decision")
    require(first is not None or not blockers, "all steps PASS with unresolved blockers")
    return first

def transition(previous, current, lookup=exists):
    first = validate(previous, lookup)
    validate(current, lookup)
    require(previous["baseline"] == current["baseline"], "baseline change requires reviewed migration")
    for old, new in zip(previous["steps"], current["steps"]):
        if old["id"] != first:
            require(old == new, "changed step outside current step: " + old["id"])
        elif old["status"] == "BLOCKED" and new["status"] == "PENDING":
            raise ValueError("blocked step must retain reason or pass with evidence")
    if first is None:
        require(previous == current, "GO is terminal")
    return current["next_step"]

def load(text):
    def pairs(items):
        d = {}
        for k, v in items:
            require(k not in d, "duplicate JSON key: " + k)
            d[k] = v
        return d
    return json.loads(text, object_pairs_hook=pairs)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--previous", help="previous push commit; validates one transition")
    args = parser.parse_args()
    try:
        current = load((ROOT / STATE).read_text())
        first = validate(current)
        if args.previous:
            require(SHA.fullmatch(args.previous) is not None, "invalid previous commit")
            git("merge-base", "--is-ancestor", args.previous, "HEAD")
            previous = load(git("show", args.previous + ":" + STATE))
            if args.previous == BOOTSTRAP:
                # The single operator-approved insertion of G0.4, no progress advance.
                require(first == "G0.4" and current["decision"] == "NO-GO",
                        "bootstrap may only insert pending G0.4")
                require(current["baseline"] == previous["baseline"], "bootstrap baseline changed")
                expected = previous["steps"]
                actual = [s for s in current["steps"] if s["id"] != "G0.4"]
                require([(s["id"], s["status"]) for s in actual] ==
                        [(s["id"], s["status"]) for s in expected], "bootstrap altered progress")
            else:
                for path in PROTECTED:
                    require(git("show", args.previous + ":" + path) ==
                            (ROOT / path).read_text().strip(), "protected file changed: " + path)
                transition(previous, current)
        print("PASS: readiness structure; next=" + (first or "NONE") + "; " + current["decision"])
        return 0
    except (ValueError, KeyError, TypeError, OSError, subprocess.CalledProcessError) as exc:
        print("FAIL: readiness guard: " + str(exc))
        return 1

if __name__ == "__main__":
    raise SystemExit(main())
