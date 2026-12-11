#!/usr/bin/env python3
"""Показує функції системи, які програма вимагає під час запуску.

З `--fix` переадресовує combase.dll (немає у Windows 7) на ole32.dll, де ті самі функції є.
Завершується помилкою, якщо лишилося щось, чого у Windows 7 немає.
"""
import sys

import pefile

# бібліотеки й функції, що з'явилися після Windows 7
NEW_DLLS = ("api-ms-win-core-synch-l1-2", "api-ms-win-core-winrt", "bcryptprimitives", "shcore", "combase")
# ці функції combase.dll у Windows 7 надає ole32.dll
IN_OLE32 = {"CoCreateFreeThreadedMarshaler", "CoTaskMemAlloc", "CoTaskMemFree"}
NEW_NAMES = {
    "GetSystemTimePreciseAsFileTime", "WaitOnAddress", "WakeByAddressSingle", "WakeByAddressAll",
    "ProcessPrng", "GetDpiForWindow", "GetDpiForSystem", "GetSystemMetricsForDpi",
    "AdjustWindowRectExForDpi", "SetProcessDpiAwarenessContext", "SetThreadDescription",
    "GetPointerType", "GetPointerPenInfo", "GetPointerTouchInfo", "CreateFile2", "CopyFile2",
}

path = sys.argv[-1]


def redirect():
    pe = pefile.PE(path)
    places = []
    for entry in pe.DIRECTORY_ENTRY_IMPORT:
        if entry.dll.lower() != b"combase.dll":
            continue
        other = {i.name.decode() for i in entry.imports if i.name} - IN_OLE32
        if other:
            sys.exit(f"combase.dll: невідомо, де взяти {sorted(other)}")
        places.append((pe.get_offset_from_rva(entry.struct.Name), len(entry.dll)))
    pe.close()
    with open(path, "r+b") as f:
        for offset, length in places:
            f.seek(offset)
            f.write(b"ole32.dll".ljust(length, b"\0"))
    print("переадресовано з combase.dll:", len(places))


if "--fix" in sys.argv:
    redirect()
pe = pefile.PE(path)
missing = []
for entry in pe.DIRECTORY_ENTRY_IMPORT:
    dll = entry.dll.decode().lower()
    names = [i.name.decode() for i in entry.imports if i.name]
    print(f"{dll}: {len(names)}")
    missing += [f"{dll}: {n}" for n in names if n in NEW_NAMES or dll.startswith(NEW_DLLS)]
print()
print("Немає у Windows 7:", len(missing))
for line in missing:
    print("  ", line)
if missing:
    sys.exit(1)
