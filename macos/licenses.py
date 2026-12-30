"""Prints the notices of every crate that goes into the Mac app, and of the fonts that come with them."""

import json
import re
import subprocess
from pathlib import Path

TARGET = "aarch64-apple-darwin"
NOTICE = re.compile(r"(licen[sc]e|copying|notice|copyright)|ofl\.txt$", re.IGNORECASE)
CODE = {".rs", ".py", ".toml", ".html", ".js"}


def cargo(*args):
    return subprocess.run(["cargo", *args], check=True, capture_output=True, text=True).stdout


metadata = json.loads(cargo("metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET))
used = set(re.findall(r"^(\S+) v(\S+)", cargo("tree", "-e", "normal", "--target", TARGET, "--prefix", "none"), re.M))
packages = sorted(
    (p for p in metadata["packages"] if p["source"] and (p["name"], p["version"]) in used), key=lambda p: p["name"]
)

print("SDR Waterfall is built with the open-source software and fonts below.\n")
texts = {}
for p in packages:
    print(f"{p['name']} {p['version']}: {p['license'] or 'see its notice'}  {p['repository'] or ''}".rstrip())
    folder = Path(p["manifest_path"]).parent
    for file in sorted(folder.rglob("*")):
        if file.is_file() and NOTICE.search(file.name) and file.suffix not in CODE:
            text = file.read_text(encoding="utf-8", errors="replace").strip()
            texts.setdefault(text, []).append(f"{p['name']} ({file.relative_to(folder)})")
for text, sources in texts.items():
    print(f"\n\n{'=' * 80}\n{', '.join(sources)}\n{'=' * 80}\n\n{text}")
