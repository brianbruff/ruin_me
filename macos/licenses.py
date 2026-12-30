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



def notices(folder, git):
    """The files with a crate's notices. Those from a git repository can have them at its top, too."""
    files = list(folder.rglob("*"))
    if git:
        top = next((parent for parent in folder.parents if (parent / "Cargo.lock").exists()), folder)
        files += top.iterdir()
    return sorted(file for file in files if file.is_file() and NOTICE.search(file.name) and file.suffix not in CODE)


print("SDR Waterfall is built with the open-source software and fonts below.\n")
texts = {}
for p in packages:
    print(f"{p['name']} {p['version']}: {p['license'] or 'see its notice'}  {p['repository'] or ''}".rstrip())
    folder = Path(p["manifest_path"]).parent
    for file in notices(folder, p["source"].startswith("git+")):
        text = file.read_text(encoding="utf-8", errors="replace").strip()
        name = file.relative_to(folder) if file.is_relative_to(folder) else file.name
        texts.setdefault(text, []).append(f"{p['name']} ({name})")
for text, sources in texts.items():
    print(f"\n\n{'=' * 80}\n{', '.join(sources)}\n{'=' * 80}\n\n{text}")
