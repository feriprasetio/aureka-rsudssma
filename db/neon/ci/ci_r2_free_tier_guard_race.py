"""Race two transactions against the last Class A slot in local CI only."""
from concurrent.futures import ThreadPoolExecutor
import subprocess

def run(sql):
    return subprocess.check_output(
        ["psql", "-XAt", "-h", "127.0.0.1", "-U", "aureka_ci",
         "-d", "aureka_synthetic", "-v", "ON_ERROR_STOP=1", "-c", sql],
        text=True,
    ).strip()

with ThreadPoolExecutor(max_workers=2) as executor:
    results = list(executor.map(
        lambda _: run("SELECT allowed FROM aureka_r2_quota.reserve('list',0)"),
        range(2),
    ))
assert sorted(results) == ["f", "t"], results
assert run("SELECT class_a FROM aureka_r2_quota.account_guard") == "900000"
print("R2 free-tier quota: concurrent last-slot reservation passed")
