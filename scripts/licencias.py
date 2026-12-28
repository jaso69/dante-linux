#!/usr/bin/env python3
"""Los avisos de licencia de las bibliotecas que van dentro del programa (los pide su licencia)."""
import json
import pathlib
import subprocess

data = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", "x86_64-unknown-linux-gnu"]))
texts = {}
for p in sorted(data["packages"], key=lambda p: (p["name"], p["version"])):
    if p["source"] is None:
        continue
    print(f"{p['name']} {p['version']}: {p['license'] or 'ver su fichero'}")
    for f in sorted(pathlib.Path(p["manifest_path"]).parent.iterdir()):
        if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT")):
            texts.setdefault(f.read_text(errors="replace").strip(), []).append(f"{p['name']} {p['version']}")
for text, users in texts.items():
    print("\n" + "=" * 80 + "\n" + ", ".join(users) + "\n" + "-" * 80 + "\n" + text)
