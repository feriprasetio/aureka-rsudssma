import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location(
    "preflight", Path(__file__).with_name("provider-config-preflight.py")
)
p = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)


def complete():
    return {
        "pages": {"production_branch": "main", "verified_production_artifact": True},
        "worker": {
            "provider_order": p.PROVIDERS,
            "secret_names": list(p.SECRET_NAMES),
            "approved_https_origin_verified": True,
            "readiness_connection_verified": True,
            "hyperdrive_bindings": {b: b.lower() for b in p.ROLES},
        },
        "hyperdrive_configs": {b.lower(): {"role": r, "caching_disabled": True,
                                           "validated_tls": True}
                               for b, r in p.ROLES.items()},
        "neon": {r: {"login": True, "connect": True, "elevated": False}
                 for r in p.ROLES.values()},
    }


class Preflight(unittest.TestCase):
    def test_complete_is_only_a_configuration_match(self):
        self.assertTrue(all(p.findings(complete()).values()))

    def test_missing_input_fails_closed(self):
        self.assertFalse(any(p.findings({}).values()))

    def test_owner_wrong_role_rejected(self):
        s = complete()
        s["hyperdrive_configs"]["hyperdrive"]["role"] = "neondb_owner"
        self.assertFalse(p.findings(s)["CF-01/HYPERDRIVE"])

    def test_duplicate_and_no_login_rejected(self):
        s = complete()
        s["worker"]["hyperdrive_bindings"]["NARA_HYPERDRIVE"] = "hyperdrive"
        s["neon"]["aureka_native_auth_runtime"]["login"] = False
        r = p.findings(s)
        for key in ("HYPERDRIVE", "NARA_HYPERDRIVE", "AUTH_HYPERDRIVE"):
            self.assertFalse(r["CF-01/" + key])

    def test_keys_do_not_authorize_connection_or_pages(self):
        s = complete()
        s["pages"] = {"production_branch": "main"}
        s["worker"]["readiness_connection_verified"] = False
        r = p.findings(s)
        self.assertTrue(r["CF-07"])
        self.assertFalse(r["CF-04"])
        self.assertFalse(r["DB-10"])

    def test_non_main_and_cache_rejected(self):
        s = complete()
        s["pages"]["production_branch"] = "preview"
        s["hyperdrive_configs"]["hyperdrive"]["caching_disabled"] = False
        self.assertFalse(p.findings(s)["CF-04"])
        self.assertFalse(p.findings(s)["CF-01/HYPERDRIVE"])


if __name__ == "__main__":
    unittest.main()
