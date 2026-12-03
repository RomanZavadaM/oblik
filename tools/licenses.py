"""Збирає тексти ліцензій сторонніх компонентів у один файл для релізу."""
import json
import pathlib
import subprocess

meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked"]))
print("Сторонні компоненти oblik та їхні ліцензії.")
print("SQLite (у складі libsqlite3-sys) є суспільним надбанням (public domain).")
print("Код компонентів доступний за вказаними адресами; вони використані без змін.")
for p in sorted(meta["packages"], key=lambda p: (p["name"], p["version"])):
    if p["source"] is None:
        continue
    root = pathlib.Path(p["manifest_path"]).parent
    url = f"https://crates.io/crates/{p['name']}/{p['version']}"
    print(f"\n{'=' * 78}\n{p['name']} {p['version']} | {p.get('license') or 'див. файл'}")
    print(f"{url} {p.get('repository') or ''}")
    files = sorted(
        f for f in root.iterdir()
        if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT", "UNLICENSE"))
    )
    if not files:
        print("(у пакунку немає файлу з текстом ліцензії)")
    for f in files:
        print(f"\n--- {f.name} ---\n{f.read_text(encoding='utf-8', errors='replace').rstrip()}")
