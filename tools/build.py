"""Builds Avrojoy and packs the Setup files into target/setup: one for Windows 10 and 11, one that also runs on Windows 7.

    rustup component add rust-src
    python tools/build.py

Without the Bijoy layouts in text/layouts the program has the Avro keyboards only, and only the free fonts go in.
"""
import concurrent.futures
import os
import pathlib
import subprocess
import sys

TOP = pathlib.Path(__file__).resolve().parent.parent
OUT = TOP / "target" / "setup"
NEW, OLD64, OLD32 = "x86_64-pc-windows-msvc", "x86_64-win7-windows-msvc", "i686-win7-windows-msvc"


def cargo(package, profile, target):
    """Builds one file and returns its path. Each has a folder of its own, so that two can be built at once."""
    folder = OUT / "build" / f"{package}-{target}"
    line = ["cargo", "build", "--quiet", "--locked", "-p", package, "--profile", profile, "--target", target, "--target-dir", str(folder)]
    # The parts for Windows 7 are not ready-made: Rust's own library is built too, which only this switch allows.
    env = dict(os.environ, RUSTC_BOOTSTRAP="1")
    if target != NEW:
        line.append("-Zbuild-std=std," + ("panic_abort" if profile == "release" else "panic_unwind"))
    # Rust writes the paths of source files into the program, and with them the name of the Windows user.
    # This is added to the flags in .cargo/config.toml, which RUSTFLAGS would replace.
    hide = [f"--remap-path-prefix={path}={short}" for path, short in [(pathlib.Path.home(), "home"), (TOP, "avrojoy")]]
    line += ["--config", f"target.{target}.rustflags={hide}"]
    subprocess.run(line, check=True, cwd=TOP, env=env)
    return folder / target / profile / {"avrojoy": "avrojoy.exe", "avrojoy_word": "avrojoy_word.dll"}[package]


def main():
    parts = [("avrojoy", "release", NEW), ("avrojoy", "release", OLD32), ("avrojoy_word", "word", OLD64), ("avrojoy_word", "word", OLD32)]
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        new, old, word64, word32 = pool.map(lambda part: cargo(*part), parts)
    free = not (TOP / "text" / "layouts").exists()
    name = "AvrojoySetup" if free else "AvrojoySetup-full"
    for program, end in [(new, ""), (old, "-Windows7")]:
        line = [sys.executable, "tools/setup.py", program, word64, word32, OUT / f"{name}{end}.exe"] + ["--free"] * free
        subprocess.run(line, check=True, cwd=TOP)


main()
