#!/usr/bin/env python3
"""Показує функції системи, які програма вимагає під час запуску, і позначає ті, яких немає у Windows 7."""
import sys

import pefile

# бібліотеки й функції, що з'явилися після Windows 7
NEW_DLLS = ("api-ms-win-core-synch-l1-2", "api-ms-win-core-winrt", "bcryptprimitives", "shcore")
NEW_NAMES = {
    "GetSystemTimePreciseAsFileTime", "WaitOnAddress", "WakeByAddressSingle", "WakeByAddressAll",
    "ProcessPrng", "GetDpiForWindow", "GetDpiForSystem", "GetSystemMetricsForDpi",
    "AdjustWindowRectExForDpi", "SetProcessDpiAwarenessContext", "SetThreadDescription",
    "GetPointerType", "GetPointerPenInfo", "GetPointerTouchInfo", "CreateFile2", "CopyFile2",
}

pe = pefile.PE(sys.argv[1])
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
