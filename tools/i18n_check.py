#!/usr/bin/env python3
"""Перевіряє, що кожен рядок інтерфейсу й повідомлення ядра має переклад усіма мовами."""
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
CYRILLIC = re.compile("[А-Яа-яІіЇїЄєҐґ]")
LITERAL = r'"((?:[^"\\]|\\.)*)"'


def read(path):
    return (ROOT / path).read_text(encoding="utf-8")


def text(raw):
    """Значення літерала Rust/JS; місця для значень зводяться до `{}`."""
    raw = re.sub(r"\\\n\s*", "", raw).replace('\\"', '"')
    return re.sub(r"\{[a-z_0-9]*(:[^{}]*)?\}", "{}", raw)


def needed():
    keys = {}

    def add(key, where):
        if CYRILLIC.search(key):
            keys.setdefault(key, where)

    for path in ["app/ui/app.js", "app/ui/work.js", "app/ui/presets.js", "app/ui/form.js", "app/ui/salary.js", "app/ui/payout.js", "app/ui/policy.js", "app/ui/timesheet.js", "app/ui/orders.js", "app/ui/military.js"]:
        for found in re.finditer(r"\bTR?\(\s*" + LITERAL, read(path)):
            add(found[1].replace('\\"', '"'), path)
    page = read("app/ui/index.html")
    for found in re.finditer(r">([^<>]+)<|(?:placeholder|aria-label)=\"([^\"]*)\"", page):
        add((found[1] or found[2]).strip(), "app/ui/index.html")

    # повідомлення: Error("…"), Error(format!("…")), broken("…"), at("…") тощо
    call = re.compile(
        r"\b(?:Error|broken|invalid|at)\(\s*(?:format!\(\s*)?" + LITERAL
        + r"|\bstage:\s*" + LITERAL
    )
    warning = re.compile(r"(?:\bwarn\(\s*[^,()]*,\s*|let text = )(?:format!\(\s*)?" + LITERAL)
    word = re.compile(r"\breference\([^()\"]*,\s*" + LITERAL)
    for path in sorted(ROOT.glob("crates/*/src/*.rs")):
        if path.name.endswith("tests.rs"):
            continue
        code = path.read_text(encoding="utf-8").split("#[cfg(test)]\nmod ")[0]
        code = re.sub(r"(?m)^\s*//.*$", "", code)
        for pattern in (call, word, warning):
            for found in pattern.finditer(code):
                add(text(next(g for g in found.groups() if g is not None)), path.name)
    # назви, які ядро й імпорт віддають вікнам як заголовки
    label = re.compile(r"(?:=>\s*(?:\{\s*)?|\btitle:\s*)" + LITERAL)
    for path in ["crates/import-1c/src/import.rs", "crates/core/src/sections.rs"]:
        for found in label.finditer(read(path).split("#[cfg(test)]\nmod ")[0]):
            add(text(found[1]), path)
    # назви розділів і полів облікової політики
    policy = read("crates/core/src/policy.rs")
    block = policy[policy.index("const SECTIONS") : policy.index("pub struct PolicyField")]
    title = re.compile(r"\btitle:\s*" + LITERAL + r"|\(\s*\"\w+\",\s*" + LITERAL + r",\s*Kind::")
    for found in title.finditer(block):
        add(text(found[1] or found[2]), "policy.rs")
    for key in ["так", "ні"]:
        add(key, "policy.rs")
    # назви кодів табеля та днів тижня
    sheet = read("crates/core/src/timesheet.rs")
    for found in re.finditer(r"\"\d\d\",\s*" + LITERAL, sheet[sheet.index("const CODES") : sheet.index("fn kind_of")]):
        add(text(found[1]), "timesheet.rs")
    for key in ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Нд"]:
        add(key, "timesheet.js")
    for line in read("crates/core/sections.txt").splitlines():
        if line.startswith("= "):
            add(line[2:].strip(), "sections.txt")
    # Причини відмов і підсумки обміну з файловою копією.
    for module in ("cd_export", "cd_post", "cd_clone", "cd_insert"):
        path = f"crates/import-1c/src/{module}.rs"
        for found in re.finditer(r"\brefuse\(\s*" + LITERAL, read(path)):
            add(text(found[1]), path)
    for key in ("пропущено — {}", "проведено, нових рядків руху {}",
                "проведення скасовано, вилучено рядків {}"):
        add(key, "cd_post.rs")
    return keys


def main():
    table = read("app/ui/strings.js")
    rows = json.loads(table[table.index("[") : table.rindex("]") + 1])
    problems, known = [], set()
    for row in rows:
        if len(row) != 8 or not all(row):
            problems.append(f"неповний рядок: {row[:1]}")
            continue
        if row[0] in known:
            problems.append(f"повтор: {row[0]}")
        known.add(row[0])
        wanted = row[0].count("{}")
        for value in row[1:]:
            if len(re.findall(r"\{\d*\}", value)) != wanted:
                problems.append(f"інша кількість місць: {row[0]} -> {value}")
    for key, where in needed().items():
        if key not in known:
            problems.append(f"немає перекладу ({where}): {key}")
    for problem in problems:
        print(problem)
    print(f"рядків у словнику: {len(rows)}, зауважень: {len(problems)}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
