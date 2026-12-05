#!/usr/bin/env python3
"""Run the required non-mutating AGY qualification tests and attest their IDs."""
from collections import Counter
import json
import sys
import unittest

REQUIRED = (
    "test_readiness.Guard.test_repo_offline_engineering_evidence_has_no_duplicate_keys",
    *(f"test_ci_global.GlobalCI.test_{name}" for name in (
        "exact", "offline_branch_exact", "fix_audit_branch_exact",
        "offline_branch_does_not_authorize_arbitrary_refs", "wrong_attempt", "wrong_branch",
        "wrong_sha", "skipped_step", "failure", "incomplete", "wrong_bytes",
        "extra_zip_member", "expired", "import_replay", "residual_requires_exact_test_results",
    )),
    "test_fix_audit_evidence.AuditEvidence.test_exact_backlog_and_trace",
    "test_fix_audit_evidence.AuditEvidence.test_duplicate_and_misassigned_ids_fail",
    "test_qualify_residual.QualificationPolicy.test_fails_missing_skipped_or_failed",
)
MARKER = b"AGY REQUIRED REGRESSIONS "


class Result(unittest.TextTestResult):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        self.passed = []

    def addSuccess(self, test):
        super().addSuccess(test)
        self.passed.append(test.id())


def qualified(suite, required, stream):
    result = unittest.TextTestRunner(stream=stream, verbosity=2, resultclass=Result).run(suite)
    if (not required or not result.wasSuccessful() or result.skipped or result.expectedFailures
            or result.testsRun != len(required) or Counter(result.passed) != Counter(required)
            or len(set(required)) != len(required)):
        raise ValueError("AGY required test inventory did not pass exactly once")
    return sorted(result.passed)


def evidence_from_log(log):
    matches = [line[len(MARKER):] for line in log.splitlines() if line.startswith(MARKER)]
    if len(matches) != 1 or json.loads(matches[0]) != sorted(REQUIRED):
        raise ValueError("global log missing exact AGY required test results")
    return sorted(REQUIRED)


def main():
    loader = unittest.TestLoader()
    try:
        passed = qualified(loader.loadTestsFromNames(REQUIRED), REQUIRED, sys.stdout)
    except ValueError as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        return 1
    print(MARKER.decode("ascii") + json.dumps(passed), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
