"""Offline contract tests: no Cloudflare credentials, requests or deployment."""
import base64
import importlib.util
import json
from pathlib import Path
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("uploader", Path(__file__).with_name("upload-worker-candidate.py"))
u = importlib.util.module_from_spec(spec)
spec.loader.exec_module(u)

EXPECTED = "11111111-1111-4111-8111-111111111111"
NEW = "22222222-2222-4222-8222-222222222222"
SHA = "a" * 40
PAYLOAD = {"index.js": b"import './index_bg.wasm';", "index_bg.wasm": b"\0asm"}
MANIFEST = {"candidate_sha": SHA, "worker_sha256": "b" * 64}

class Response:
    def __init__(self, value):
        self.value = value
    def __enter__(self):
        return self
    def __exit__(self, *args):
        return False
    def read(self):
        return json.dumps({"success": True, "result": self.value}).encode()

class FakeAPI:
    def __init__(self, fault=None):
        self.fault = fault
        self.requests = []
        self.latest = EXPECTED
        self.old = {
            "id": EXPECTED, "compatibility_date": "2026-12-10",
            "placement": {"region": "aws:ap-southeast-1"},
            "usage_model": "standard",
            "compatibility_flags": [] if fault == "compatibility" else [u.REQUIRED_COMPATIBILITY_FLAG],
            "bindings": [{"name": n, "type": t, **({"id": n} if t == "hyperdrive" else {})}
                         for n, t in u.REQUIRED.items()] + [
                             {"name": "AUREKA_STAFF_AUTH_PROVIDER", "type": "plain_text", "text": "supabase"},
                             {"name": "AUREKA_MANAGED_USERNAME_ENABLED", "type": "plain_text", "text": "1"},
                             {"name": "AUREKA_QUALITY_READ_ENABLED", "type": "plain_text", "text": "1"},
                         ],
        }
        self.new = None
    def open(self, req, timeout):
        path = req.full_url.split("/workers", 1)[1]
        self.requests.append((req.get_method(), path))
        if path.endswith("/versions/latest"):
            return Response(self.old if self.latest == EXPECTED else self.new)
        if path.endswith("/deployments"):
            return Response({"deployments": [{"id": "changed" if self.fault == "deployment" and self.new else "live"}]})
        if path.endswith("/subdomain"):
            return Response({"enabled": True, "previews_enabled": False})
        if path.endswith("/workers/" + u.NAME):
            return Response({"subdomain": {"previews_enabled": False}})
        if path.endswith("/versions?deploy=false"):
            assert req.get_method() == "POST"
            data = json.loads(req.data)
            assert data["placement"] == self.old["placement"]
            assert all(b["version_id"] == EXPECTED for b in data["bindings"] if b["type"] == "inherit")
            old = {b["name"]: b for b in self.old["bindings"]}
            bindings = [old[b["name"]] if b["type"] == "inherit" else b for b in data["bindings"]]
            self.new = {**self.old, **data, "id": NEW, "bindings": bindings}
            self.latest = NEW
            if self.fault == "binding":
                next(b for b in self.new["bindings"] if b["name"] == "HYPERDRIVE")["id"] = "wrong"
                # Keep the inspected old version immutable, as in the real API.
                self.old["bindings"] = [{**b, **({"id": "HYPERDRIVE"} if b["name"] == "HYPERDRIVE" else {})} for b in self.old["bindings"]]
            if self.fault == "module":
                self.new["modules"][0]["content_base64"] = base64.b64encode(b"changed").decode()
            return Response({"id": NEW})
        if path.endswith("/versions/" + NEW + "?include=modules"):
            return Response(self.new)
        raise AssertionError("Unexpected endpoint: " + path)

class UploaderTests(unittest.TestCase):
    def run_upload(self, fault=None):
        fake = FakeAPI(fault)
        with patch.object(u.urllib.request, "build_opener", return_value=fake):
            u.upload(MANIFEST, PAYLOAD, EXPECTED, "a"*32, "synthetic-token")
        self.assertEqual([p for method, p in fake.requests if method == "POST"],
                         ["/workers/" + u.NAME + "/versions?deploy=false"])
        values = {b["name"]: b.get("text") for b in fake.new["bindings"]}
        self.assertTrue(all(values[k] == "0" for k in u.DISABLED))
        self.assertEqual(values["AUREKA_STAFF_AUTH_PROVIDER"], "supabase")

    def test_both_reviewed_targets(self):
        for target, origin, neon in u.APPROVED_TARGETS:
            m = {"candidate_sha": SHA, "release_authorization": False,
                 "synthetic_origin": False, "frontend_target": target,
                 "api_origin": origin, "neon_auth_url": neon}
            u.verify_provenance(m, SHA)
            for bad in ({"api_origin": "https://evil.invalid"}, {"synthetic_origin": True},
                        {"release_authorization": True}, {"candidate_sha": "f"*40},
                        {"neon_auth_url": "https://other.neon.tech/auth"}, {"frontend_target": []}):
                with self.assertRaises(SystemExit):
                    u.verify_provenance({**m, **bad}, SHA)

    def test_supabase_candidate_provenance(self):
        manifest = {"candidate_sha": SHA, "release_authorization": False,
                    "synthetic_origin": False, "frontend_target": "cloudflare-pages",
                    "api_origin": u.PAGES_ORIGIN, "neon_auth_url": None,
                    "auth_provider": "supabase"}
        u.verify_provenance(manifest, SHA)
        for changes in ({"auth_provider": "neon"}, {"auth_provider": None},
                        {"api_origin": "https://wrong.invalid"},
                        {"neon_auth_url": u.NEON_ORIGIN},
                        {"frontend_target": "github-pages"}):
            with self.assertRaises(SystemExit):
                u.verify_provenance({**manifest, **changes}, SHA)

    def test_reject_missing_runtime_compatibility(self):
        with self.assertRaisesRegex(SystemExit, "Runtime redirect compatibility flag missing"):
            self.run_upload("compatibility")

    def test_exact_inactive_upload(self):
        self.run_upload()

    def test_reject_changed_module(self):
        with self.assertRaisesRegex(SystemExit, "Uploaded module bytes changed"):
            self.run_upload("module")

    def test_reject_changed_deployment(self):
        with self.assertRaisesRegex(SystemExit, "Active deployment changed"):
            self.run_upload("deployment")

if __name__ == "__main__":
    unittest.main()
