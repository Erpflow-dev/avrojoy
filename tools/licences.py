"""The licences of the Rust packages inside Avrojoy, for Licences.txt. Reads what cargo has on this PC.

    python tools/licences.py        prints them
"""
import collections
import glob
import os
import pathlib
import re
import subprocess
import sys

LINE = "=" * 78


def packages(ours, target):
    """Name, version, licence and folder of every package that ends up in these packages of ours."""
    tree = f"cargo tree --offline {' '.join('-p ' + name for name in ours)} -e normal --prefix none --target {target} --format {{p}}|{{l}}"
    lines = subprocess.run(tree.split(), capture_output=True, text=True, check=True, cwd=pathlib.Path(__file__).parent.parent).stdout.splitlines()
    for row in sorted({line.replace(" (*)", "") for line in lines if line.strip()}):
        package, licence = row.split("|")
        name, version = package.split()[:2]
        if licence.startswith("PolyForm"):
            continue  # our own
        found = glob.glob(os.path.expanduser(f"~/.cargo/registry/src/*/{name}-{version[1:]}"))
        if not found:
            sys.exit(f"cargo does not have the source of {name} {version}")
        yield name, version[1:], licence, pathlib.Path(found[0])


def files(folder):
    """The licence files that count. Of a choice with Apache we take the other one, because it is shorter."""
    all_ = [f for f in folder.iterdir() if re.match(r"(?i)(licen[sc]e|copying|notice|unlicense|copyright)", f.name) and f.is_file()]
    others = [f for f in all_ if not re.search(r"(?i)apache|gpl", f.name)]
    fonts = [f for f in folder.glob("fonts/*.txt")]
    return (others or all_) + fonts


def text(ours=("avrojoy", "avrojoy_word"), target="x86_64-pc-windows-msvc"):
    owners, texts, without, apache = collections.defaultdict(list), {}, [], None
    for name, version, licence, folder in packages(ours, target):
        found = files(folder)
        apache = apache or next(folder.glob("LICENSE-APACHE*"), None)
        if not found:
            without.append(f"{name} {version} ({licence})")
        for file in found:
            whole = file.read_text("utf-8", "replace").replace("\r\n", "\n").strip()
            names = [line.strip() for line in whole.splitlines() if re.match(r"\s*(copyright\s*(\(c\)|©|\d|the )|©)", line, re.I)]
            same = re.sub(r"\W+", " ", "\n".join(line for line in whole.splitlines() if line.strip() not in names)).lower()
            texts.setdefault(same, whole)
            owners[same].append((f"{name} {version}", names))
    out = [
        "Avrojoy: PolyForm Noncommercial 1.0.0. The rules, word list and fixed layouts that come from Avro Keyboard by OmicronLab:\n"
        "Mozilla Public License 2.0. The source of all of it and both licences: https://github.com/Erpflow-dev/avrojoy",
        "The Rust packages inside Avrojoy, each with its licence. Rust itself: MIT or Apache License 2.0.",
    ]
    if without:
        out.append("These have no licence file of their own. All of them may be used under the Apache License 2.0 below:\n" + ", ".join(without))
    for same, whole in sorted(texts.items(), key=lambda t: -len(owners[t[0]])):
        used = ", ".join(dict.fromkeys(package for package, _ in owners[same]))
        names = dict.fromkeys(n for _, found in owners[same] for n in found if n not in whole)
        out.append(f"{LINE}\n{used}\n{LINE}\n\n" + "".join(n + "\n" for n in names) + whole)
    if without and "TERMS AND CONDITIONS FOR USE" not in "".join(out):
        out.append(f"{LINE}\nApache License 2.0\n{LINE}\n\n" + apache.read_text("utf-8").replace("\r\n", "\n").strip())
    return "\n\n".join(out) + "\n"


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    print(text())
