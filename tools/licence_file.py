#!/usr/bin/env python3
"""The licences of the libraries inside the programs we ship: tools/release/THIRD_PARTY_LICENCES.txt, packed into every zip.

  python3 -I tools/licence_file.py           is every library in the file? (needs only cargo, about a second)
  python3 -I tools/licence_file.py --write   make the file again, after a library was added or updated (needs `cargo install cargo-about`)
"""
import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FILE = os.path.join(ROOT, "tools/release/THIRD_PARTY_LICENCES.txt")
TARGETS = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-gnu", "x86_64-pc-windows-msvc"]
RULE = "=" * 100
# not a library, so cargo does not know it: the font drawn for scripts our own letters do not cover
UNIFONT = "crates/pixbots_app/assets/unifont/LICENSE.txt"


def libraries(tree):
    """{"name version"} of the libraries in `cargo tree` output; our own crates are the ones with a folder."""
    found = (re.match(r"(\S+) v(\S+)(.*)", line) for line in tree.splitlines())
    return {f"{m[1]} {m[2]}" for m in found if m and "(/" not in m[3] and ":\\" not in m[3]}


def shipped():
    cmd = ["cargo", "tree", "--workspace", "--all-features", "-e", "normal", "--prefix", "none", "--locked", "--format", "{p}"]
    runs = [subprocess.Popen(cmd + ["--target", t], cwd=ROOT, stdout=subprocess.PIPE, text=True) for t in TARGETS]
    out = [r.communicate()[0] for r in runs]
    if any(r.returncode for r in runs):
        sys.exit("FAIL: cargo tree did not run")
    return set().union(*map(libraries, out))


def listed(text):
    return set(re.findall(r"^  \* (\S+ \S+)", text, re.M))


def render(about, unifont):
    """The file's text, from `cargo about`'s JSON."""
    parts = [
        "The programs in this folder are built with the free libraries and fonts below. Each is the work of its own authors\n"
        "and is used under the licence printed after its name. The game itself is not covered by these licences."
    ]
    for lic in sorted(about["licenses"], key=lambda l: (l["name"], l["used_by"][0]["crate"]["name"])):
        theirs = sorted((u["crate"] for u in lic["used_by"] if u["crate"]["source"]), key=lambda c: (c["name"], c["version"]))
        if not theirs:
            continue
        lines = [RULE, lic["name"], ""]
        for c in theirs:
            by = ", ".join(re.sub(r"\s*<[^>]*>", "", a) for a in c["authors"])
            lines.append(f"  * {c['name']} {c['version']}" + (f" by {by}" if by else "") + (f"  {c['repository']}" if c["repository"] else ""))
        if lic["source_path"] is None:
            lines += ["", "(These come without a licence file of their own: this is the licence's standard text.)"]
        parts.append("\n".join(lines) + "\n\n" + lic["text"].strip())
    parts.append(f"{RULE}\nGNU Unifont (a font)\n\n{unifont.strip()}")
    text = "\n\n".join(parts).replace("\r\n", "\n") + "\n"
    return re.sub(r"[ \t]+$", "", text, flags=re.M)


def self_test():
    tree = "glow v0.17.0\nglow v0.17.0 (*)\npixbots_sim v0.0.1 (/home/x/crates/pixbots_sim)\npixbots_net v0.0.1 (D:\\a\\net)\n\n"
    assert libraries(tree) == {"glow 0.17.0"}
    crate = {"name": "glow", "version": "0.17.0", "source": "registry", "authors": ["A Person <a@b.c>"], "repository": None}
    ours = dict(crate, name="pixbots_app", source=None)
    lic = {"name": "MIT License", "text": "Do as you like. \r\n", "source_path": None, "used_by": [{"crate": ours}, {"crate": crate}]}
    text = render({"licenses": [lic, dict(lic, used_by=[{"crate": ours}])]}, "FONT")
    assert listed(text) == {"glow 0.17.0"} and "a@b.c" not in text and "FONT" in text and "pixbots_app" not in text


def main():
    self_test()
    if "--write" in sys.argv:
        cmd = ["cargo", "about", "generate", "--offline", "--locked", "--all-features", "-c", "tools/release/licences.toml", "--format", "json"]
        run = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)
        if run.returncode:
            sys.exit(f"FAIL: cargo about: {run.stderr[-1500:]}")
        with open(os.path.join(ROOT, UNIFONT), encoding="utf-8") as f:
            text = render(json.loads(run.stdout), f.read())
        with open(FILE, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
    with open(FILE, encoding="utf-8") as f:
        missing = sorted(shipped() - listed(f.read()))
    if missing:
        sys.exit(f"FAIL: not in THIRD_PARTY_LICENCES.txt: {', '.join(missing)}\n      run: python3 -I tools/licence_file.py --write")
    print("PASS: every library we ship is in THIRD_PARTY_LICENCES.txt")


if __name__ == "__main__":
    main()
