"""Unit tests for the Free Council plugin's thin argv/file backend."""

from __future__ import annotations

import importlib.util
import json
import stat
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
MODULE_PATH = HERE.parent / "dashboard" / "plugin_api.py"


def load_module():
    spec = importlib.util.spec_from_file_location("free_council_plugin_api", MODULE_PATH)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = mod
    spec.loader.exec_module(mod)
    return mod


FAKE_FC = r'''#!/usr/bin/env python3
import json, sys
args = sys.argv[1:]
with open(TRACE, "a", encoding="utf-8") as fh:
    fh.write(json.dumps(["free-council", *args]) + "\n")
if args == ["--version"]:
    print("free-council 0.3.0")
elif args == ["seats", "list"]:
    print("Seats: 1 ready of 2 providers")
elif args == ["daily"]:
    print("Free Council refresh — today")
else:
    print("ok")
'''


class FreeCouncilApiTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.home = Path(self.tmp.name)
        self.mod = load_module()
        self.trace = self.home / "trace.jsonl"
        script = self.home / "fake-free-council"
        script.write_text(
            "#!/usr/bin/env python3\nTRACE = " + repr(str(self.trace)) + "\n" + FAKE_FC.split("\n", 1)[1],
            encoding="utf-8",
        )
        script.chmod(script.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
        self.mod._home = lambda: self.home
        self.mod._bin = lambda name: str(script) if name == "free-council" else None

    def tearDown(self):
        self.tmp.cleanup()

    def calls(self):
        if not self.trace.exists():
            return []
        return [json.loads(line) for line in self.trace.read_text(encoding="utf-8").splitlines() if line.strip()]

    def test_health_and_daily(self):
        h = self.mod.health()
        self.assertTrue(h["ok"])
        self.assertEqual(h["version"], "free-council 0.3.0")
        out = self.mod.daily()
        self.assertTrue(out["ok"])
        self.assertIn("Free Council refresh", out["text"])
        self.assertEqual(self.calls()[-1], ["free-council", "daily"])

    def test_seats_reads_json_and_digest(self):
        d = self.home / ".hermes" / "free-council"
        d.mkdir(parents=True)
        (d / "seats.json").write_text(json.dumps([{"provider": "openrouter", "ready": True, "models": ["m1"]}]), encoding="utf-8")
        (d / "state.json").write_text(json.dumps({"last_refresh": "2026-12-18", "refresh_count": 3}), encoding="utf-8")
        (d / "today.md").write_text("# Today\n", encoding="utf-8")
        out = self.mod.seats()
        self.assertTrue(out["ok"])
        self.assertEqual(out["seats"][0]["provider"], "openrouter")
        self.assertEqual(out["state"]["refresh_count"], 3)
        self.assertEqual(out["today_md"], "# Today\n")
        self.assertEqual(self.calls()[-1], ["free-council", "seats", "list"])

    def test_receipts_newest_first(self):
        root = self.home / ".hermes" / "free-council" / "receipts"
        root.mkdir(parents=True)
        a = root / "a.json"
        b = root / "b.json"
        a.write_text(json.dumps({"q": "a"}), encoding="utf-8")
        b.write_text(json.dumps({"q": "b"}), encoding="utf-8")
        import os
        os.utime(a, (1000, 1000))
        os.utime(b, (2000, 2000))
        out = self.mod.receipts()
        self.assertTrue(out["ok"])
        self.assertEqual([r["name"] for r in out["receipts"]], ["b.json", "a.json"])
        self.assertEqual(out["receipts"][0]["data"]["q"], "b")


if __name__ == "__main__":
    unittest.main()
