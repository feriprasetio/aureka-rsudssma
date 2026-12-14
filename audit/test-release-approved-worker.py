"""Synthetic version promotion tests. No credentials or network."""
import copy
import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location("release", Path(__file__).with_name("release-approved-worker.py"))
r = importlib.util.module_from_spec(spec)
spec.loader.exec_module(r)
OLD = "11111111-1111-4111-8111-111111111111"
NEW = "22222222-2222-4222-8222-222222222222"
M = {"candidate_sha": "a"*40, "worker_sha256": "b"*64}
PAYLOAD = {"index.js": b"import './index_bg.wasm';", "index_bg.wasm": b"\0asm"}

class Fake:
    def __init__(self, fault=None):
        self.fault = fault
        self.live = {"id": "live", "versions": [{"version_id": OLD, "percentage": 100}]}
        self.latest = OLD
        self.old = {"id": OLD, "compatibility_date": "2026-12-10",
                    "compatibility_flags": [r.u.REQUIRED_COMPATIBILITY_FLAG],
                    "placement": {"region": "aws:ap-southeast-1"},
                    "bindings": [{"name": k, "type": v} for k,v in r.u.REQUIRED.items()]}
        self.new = None
        self.posts = []
    def __call__(self, path, data=None):
        if path.endswith("/deployments"):
            if data is not None:
                self.posts.append(path)
                self.live = {"id": "new", "versions": data["versions"]}
            return copy.deepcopy({"deployments": [self.live]}) if data is None else {}
        if path.endswith("/subdomain"):
            return {"enabled": True, "previews_enabled": False}
        if path.endswith("/versions/latest"):
            return {"id": self.latest}
        if path.endswith("/versions/" + OLD):
            return copy.deepcopy(self.old)
        if path.endswith("/versions?deploy=false"):
            self.posts.append(path)
            assert all(x["version_id"] == OLD for x in data["bindings"])
            self.new = {**copy.deepcopy(data), "id": NEW, "bindings": copy.deepcopy(self.old["bindings"])}
            if self.fault == "binding":
                self.new["bindings"][0]["type"] = "plain_text"
            if self.fault == "module":
                self.new["modules"][0]["content_base64"] = "eA=="
            self.latest = NEW
            return {"id": NEW}
        if path.endswith("/versions/" + NEW + "?include=modules"):
            return copy.deepcopy(self.new)
        raise AssertionError(path)

class TestPromotion(unittest.TestCase):
    def test_exact_bytes_and_bindings_before_activation(self):
        api = Fake()
        self.assertEqual(r.promote(api, M, PAYLOAD, OLD, OLD)["active_version"], NEW)
        self.assertEqual(api.posts, ["/workers/" + r.u.NAME + "/versions?deploy=false", "/scripts/" + r.u.NAME + "/deployments"])
    def test_reject_binding_or_module_drift_without_activation(self):
        for fault in ("binding", "module"):
            api = Fake(fault)
            with self.assertRaises(SystemExit):
                r.promote(api, M, PAYLOAD, OLD, OLD)
            self.assertEqual(api.posts, ["/workers/" + r.u.NAME + "/versions?deploy=false"])
    def test_stale_version_refuses_any_write(self):
        api = Fake()
        with self.assertRaises(SystemExit):
            r.promote(api, M, PAYLOAD, OLD, NEW)
        self.assertEqual(api.posts, [])

if __name__ == "__main__":
    unittest.main()
