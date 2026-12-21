"""Offline release safety tests. No credentials, network or deployment."""
import base64
import importlib.util
import io
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("release", Path(__file__).with_name("release-cloudflare.py"))
r = importlib.util.module_from_spec(spec)
spec.loader.exec_module(r)
SHA = "a" * 40
BASE = "11111111-1111-4111-8111-111111111111"
PAYLOAD = {"index.js": b"import './index_bg.wasm';", "index_bg.wasm": b"\0asm"}


def old_version():
    old = {"compatibility_date": "2026-12-10", "compatibility_flags": [r.u.REQUIRED_COMPATIBILITY_FLAG],
           "placement": {"region": "aws:ap-southeast-1"},
           "bindings": [{"name": k, "type": t, **({"id": r.HYPERDRIVES[k][0]} if k in r.HYPERDRIVES else {})}
                        for k, t in r.u.REQUIRED.items()]}
    old["bindings"] += [{"name": "AUREKA_STAFF_AUTH_PROVIDER", "type": "plain_text", "text": "supabase"},
                        {"name": "RECOVERY_SECRET", "type": "secret_text"}]
    return old


def tar_bytes(entries):
    out = io.BytesIO()
    with tarfile.open(fileobj=out, mode="w") as t:
        for name, data in entries:
            info = tarfile.TarInfo(name)
            info.size = len(data)
            t.addfile(info, io.BytesIO(data))
    return out.getvalue()


class ReleaseSafety(unittest.TestCase):
    def test_uses_explicit_active_version_and_preserves_secrets(self):
        old = old_version()
        m = r.metadata(old, PAYLOAD, BASE, SHA)
        inherited = {b["name"]: b for b in m["bindings"] if b["type"] == "inherit"}
        self.assertEqual(inherited["RECOVERY_SECRET"]["version_id"], BASE)
        self.assertEqual(inherited["MANAGED_AUTH_HYPERDRIVE"]["version_id"], BASE)
        self.assertEqual(m["placement"], old["placement"])
        flags = {b["name"]: b["text"] for b in m["bindings"] if b["type"] == "plain_text"}
        self.assertEqual(flags, r.FLAGS)

    def test_clinical_binding_preflight(self):
        old = old_version()
        bindings = old["bindings"]
        bindings.append({"type": "plain_text", "name": "AUREKA_QUALITY_CATALOG_ENABLED", "text": "1"})
        with self.assertRaisesRegex(RuntimeError, "rate limiter"):
            r.verify_origin(None, old)
        bindings.append({"type": "ratelimit", "name": "CATALOG_RATE_LIMITER"})
        with self.assertRaisesRegex(RuntimeError, "clinical Hyperdrive"):
            r.verify_origin(None, old)
        bindings.append({"type": "hyperdrive", "name": "WORKSHEET_HYPERDRIVE", "id": "a"*32})
        expected = dict(r.HYPERDRIVES.values())
        expected["a"*32] = "aureka_worksheet_runtime"

        class Fake:
            cached = False

            def call(self, path):
                hid = path.split("/")[-1]
                return {"origin": {"host": r.APPROVED_DB_HOST,
                                   "database": "neondb", "user": expected[hid]},
                        "caching": {"disabled": not self.cached}, "mtls": {"sslmode": "verify-full"}}

        fake = Fake()
        r.verify_origin(fake, old)
        fake.cached = True
        with self.assertRaisesRegex(RuntimeError, "origin configuration"):
            r.verify_origin(fake, old)
        fake.cached = False
        expected["a"*32] = "aureka_managed_auth_runtime"
        with self.assertRaisesRegex(RuntimeError, "origin configuration"):
            r.verify_origin(fake, old)

    def test_refuses_wrong_hyperdrive(self):
        old = old_version()
        next(b for b in old["bindings"] if b["name"] == "HYPERDRIVE")["id"] = "wrong"
        with self.assertRaisesRegex(RuntimeError, "Hyperdrive binding mismatch"):
            r.metadata(old, PAYLOAD, BASE, SHA)

    def test_refuses_wrong_provider(self):
        old = old_version()
        next(b for b in old["bindings"] if b["name"] == "AUREKA_STAFF_AUTH_PROVIDER")["text"] = "firebase"
        with self.assertRaisesRegex(RuntimeError, "Existing provider"):
            r.metadata(old, PAYLOAD, BASE, SHA)

    def test_uploaded_exact_modules_and_bindings(self):
        old = old_version()
        m = r.metadata(old, PAYLOAD, BASE, SHA)
        old_by_name = r.bindings(old)
        new = {**old, **m, "bindings": [old_by_name[b["name"]] if b["type"] == "inherit" else b for b in m["bindings"]]}
        r.verify_uploaded(old, new, PAYLOAD, SHA)
        new["modules"][0]["content_base64"] = base64.b64encode(b"modified").decode()
        with self.assertRaisesRegex(RuntimeError, "module bytes"):
            r.verify_uploaded(old, new, PAYLOAD, SHA)

    def test_no_traversal_or_duplicate(self):
        for entries in ([("../escape", b"x")], [("/escape", b"x")], [("a", b"x"), ("a", b"y")]):
            with tempfile.TemporaryDirectory() as d, self.assertRaisesRegex(RuntimeError, "Unsafe"):
                r.unpack_pages(tar_bytes(entries), Path(d), SHA)

    def test_requires_exact_pages_marker(self):
        files = [(n, b"x") for n in ("index.html", "_worker.js", "_routes.json", "_headers")]
        files += [("managed-auth.js", b"/api/v1/managed/supabase-login"), ("aureka-build.txt", SHA.encode())]
        with tempfile.TemporaryDirectory() as d:
            r.unpack_pages(tar_bytes(files), Path(d), SHA)
        with tempfile.TemporaryDirectory() as d, self.assertRaisesRegex(RuntimeError, "marker mismatch"):
            r.unpack_pages(tar_bytes(files), Path(d), "b" * 40)

    def test_refuses_split_deployment(self):
        with self.assertRaisesRegex(RuntimeError, "split deployment"):
            r.active_version({"versions": [{"version_id": BASE, "percentage": 50}]})


if __name__ == "__main__":
    unittest.main()
