import importlib.util
import os
import tarfile
import tempfile
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("pack", Path(__file__).with_name("package-release-candidate.py"))
p = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)


class Candidate(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.pages, self.worker = [self.root / x for x in ("pages", "worker")]
        self.pages.mkdir()
        self.worker.mkdir()
        for n in ("index.html", "page.wasm"):
            (self.pages / n).write_bytes(b"fixture")
        (self.pages / "_headers").write_text("  Content-Security-Policy: connect-src 'self' https://api.aureka.invalid;")
        (self.worker / "worker").mkdir()
        (self.worker / "worker/shim.mjs").write_text("export { default } from '../index.js';")
        (self.worker / "index.js").write_text("import wasm from './index_bg.wasm';")
        (self.worker / "index_bg.wasm").write_bytes(b"fixture")

    def test_same_origin_fixture_manifest_is_synthetic(self):
        origin = "https://aureka-rsudssma.pages.dev"
        self.assertTrue(p.synthetic_origin(origin, "https://fixture.neon.tech/aureka_identity/auth"))
        self.assertTrue(p.synthetic_origin("https://api.aureka.invalid", ""))
        self.assertFalse(p.synthetic_origin(origin, ""))
        self.assertFalse(p.synthetic_origin(origin, "https://auth-example.neon.tech/aureka_identity/auth"))

    def test_expected_origin(self):
        p.validate(p.files(self.pages), p.files(self.worker), "https://api.aureka.invalid")

    def test_same_origin_requires_exact_service_proxy_routes(self):
        origin = "https://aureka-rsudssma.pages.dev"
        (self.pages / "_headers").write_text("  Content-Security-Policy: connect-src 'self' " + origin + ";")
        with self.assertRaisesRegex(ValueError, "proxy missing"):
            p.validate(p.files(self.pages), p.files(self.worker), origin)
        (self.pages / "_worker.js").write_text("export default {};")
        (self.pages / "_routes.json").write_text('{"version":1,"include":["/api","/api/*","/functions/v1","/functions/v1/*","/healthz","/readyz"],"exclude":[]}')
        p.validate(p.files(self.pages), p.files(self.worker), origin)
        (self.pages / "_routes.json").write_text('{"version":1,"include":["/*"],"exclude":[]}')
        with self.assertRaisesRegex(ValueError, "proxy routes"):
            p.validate(p.files(self.pages), p.files(self.worker), origin)
        (self.pages / "_headers").write_text("  Content-Security-Policy: connect-src 'self' https://api.aureka.invalid;")
        with self.assertRaisesRegex(ValueError, "Unexpected Pages service proxy"):
            p.validate(p.files(self.pages), p.files(self.worker), "https://api.aureka.invalid")

    def test_supabase_managed_exact_origin_and_loader(self):
        origin = "https://aureka-rsudssma.pages.dev"
        (self.pages / "_headers").write_text("  Content-Security-Policy: connect-src 'self' " + origin + ";")
        (self.pages / "_worker.js").write_text("export default {};")
        (self.pages / "_routes.json").write_text('{"version":1,"include":["/api","/api/*","/functions/v1","/functions/v1/*","/healthz","/readyz"],"exclude":[]}')
        (self.pages / "index.html").write_text('<script type="module" src="./managed-auth.js"></script>')
        (self.pages / "managed-auth.js").write_text('fetch("/api/v1/managed/supabase-login")')
        p.validate(p.files(self.pages), p.files(self.worker), origin, supabase_managed=True)
        with self.assertRaisesRegex(ValueError, "Unexpected Managed Auth"):
            p.validate(p.files(self.pages), p.files(self.worker), origin)
        with self.assertRaisesRegex(ValueError, "exact same-origin"):
            p.validate(p.files(self.pages), p.files(self.worker), "https://other.invalid", supabase_managed=True)
        (self.pages / "managed-auth.js").write_text("wrong provider")
        with self.assertRaisesRegex(ValueError, "Supabase managed Auth"):
            p.validate(p.files(self.pages), p.files(self.worker), origin, supabase_managed=True)

    def test_bad_origins(self):
        for origin in ("https://other.invalid", "https://host.invalid/path", "http://api.aureka.invalid",
                       "https://user@api.aureka.invalid", "https://api.aureka.invalid:123"):
            with self.subTest(origin=origin), self.assertRaises(ValueError):
                p.validate(p.files(self.pages), p.files(self.worker), origin)

    def test_managed_auth_exact_origin_and_loader(self):
        origin = "https://api.aureka.invalid"
        auth = "https://fixture.neon.tech/aureka_identity/auth"
        (self.pages / "managed-auth.js").write_text("/* synthetic bundle */")
        (self.pages / "index.html").write_text('<script type="module" src="./managed-auth.js"></script>')
        header = self.pages / "_headers"
        header.write_text("  Content-Security-Policy: connect-src 'self' https://api.aureka.invalid https://fixture.neon.tech;")
        p.validate(p.files(self.pages), p.files(self.worker), origin, auth)
        for bad in ("", "https://other.neon.tech/aureka_identity/auth",
                    "https://fixture.neon.tech/aureka_identity/auth?x=1",
                    "https://fixture.neon.tech.evil.invalid/aureka_identity/auth",
                    "https://user@fixture.neon.tech/aureka_identity/auth"):
            with self.subTest(auth=bad), self.assertRaises(ValueError):
                p.validate(p.files(self.pages), p.files(self.worker), origin, bad)
        header.write_text("  Content-Security-Policy: connect-src 'self' https://api.aureka.invalid https://fixture.neon.tech https://extra.invalid;")
        with self.assertRaises(ValueError):
            p.validate(p.files(self.pages), p.files(self.worker), origin, auth)
        header.write_text("  Content-Security-Policy: connect-src 'self' https://api.aureka.invalid https://fixture.neon.tech;")
        (self.pages / "managed-auth.js").unlink()
        with self.assertRaises(ValueError):
            p.validate(p.files(self.pages), p.files(self.worker), origin, auth)
        (self.pages / "managed-auth.js").write_text("/* synthetic bundle */")
        (self.pages / "index.html").write_text("fixture")
        with self.assertRaises(ValueError):
            p.validate(p.files(self.pages), p.files(self.worker), origin, auth)

    def test_symlink_refused(self):
        (self.pages / "link").symlink_to(self.worker / "worker/shim.mjs")
        with self.assertRaises(ValueError):
            p.files(self.pages)

    def test_hidden_build_metadata_never_packaged(self):
        (self.pages / ".stage").mkdir()
        (self.pages / ".stage" / "scratch").write_bytes(b"discard")
        (self.pages / ".tool-metadata").write_bytes(b"discard")
        out = self.root / "visible.tar"
        p.snapshot(out, p.files(self.pages))
        with tarfile.open(out) as tar:
            self.assertEqual(tar.getnames(), ["_headers", "index.html", "page.wasm"])

    def test_worker_package_keeps_parent_modules(self):
        out = self.root / "worker.tar"
        p.snapshot(out, p.files(self.worker))
        with tarfile.open(out) as tar:
            self.assertEqual(tar.getnames(), ["index.js", "index_bg.wasm", "worker/shim.mjs"])

    def test_github_portal_package_has_no_fixture_or_live_auth_assets(self):
        (self.pages / "_headers").unlink()
        (self.pages / ".nojekyll").touch()
        (self.pages / "index.html").write_text(
            '<meta http-equiv="Content-Security-Policy" content="'
            + p.GITHUB_STATIC_CSP + '">'
        )
        prepared = sorted(p.files(self.pages) + [(".nojekyll", self.pages / ".nojekyll")])
        p.validate_github_portal(prepared, p.files(self.worker), p.GITHUB_PORTAL_ORIGIN)
        for bad in ("https://fixture.invalid", "https://aureka-rsudssma.pages.dev"):
            with self.assertRaisesRegex(ValueError, "exact dedicated"):
                p.validate_github_portal(prepared, p.files(self.worker), bad)
        with self.assertRaisesRegex(ValueError, "no Neon Auth fixture"):
            p.validate_github_portal(prepared, p.files(self.worker), p.GITHUB_PORTAL_ORIGIN,
                                     "https://fixture.neon.tech/aureka_identity/auth")
        (self.pages / "managed-auth.js").write_text("fixture")
        with self.assertRaisesRegex(ValueError, "Unexpected live integration"):
            p.validate_github_portal(sorted(p.files(self.pages) + [(".nojekyll", self.pages / ".nojekyll")]),
                                     p.files(self.worker), p.GITHUB_PORTAL_ORIGIN)

    def test_staff_portal_in_exact_worker_archive(self):
        portal = self.root / "portal"
        portal.mkdir()
        (portal / "worker.mjs").write_text("export default {};")
        (portal / "wrangler.toml").write_text('workers_dev = false')
        packed = p.include_staff_portal(p.files(self.worker), portal)
        out = self.root / "staff-worker.tar"
        p.snapshot(out, packed)
        with tarfile.open(out) as tar:
            self.assertIn("portal/worker.mjs", tar.getnames())
            self.assertIn("portal/wrangler.toml", tar.getnames())
        (portal / "unexpected.txt").write_text("unexpected")
        with self.assertRaisesRegex(ValueError, "Unexpected staff portal"):
            p.include_staff_portal(p.files(self.worker), portal)

    def test_worker_without_compatibility_shim(self):
        (self.worker / "worker/shim.mjs").unlink()
        p.validate(p.files(self.pages), p.files(self.worker), "https://api.aureka.invalid")

    def test_worker_missing_root_entrypoint_refused(self):
        (self.worker / "index.js").unlink()
        with self.assertRaisesRegex(ValueError, "entrypoint"):
            p.validate(p.files(self.pages), p.files(self.worker), "https://api.aureka.invalid")

    def test_worker_missing_root_wasm_refused(self):
        (self.worker / "index_bg.wasm").unlink()
        with self.assertRaisesRegex(ValueError, "module graph"):
            p.validate(p.files(self.pages), p.files(self.worker), "https://api.aureka.invalid")

    def test_worker_wrong_wasm_import_refused(self):
        (self.worker / "index.js").write_text("import wasm from './wrong.wasm';")
        with self.assertRaisesRegex(ValueError, "canonical WASM"):
            p.validate(p.files(self.pages), p.files(self.worker), "https://api.aureka.invalid")

    def test_worker_legacy_only_refused(self):
        (self.worker / "index.js").unlink()
        (self.worker / "index_bg.wasm").unlink()
        (self.worker / "worker/shim.mjs").write_text("import wasm from './index.wasm';")
        (self.worker / "worker/index.wasm").write_bytes(b"fixture")
        with self.assertRaises(ValueError):
            p.validate(p.files(self.pages), p.files(self.worker), "https://api.aureka.invalid")

    def test_worker_size_gate(self):
        (self.worker / "index_bg.wasm").write_bytes(b"x" * 3_000_000)
        with self.assertRaises(ValueError):
            p.validate(p.files(self.pages), p.files(self.worker), "https://api.aureka.invalid")

    def test_archive_reproducible_and_immutable(self):
        a, b = self.root / "a.tar", self.root / "b.tar"
        first = p.snapshot(a, p.files(self.pages))
        os.utime(self.pages / "index.html", (45, 45))
        self.assertEqual(first, p.snapshot(b, p.files(self.pages)))
        with tarfile.open(a) as tar:
            self.assertEqual(tar.getnames(), ["_headers", "index.html", "page.wasm"])
            self.assertEqual(tar.extractfile("index.html").read(), b"fixture")
        with self.assertRaises(FileExistsError):
            p.snapshot(a, p.files(self.pages))


if __name__ == "__main__":
    unittest.main()
