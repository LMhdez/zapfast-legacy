#!/usr/bin/env python3
"""Offline T03 authenticated session isolation and Signal contract checks."""
import sys
sys.dont_write_bytecode = True
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ZFL_LIVE = ROOT / "native" / "abi" / "zfl_live.rs"
IDENTITY_RS = ROOT / "native" / "archive" / "zfl_archive_identity.rs"
IDENTITY_SH = ROOT / "scripts" / "host-checks" / "identity.sh"
WORKFLOW_P69 = ROOT / ".github" / "workflows" / "zapfast-p69-identity.yml"
WORKFLOW_P43 = ROOT / ".github" / "workflows" / "zapfast-p43.yml"


class SessionIsolationTests(unittest.TestCase):
    """P0-03: separate session store, no overwrite on pair, no QR on resume."""

    def test_zfl_live_open_isolation_guards(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            'p.file_name().and_then(|s|s.to_str())!=Some("zfl-session.sqlite")',
            "create_new(true).mode(0o600).open(p)",
            "probe_session_db_status(p)",
            "SessionDbStatus::Paired",
            'cause:"qr_required_unpaired"',
            "should_enable_auto_reconnect",
            "client.set_auto_reconnect(false);",
            "NoiseCertPolicy::Strict",
        ):
            self.assertIn(snippet, live, f"Missing session isolation guard: {snippet}")

    def test_identity_auth_constant_time_and_no_fallback(self):
        ident = IDENTITY_RS.read_text()
        for snippet in (
            "use subtle::ConstantTimeEq;",
            "row.archive_id.as_slice().ct_eq(id.as_slice())",
            "row.tag.as_slice().ct_eq(tag.as_slice())",
            "abi_provision_resume_are_distinct",
            "provisioning_refuses_existing_unknown_entry",
        ):
            self.assertIn(snippet, ident, f"Missing archive identity guard: {snippet}")

    def test_offline_session_isolation_contract_wired(self):
        live = ZFL_LIVE.read_text()
        self.assertIn("pub(crate) fn offline_session_isolation_contract(root: &Path) -> bool", live)
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_session_isolation_contract(root)", text, label)
            self.assertIn("session_isolation", text, label)


class SignalContractTests(unittest.TestCase):
    """P1-01: bidirectional fresh sessions, tamper invariance, OOO, duplicate detection."""

    def test_p43_signal_extraction_preserved(self):
        p43 = WORKFLOW_P43.read_text()
        for snippet in (
            "baseline_dm_ping_pong",
            "failed_mac_must_not_advance_receiver_chain",
            "out_of_order_within_chain",
            "SignalProtocolError::DuplicatedMessage",
        ):
            self.assertIn(snippet, p43, f"Missing P1.1 contract in zapfast-p43.yml: {snippet}")

    def test_offline_signal_session_contract_wired(self):
        live = ZFL_LIVE.read_text()
        self.assertIn("pub(crate) fn offline_signal_session_contract() -> bool", live)
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_signal_session_contract()", text, label)
            self.assertIn("signal_session", text, label)
        subprocess.run(
            ["python3", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )


if __name__ == "__main__":
    unittest.main(verbosity=2)
