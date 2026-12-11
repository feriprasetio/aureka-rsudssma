#!/usr/bin/env bash
# Chromium's Ubuntu dependencies never require the optional Microsoft mirror.
# Keep signed Ubuntu sources and restore any isolated vendor-only source.
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == true && "${RUNNER_ENVIRONMENT:-}" == github-hosted ]]
[[ -n "${RUNNER_TEMP:-}" && $# == 1 && -x "$1" ]]
source /etc/os-release
[[ "$ID" == ubuntu && "$VERSION_ID" == 24.04 ]]

vendor="$(mktemp -d "$RUNNER_TEMP/aureka-apt.XXXXXX")"
restore() {
  local f
  shopt -s nullglob
  for f in "$vendor"/*; do sudo mv -- "$f" "/etc/apt/sources.list.d/${f##*/}"; done
  rmdir -- "$vendor"
}
trap restore EXIT

targets="$vendor/.targets"
python3 - /etc/apt/sources.list.d >"$targets" <<'PY'
import re
import sys
from pathlib import Path

for source in sorted(Path(sys.argv[1]).iterdir()):
    if (source.suffix not in (".list", ".sources")
            or not re.fullmatch(r"[A-Za-z0-9_.-]+", source.name)
            or source.is_symlink() or not source.is_file()):
        continue
    lines = [line.split("#", 1)[0].strip() for line in source.read_text().splitlines()]
    text = "\n".join(line for line in lines if line)
    urls = re.findall(r'(?:[a-z][a-z0-9+.-]*://|file:)[^\s\]]+', text, re.I)
    if urls and all(u.rstrip("/") == "https://packages.microsoft.com/ubuntu/24.04/prod"
                    for u in urls):
        print(source)
PY
while IFS= read -r f; do
  sudo mv -- "$f" "$vendor/"
done <"$targets"
rm -- "$targets"

# Keep Playwright's pinned browser and full dependency install; failures remain fatal.
"$1" install --with-deps chromium
