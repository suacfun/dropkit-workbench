"""Regenerate the offline Windows license appendix using the two locked graphs."""
import hashlib
import json
import os
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)
EXTRA = ROOT / "docs/security/licenses"
TARGET = "x86_64-pc-windows-msvc"
meta = json.loads(subprocess.check_output([
    "cargo", "metadata", "--locked", "--format-version", "1",
    "--filter-platform", TARGET
]))
rust = sorted((x for x in meta["packages"] if x["source"]), key=lambda x: (x["name"], x["version"]))
web = json.loads(Path("package-lock.json").read_text(encoding="utf8"))["packages"]
texts = {}
items = []
pattern = re.compile(r"^(licen[cs]e|copying|copyright|notice|unlicense)([._ -]|$)", re.I)


def collect(folder):
    found = []
    for p in sorted(folder.iterdir(), key=lambda x: x.name):
        if pattern.match(p.name):
            if p.is_file():
                found.append(p)
            elif p.is_dir():
                found.extend(sorted(x for x in p.rglob("*") if x.is_file()))
    return found


def append(name, license_id, url, files):
    if not files or not license_id:
        raise SystemExit(f"Review missing notices for {name}")
    refs = []
    for path in files:
        data = path.read_text(encoding="utf-8-sig").strip()
        if "\x00" in data or not data:
            raise SystemExit(f"Unexpected license format for {name}")
        ident = hashlib.sha256(data.encode()).hexdigest()[:16]
        if texts.setdefault(ident, data) != data:
            raise SystemExit("Ambiguous text identifier")
        refs.append(ident)
    items.append(f"{name}  |  {license_id}\n  {url}\n  Texts  {', '.join(refs)}")


def source(pkg):
    return Path(pkg["manifest_path"]).parent


# Root license files omitted by the published crate tarballs. The same texts were
# compared at the relevant upstream revisions listed in docs/security/distribution.md.
fallbacks = {
    "alloc-stdlib-0.2.4": EXTRA / "alloc-stdlib-0.2.4.txt",
    "alloc-stdlib-0.3.0": EXTRA / "alloc-stdlib-0.2.4.txt",
    "tauri-plugin-2.8.1": EXTRA / "tauri-plugin-2.8.1.txt",
    "webview2-com-0.39.1": EXTRA / "webview2-com-0.39.1.txt",
    "webview2-com-macros-0.8.1": EXTRA / "webview2-com-0.39.1.txt",
    "webview2-com-sys-0.39.1": EXTRA / "webview2-com-0.39.1.txt",
    "selectors-0.41.0": next(source(x) / "LICENSE" for x in rust if x["name"] == "cssparser"),
}
for p in rust:
    name, v = p["name"], p["version"]
    tag = f"{name}-{v}"
    docs = collect(source(p))
    if not docs and tag in fallbacks:
        docs = [fallbacks[tag]]
    append(f"Cargo  {name} {v}", p["license"], f"https://crates.io/api/v1/crates/{name}/{v}/download", docs)
    if tag == "webview2-com-sys-0.39.1":
        lib = source(p) / "x64/WebView2LoaderStatic.lib"
        if hashlib.sha256(lib.read_bytes()).hexdigest() != "89c6b872783b8f6c3cedbff618adb42082d455c615453ae10cfc753f1e8f25d8":
            raise SystemExit("Review updated Windows SDK notices")
    if name == "libsqlite3-sys":
        with (source(p) / "sqlite3/sqlite3.c").open(encoding="utf8") as f:
            version = re.search(r"version ([\d.]+)\.", f.read(650))[1]
        items.append(f"SQLite {version}  |  Public domain\n  https://www.sqlite.org/copyright.html")

web_count = 0
for folder, p in sorted(web.items()):
    if not folder or p.get("dev") or p.get("optional"):
        continue
    name = folder.split("node_modules/")[-1]
    append(f"npm  {name} {p['version']}", p.get("license"), p["resolved"], collect(Path(folder)))
    web_count += 1
append("Microsoft.Web.WebView2 x64 SDK loader 1.0.3800.47", "SDK license and notices",
       "https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47",
       sorted(EXTRA.glob("webview2-1.0.3800.47-*.txt")))
append("NSIS 3.13", "COPYING including compression modules",
       "https://nsis.sourceforge.io/License", [EXTRA / "NSIS-3.13.txt"])
append("nsis_tauri_utils 0.6.1", "MIT OR Apache-2.0 (MIT selected)",
       "https://github.com/tauri-apps/nsis-tauri-utils", [EXTRA / "nsis_tauri_utils-0.6.1.txt"])

head = f"""DropKit third-party notices for Windows x64

This inventory covers the locked Windows Cargo graph including build dependencies
({len(rust)} packages), production npm dependencies ({web_count} packages), SQLite,
WebView2 loader and installer components. Some listed components are used solely
during compilation. Development-only npm packages are listed in package-lock.json.
FFmpeg, FFprobe and the WebView2 runtime are not bundled.

For unchanged Mozilla Public License 2.0 libraries used in this product, complete
source is available free of charge at each listed version-specific crates.io URL.
These files remain available under MPL 2.0. Each identifier below points to the
corresponding upstream text in this appendix. Identical texts appear once.
"""
out = [head, *items, "UPSTREAM LICENSES AND NOTICES"]
out.extend(f"---------- {k} ----------\n{v}" for k, v in sorted(texts.items()))
Path("THIRD_PARTY_NOTICES.txt").write_text("\n\n".join(out) + "\n", encoding="utf8", newline="\n")
print(f"{len(rust)} Rust packages, {web_count} npm packages, {len(texts)} distinct notice texts")
