"""Packs the Bangla fonts and the Word add-on, and attaches them to avrojoy.exe, which makes it a Setup.

    python tools/setup.py <avrojoy.exe> <64-bit avrojoy_word.dll> <32-bit avrojoy_word.dll> <AvrojoySetup.exe> [--free]

--free leaves out the fonts in fonts/private, whose owners have not agreed, and refuses a program with the Bijoy layouts.
tools/build.py builds the programs and calls this.
app/src/pack.rs reads the result: program, pack, length of the program (8 bytes), AVROJOY1.
The pack: a first line, one line for each file (kind, family, file, size, packed size), an empty line, the packed files.
"""
import ctypes
import pathlib
import re
import struct
import sys
import zlib

import licences

FONTS = pathlib.Path(__file__).resolve().parent.parent / "fonts"
MARK = b"AVROJOY1"


def family(data):
    """The family name that Windows shows: name record 1."""
    for i in range(struct.unpack_from(">H", data, 4)[0]):
        tag, _, at, _ = struct.unpack_from(">4s3I", data, 12 + 16 * i)
        if tag != b"name":
            continue
        _, count, texts = struct.unpack_from(">3H", data, at)
        found = {}
        for k in range(count):
            platform, _, language, name, length, offset = struct.unpack_from(">6H", data, at + 6 + 12 * k)
            raw = data[at + texts + offset :][:length]
            if name == 1:
                found[platform, language] = raw.decode("utf-16-be" if platform in (0, 3) else "latin-1").strip()
        return found.get((3, 0x409)) or next(iter(found.values()), None)


def windows_takes(data):
    count = ctypes.c_uint32()
    gdi = ctypes.WinDLL("gdi32")
    gdi.AddFontMemResourceEx.restype = ctypes.c_void_p
    handle = gdi.AddFontMemResourceEx(data, len(data), None, ctypes.byref(count))
    if handle:
        gdi.RemoveFontMemResourceEx(ctypes.c_void_p(handle))
    return bool(handle)


def files(folders):
    """(kind, family, file, content) for everything that goes in. Stops at the first fault."""
    seen = set()
    for folder in folders:
        for number, line in enumerate((folder / "fonts.txt").read_text("utf-8").splitlines(), 1):
            if not line or line.startswith("#"):
                continue
            where = f"{folder / 'fonts.txt'}, line {number}"
            file, name, kind, *_ = line.split("\t")
            path = folder / file
            if kind not in ("unicode", "bijoy"):
                sys.exit(f"{where}: {kind} is not a kind of font")
            if not re.fullmatch(r"[A-Za-z0-9._ -]+", file) or file.lower() in seen:
                sys.exit(f"{where}: {file} is there twice or has an odd name")
            if not path.is_file():
                sys.exit(f"{where}: {file} is missing")
            data = path.read_bytes()
            if not windows_takes(data):
                sys.exit(f"{where}: Windows does not take {file}")
            if family(data) != name:
                sys.exit(f"{where}: the font calls itself {family(data)}, not {name}")
            seen.add(file.lower())
            yield kind, name, file, data


def word(path, machine, name):
    """The add-on for one kind of Word: 64-bit or 32-bit."""
    data = pathlib.Path(path).read_bytes()
    (head,) = struct.unpack_from("<I", data, 60)
    if struct.unpack_from("<H", data, head + 4) != (machine,):
        sys.exit(f"{path} is not the {name} add-on")
    return "word", "", f"avrojoy_{name}.dll", data


def check(path, data, free):
    """Stops when a file holds what may not be given away."""
    home = pathlib.Path.home().name.encode()
    if re.search(rb"(?i)users[\\/]+" + re.escape(home), data):
        sys.exit(f"{path} has the name of your Windows user in it. Build it with tools/build.py")
    if free and b"<KeyLayout" in data:
        sys.exit(f"{path} has the Bijoy layouts in it. They may not be given away")


def pack(everything):
    head, body = ["AVROJOY FONTS 1"], []
    for kind, name, file, data in everything:
        body.append(zlib.compress(data, 9))
        head.append(f"{kind}\t{name}\t{file}\t{len(data)}\t{len(body[-1])}")
    return ("\n".join(head) + "\n\n").encode() + b"".join(body)


def unpack(data):
    head, body = data.split(b"\n\n", 1)
    for line in head.decode().split("\n")[1:]:
        kind, name, file, size, packed = line.split("\t")
        content, body = zlib.decompress(body[: int(packed)]), body[int(packed) :]
        assert len(content) == int(size)
        yield kind, name, file, content
    assert not body


def main():
    words = [w for w in sys.argv[1:] if w != "--free"]
    if len(words) != 4:
        sys.exit(__doc__)
    program = pathlib.Path(words[0]).read_bytes()
    if program.endswith(MARK):
        sys.exit(f"{words[0]} is already a Setup")
    for path in words[:3]:
        check(path, pathlib.Path(path).read_bytes(), "--free" in sys.argv)
    everything = list(files([FONTS / "free"] if "--free" in sys.argv else [FONTS / "free", FONTS / "private"]))
    notices = (FONTS / "free" / "Licences.txt").read_text("utf-8") + "\n\n" + licences.text()
    everything.append(("text", "", "Licences.txt", notices.replace("\n", "\r\n").encode("utf-8-sig")))
    everything += [word(words[1], 0x8664, "word64"), word(words[2], 0x14C, "word32")]
    result = pathlib.Path(words[3])
    result.write_bytes(program + pack(everything) + struct.pack("<Q", len(program)) + MARK)
    # Read it back the way the program does.
    data = result.read_bytes()
    (start,) = struct.unpack("<Q", data[-16:-8])
    assert data[:start] == program and list(unpack(data[start:-16])) == everything
    fonts = [f for f in everything if f[1]]
    print(f"{result}: {len({f[1] for f in fonts})} families, {len(fonts)} files, {len(data) / 1e6:.1f} MB")


main()
