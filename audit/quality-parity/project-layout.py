"""Project non-personal layout labels only from the pinned V6 extraction."""
import json
from pathlib import Path
import sys

cache = Path(sys.argv[1])
assert json.loads((cache / "index.json").read_text())["pin"] == "d25b6a335add22456e0f4bfc931d59f083d61952"
units = json.loads((cache / "units.json").read_text())
assert [u["room"] for u in units] == list(range(1, 39))
# No staff choices, providers, observations, samples or profile exports.
schema = {}
for unit in units:
    fields = [[f["label"], f["kind"]] for f in unit["fields"]]
    schema[unit["room"]] = dict(grain=unit.get("grain"), fields=fields,
                                headers=unit["headers"])
output = Path(__file__).resolve().parents[2] / "apps/web/src/logbook-layout.json"
output.write_text("{\n" + ",\n".join(
    json.dumps(str(room)) + ":" + json.dumps(layout, ensure_ascii=False, separators=(",", ":"))
    for room, layout in schema.items()) + "\n}\n")
