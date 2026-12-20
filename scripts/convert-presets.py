"""Converts the preset list of the old web simulator (presets.js) to assets/presets.json.

    python scripts/convert-presets.py "F:/train sounds/src/presets.js"

Run it one time only. After that, edit assets/presets.json directly.
"""
import json
import re
import sys

src = open(sys.argv[1], encoding="utf-8").read()
body = src[src.index("const PRESET_LIST = [") + len("const PRESET_LIST = "):]
body = body[:body.index("];") + 1]
body = re.sub(r"/\*.*?\*/", "", body, flags=re.S)
body = re.sub(r"//[^\n]*", "", body)
body = re.sub(r"'\s*\+\s*'", "", body)

strings = []


def keep(m):
    strings.append(m.group(1))
    return f"\x00{len(strings) - 1}\x00"


body = re.sub(r"'([^']*)'", keep, body)
body = re.sub(r"([{,]\s*)([A-Za-z_]\w*)\s*:", r'\1"\2":', body)
body = re.sub(r"\x00(\d+)\x00", lambda m: json.dumps(strings[int(m.group(1))], ensure_ascii=False), body)
presets = json.loads(body)

for p in presets:
    d, t, m = p["drive"], p["train"], p["mech"]
    d.setdefault("rand", {"upTo": 0, "fc": [900, 1200], "depth": 0})
    d["rand"].setdefault("level", 1)
    d["brakeHold"].setdefault("both", False)
    if len(d["weights"]) == 3:
        d["weights"].append(round(d["weights"][2] * 0.35, 4))
    for s in d["sync"]:
        if s["upTo"] >= 1e8:
            s["upTo"] = 1e9

with open("assets/presets.json", "w", encoding="utf-8", newline="\n") as f:
    json.dump(presets, f, indent=1, ensure_ascii=False)
    f.write("\n")
print(len(presets), "presets")
