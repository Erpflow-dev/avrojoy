"""Lists the Windows functions a program links to that Windows 7 does not have.

    python tools/win7.py target/x86_64-win7-windows-msvc/release/avrojoy.exe

A program that links to a missing function does not start at all, unless it is linked to look for it only when
used: such a function is listed too, but does not count as a fault. The list of newer functions below is
not complete, so this does not replace a try on a real Windows 7.
"""
import re
import struct
import sys

NEWER = re.compile(
    r"WaitOnAddress|WakeByAddress|ProcessPrng|GetSystemTimePreciseAsFileTime|GetDpiFor|Set\w*DpiAware\w*|Get\w*DpiAware\w*"
    r"|SystemParametersInfoForDpi|AdjustWindowRectExForDpi|GetSystemMetricsForDpi|GetPointer\w*|SetThreadDescription"
    r"|RoInitialize|RoGetActivationFactory|WindowsCreateString|CreateFile2|PathCch|SetWindowDisplayAffinity2|DCompositionCreateDevice"
)
NEWER_DLL = re.compile(r"api-ms-win-core-(synch-l1-2|winrt|path)|bcryptprimitives|shcore|combase|dcomp|d3d12|vcruntime|msvcp|api-ms-win-crt", re.I)


def imports(data):
    u16 = lambda at: struct.unpack_from("<H", data, at)[0]
    u32 = lambda at: struct.unpack_from("<I", data, at)[0]
    pe = u32(0x3C)
    assert data[pe : pe + 4] == b"PE\0\0", "not a Windows program"
    optional = pe + 24
    wide = u16(optional) == 0x20B  # 64-bit
    folders = optional + (112 if wide else 96)
    sections = [
        (u32(s + 12), max(u32(s + 8), u32(s + 16)), u32(s + 20))
        for s in range(optional + u16(pe + 20), optional + u16(pe + 20) + 40 * u16(pe + 6), 40)
    ]

    def place(address):
        return next(address - start + raw for start, size, raw in sections if start <= address < start + size)

    def text(address):
        at = place(address)
        return data[at : data.index(b"\0", at)].decode()

    # (which list, size of an entry, where its dll name is, where its function names are)
    for folder, step, dll_at, names_at in [(1, 20, 12, 0), (13, 32, 4, 16)]:
        start = u32(folders + 8 * folder)
        if not start:
            continue
        entry = place(start)
        while u32(entry + dll_at):
            dll = text(u32(entry + dll_at))
            name = place(u32(entry + names_at) or u32(entry + 16))
            while True:
                value = struct.unpack_from("<Q" if wide else "<I", data, name)[0]
                if not value:
                    break
                by_number = value >> (63 if wide else 31)
                yield dll, "#%d" % (value & 0xFFFF) if by_number else text(value + 2), folder == 13
                name += 8 if wide else 4
            entry += step


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    bad = False
    for path in sys.argv[1:]:
        with open(path, "rb") as f:
            data = f.read()
        all_of = list(imports(data))
        system = struct.unpack_from("<HH", data, struct.unpack_from("<I", data, 0x3C)[0] + 24 + 48)
        newer = sorted({(late, f"{dll}: {name}") for dll, name, late in all_of if NEWER.match(name) or NEWER_DLL.search(dll)})
        print(f"{path}: {len(all_of)} functions, made for Windows {system[0]}.{system[1]} and later")
        for late, line in newer:
            print("  not in Windows 7, looked for only when used:" if late else "  not in Windows 7:", line)
        bad |= not all(late for late, _ in newer) or system > (6, 1) or not all_of
    sys.exit(bad)


main()
