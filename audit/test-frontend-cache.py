"""Verify exact cache rules and CSP regeneration without deploying."""
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HOOK = Path(__file__).resolve().parents[1] / "apps/web/write-csp.py"


class CacheRules(unittest.TestCase):
    def test_static_only_and_idempotent_verification(self):
        html = """<script type="module">
import init from '/aureka-web-0123456789abcdef.js';
init({module_or_path:'/aureka-web-fedcba9876543210_bg.wasm'});
dispatchEvent(new CustomEvent("TrunkApplicationStarted"));
</script>
<link rel="stylesheet" href="/style-0123456789abcdef.css">
<script src="./theme-init.js"></script>"""
        outputs = []
        for _ in range(2):
            with tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                (root / "index.html").write_text(html)
                (root / "_headers").write_text("/*\n  X-Content-Type-Options: nosniff\n")
                env = dict(os.environ, TRUNK_PROFILE="release", TRUNK_STAGING_DIR=tmp,
                           AUREKA_VERIFY_PAGES_CSP="1", AUREKA_API_ORIGIN="", AUREKA_NEON_AUTH_URL="")
                subprocess.run([sys.executable, str(HOOK)], env=env, check=True)
                outputs.append((root / "_headers").read_text())
        self.assertEqual(outputs[0], outputs[1])
        rules = outputs[0]
        for name in ("aureka-web-0123456789abcdef.js", "aureka-web-fedcba9876543210_bg.wasm",
                     "style-0123456789abcdef.css"):
            self.assertIn(f"/{name}\n  Cache-Control: public, max-age=31536000, immutable", rules)
        for name in ("/", "/index.html", "/theme-init.js", "/managed-auth.js", "/models/nara-mascot.glb"):
            self.assertIn(f"\n{name}\n  Cache-Control: no-cache, must-revalidate", rules)
        self.assertEqual(rules.count("Content-Security-Policy:"), 1)
        self.assertNotIn("/api/", rules)


if __name__ == "__main__":
    unittest.main()
