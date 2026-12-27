"""Builds the phone keyboard for Android into target/phone. No Gradle: six direct commands.

    rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
    set ANDROID_HOME to the folder of Google's Android tools, and JAVA_HOME to a Java of 17 or newer
    python tools/phone.py                 the app for phones, signed with a throwaway key
    python tools/phone.py --key <file>    signed with your key; asks for its password
    python tools/phone.py --check [names] tests it on every simulated phone that is running, never on a real one

Without the Bijoy layouts in text/layouts the app has Avro only and is named Avrojoy.apk, else Avrojoy-full.apk.
"""
import concurrent.futures
import os
import pathlib
import re
import shutil
import subprocess
import sys
import zipfile

import licences

TOP = pathlib.Path(__file__).resolve().parent.parent
OUT = TOP / "target" / "phone"
NAME = "io.github.erpflow_dev.avrojoy"
OLDEST, NEWEST = "28", "36"  # Android 9, and the version whose rules the app follows
TARGETS = {"aarch64-linux-android": "arm64-v8a", "armv7-linux-androideabi": "armeabi-v7a"}
PRETEND = {"x86_64-linux-android": "x86_64"}  # what simulated phones run
FREE = not (TOP / "text" / "layouts").exists()


def folder(name, hint):
    if name not in os.environ:
        sys.exit(f"Set {name} to {hint}")
    return pathlib.Path(os.environ[name])


SDK = folder("ANDROID_HOME", "the folder of Google's Android tools")
JAVA = folder("JAVA_HOME", "the folder of a Java of 17 or newer") / "bin"
TOOLS = SDK / "build-tools" / "37.0.0"
SYSTEM = SDK / "platforms" / f"android-{NEWEST}" / "android.jar"
ADB = SDK / "platform-tools" / "adb"


def run(*line, **more):
    done = subprocess.run([str(part) for part in line], cwd=TOP, **more)
    if done.returncode:
        sys.exit(f"{pathlib.Path(str(line[0])).name} failed: {(done.stdout or '') if more.get('text') else ''}")
    return done.stdout


def rust(target):
    """The typing rules for one kind of processor."""
    clang = next((SDK / "ndk").glob("*/toolchains/llvm/prebuilt/*/bin")) / "clang"
    machine = target.replace("armv7-", "armv7a-") + OLDEST
    # Newer phones load memory in pieces of 16 KB. The last two hide the name of the Windows user.
    flags = [f"-Clinker={clang}", f"-Clink-arg=--target={machine}", "-Clink-arg=-Wl,-z,max-page-size=16384"]
    flags += [f"--remap-path-prefix={path}={short}" for path, short in [(pathlib.Path.home(), "home"), (TOP, "avrojoy")]]
    run("cargo", "build", "--quiet", "--locked", "-p", "avrojoy_phone", "--lib", "--profile", "phone", "--target", target,
        "--target-dir", OUT / "rust", "--config", f"target.{target}.rustflags={flags}")
    return OUT / "rust" / target / "phone" / "libavrojoy_phone.so"


def pack(source, apk, key, libraries=(), rename=None, assets=None):
    """Java, resources and libraries of the folder `source` as a signed app."""
    work = OUT / source.name
    shutil.rmtree(work, ignore_errors=True)
    (work / "classes").mkdir(parents=True)
    version = re.search(r'^version = "(\d+)\.(\d+)\.(\d+)"', (TOP / "phone/core/Cargo.toml").read_text("utf-8"), re.M).groups()
    number = sum(int(part) * size for part, size in zip(version, (10000, 100, 1)))
    line = [TOOLS / "aapt2", "link", "-I", SYSTEM, "--manifest", source / "AndroidManifest.xml", "-o", work / "bare.apk", "--java", work,
            "--min-sdk-version", OLDEST, "--target-sdk-version", NEWEST, "--version-code", number, "--version-name", ".".join(version)]
    if rename:
        line += ["--rename-manifest-package", rename]
    if (source / "res").exists():
        run(TOOLS / "aapt2", "compile", "--dir", source / "res", "-o", work / "res.zip")
        line.append(work / "res.zip")
    run(*line)
    run(JAVA / "javac", "--release", "17", "-Xlint:all,-options,-serial", "-Werror", "-encoding", "utf-8", "-cp", SYSTEM, "-d", work / "classes",
        *(source / "java").rglob("*.java"), *work.rglob("R.java"))
    run(JAVA / "java", "-cp", TOOLS / "lib" / "d8.jar", "com.android.tools.r8.D8", "--release", "--min-api", OLDEST, "--lib", SYSTEM,
        "--output", work, *(work / "classes").rglob("*.class"))
    with zipfile.ZipFile(work / "bare.apk", "a") as all_:
        all_.write(work / "classes.dex", "classes.dex", zipfile.ZIP_DEFLATED)
        for name, content in (assets or {}).items():
            all_.writestr(f"assets/{name}", content, zipfile.ZIP_DEFLATED)
        for library, processor in libraries:
            all_.write(library, f"lib/{processor}/{library.name}", zipfile.ZIP_STORED)  # Android runs it from inside the file
    run(TOOLS / "zipalign", "-P", "16", "-f", "4", work / "bare.apk", apk)
    run(JAVA / "java", "-jar", TOOLS / "lib" / "apksigner.jar", "sign", "--ks", key or test_key(), *([] if key else ["--ks-pass", "pass:avrojoy"]), apk)
    pathlib.Path(f"{apk}.idsig").unlink(missing_ok=True)


def test_key():
    """A throwaway key, only so that a phone takes the app while it is being built. Never for an app that is given out."""
    key = OUT / "test.keystore"
    if not key.exists():
        run(JAVA / "keytool", "-genkeypair", "-keystore", key, "-storepass", "avrojoy", "-alias", "test", "-keyalg", "RSA", "-keysize", "2048",
            "-validity", "10000", "-dname", "CN=Avrojoy test", stderr=subprocess.DEVNULL)
    return key


def look(apk):
    """Refuses an app that wants a permission, names the Windows user, or has the Bijoy layouts without being the full one."""
    wants = run(TOOLS / "aapt2", "dump", "permissions", apk, stdout=subprocess.PIPE, text=True)
    if "uses-permission" in wants:
        sys.exit(f"{apk.name} wants a permission: {wants}")
    user = pathlib.Path.home().name.encode().lower()
    with zipfile.ZipFile(apk) as all_:
        for name in all_.namelist():
            data = all_.read(name)
            if user in data.lower():
                sys.exit(f"{name} in {apk.name} has the name of the Windows user in it")
            if FREE and b"<KeyLayout" in data:
                sys.exit(f"{name} in {apk.name} has a Bijoy layout in it")
    run(TOOLS / "zipalign", "-c", "-P", "16", "4", apk)
    print(f"{apk}  {apk.stat().st_size:,} bytes")


def phones():
    """The simulated phones that are running, or the one that ANDROID_SERIAL names."""
    lines = run(ADB, "devices", stdout=subprocess.PIPE, text=True).splitlines()
    return [line.split()[0] for line in lines if re.match(rf"{os.environ.get('ANDROID_SERIAL', 'emulator-[0-9]+')}\s+device$", line)]


def check(phone, apk, checks, names):
    """Installs both apps on one phone and runs the checks there. Gives the text they print."""
    def shell(*line):
        return subprocess.run([str(ADB), "-s", phone, *map(str, line)], capture_output=True, text=True, encoding="utf-8").stdout

    keyboard = f"{NAME}/avrojoy.phone.Keyboard"
    out = shell("install", "-r", apk) + shell("install", "-r", checks)
    # A simulated phone may claim to have a real keyboard, and then Android shows none on the screen.
    shell("shell", "settings", "put", "secure", "show_ime_with_hard_keyboard", 1)
    # Without the reset, Android waits before it starts a replaced keyboard again, longer each time.
    shell("shell", "ime", "reset")
    shell("shell", "ime", "enable", keyboard)
    shell("shell", "ime", "set", keyboard)
    # For some minutes after it starts, a phone takes longer to open its first web page than the checks wait.
    for _ in range(20):
        if ", 0 failed" in shell("shell", "am", "instrument", "-w", "-e", "only", "box_in_a_web_page", "avrojoy.check/.Check"):
            break
    only = ["-e", "only", ",".join(names)] if names else []
    result = shell("shell", "am", "instrument", "-w", *only, "avrojoy.check/.Check")
    android = shell("shell", "getprop", "ro.build.version.release").strip()
    return ", 0 failed" in result, f"Android {android}\n{out if 'Failure' in out else ''}{result}"


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    words = sys.argv[1:]
    key = words[words.index("--key") + 1] if "--key" in words else None
    testing = "--check" in words
    OUT.mkdir(parents=True, exist_ok=True)
    targets = PRETEND if testing else TARGETS
    # One after the other: each build already uses the whole processor.
    libraries = [(rust(target), processor) for target, processor in targets.items()]
    apk = OUT / ("check.apk" if testing else "Avrojoy.apk" if FREE else "Avrojoy-full.apk")
    notices = (TOP / "NOTICE").read_text("utf-8") + "\n" + licences.text(["avrojoy_phone"], next(iter(targets)))
    pack(TOP / "phone" / "app", apk, key, libraries, NAME, {"Licences.txt": notices})
    look(apk)
    if testing:
        checks = OUT / "checks.apk"
        pack(TOP / "phone" / "check", checks, None)
        with concurrent.futures.ThreadPoolExecutor() as pool:
            results = list(pool.map(lambda phone: check(phone, apk, checks, words[words.index("--check") + 1 :]), phones()))
        print("\n".join(text for _, text in results))
        if not results or not all(good for good, _ in results):
            sys.exit("Not all checks passed" if results else "No simulated phone is running")


main()
