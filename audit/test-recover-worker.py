"""Offline assertions for the separately authorized recovery lane."""
import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location("recovery", Path(__file__).with_name("recover-worker.py"))
r = importlib.util.module_from_spec(spec)
spec.loader.exec_module(r)
SHA = "a" * 40
BASE = "11111111-1111-4111-8111-111111111111"
PAYLOAD = {"index.js": b"import './index_bg.wasm';", "index_bg.wasm": b"\0asm"}


class RecoveryTests(unittest.TestCase):
    def old(self):
        items = [{"name": k, "type": t, **({"id": r.rel.HYPERDRIVES[k][0]} if k in r.rel.HYPERDRIVES else {})}
                 for k, t in r.u.REQUIRED.items()]
        items += [{"name": "AUREKA_STAFF_AUTH_PROVIDER", "type": "plain_text", "text": "supabase"},
                  {"name": "AUREKA_MANAGED_AUTH_ENABLED", "type": "plain_text", "text": "1"},
                  {"name": "RECOVERY_SECRET", "type": "secret_text"}]
        return {"compatibility_date": "2026-12-10", "compatibility_flags": [r.u.REQUIRED_COMPATIBILITY_FLAG],
                "bindings": items}

    def test_no_activation_or_binding_change(self):
        old = self.old()
        m = r.metadata(old, PAYLOAD, BASE, SHA)
        self.assertEqual(set(r.rel.bindings(old)), {b["name"] for b in m["bindings"]})
        self.assertTrue(all(b["type"] == "inherit" and b["version_id"] == BASE for b in m["bindings"]))
        new = {**old, **m, "bindings": old["bindings"]}
        r.verify_uploaded(old, new, PAYLOAD, SHA)

    def test_reject_flag_change(self):
        old = self.old()
        m = r.metadata(old, PAYLOAD, BASE, SHA)
        new = {**old, **m, "bindings": [dict(b) for b in old["bindings"]]}
        new["bindings"].append({"name": "AUREKA_SUPABASE_MANAGED_LOGIN_ENABLED", "type": "plain_text", "text": "1"})
        with self.assertRaisesRegex(RuntimeError, "bindings or flags changed"):
            r.verify_uploaded(old, new, PAYLOAD, SHA)


if __name__ == "__main__":
    unittest.main()
