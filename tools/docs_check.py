#!/usr/bin/env python3
"""Перевіряє, що публічна документація є всіма 8 мовами: README, настанови й опис поточної версії."""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
LANGS = ["en", "de", "es", "fr", "ko", "ja", "zh-CN"]
FLAGS = ["🇺🇦", "🇬🇧", "🇩🇪", "🇪🇸", "🇫🇷", "🇰🇷", "🇯🇵", "🇨🇳"]


def lines(path, prefix):
    return [line for line in path.read_text(encoding="utf-8").splitlines() if line.startswith(prefix)]


def main():
    problems = []
    version = re.search(r'(?m)^version = "(.*)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8")).group(1)
    notes = ROOT / "docs" / "releases" / f"v{version}.md"
    if not notes.exists():
        problems.append(f"немає опису випуску {notes.relative_to(ROOT)}")
    else:
        found = [h for h in lines(notes, "## ") if any(f in h for f in FLAGS)]
        if len(found) != len(FLAGS):
            problems.append(f"опис випуску {version}: мов {len(found)} із {len(FLAGS)}")
    test_notes = ROOT / "docs" / "releases" / "test-step1.md"
    headings = lines(test_notes, "## ") if test_notes.is_file() else []
    for flag in FLAGS:
        if sum(h.startswith("## " + flag + " ") for h in headings) != 1:
            problems.append(f"опис тестової гілки: перевірте {flag}")
    readme = (ROOT / "README.md")
    base = len(lines(readme, "- ")), len(lines(readme, "## "))
    guide = ROOT / "docs" / "GUIDE.md"
    guide_base = len(lines(guide, "## "))
    for lang in LANGS:
        for path, expected, prefixes in [
            (ROOT / "docs" / "i18n" / f"README.{lang}.md", base, ("- ", "## ")),
            (ROOT / "docs" / "i18n" / lang / "GUIDE.md", (guide_base,), ("## ",)),
        ]:
            if not path.exists():
                problems.append(f"немає {path.relative_to(ROOT)}")
                continue
            got = tuple(len(lines(path, p)) for p in prefixes)
            if got != tuple(expected):
                problems.append(f"{path.relative_to(ROOT)}: розділів/пунктів {got}, в українському {tuple(expected)}")
    for problem in problems:
        print(problem)
    print(f"документація: версія {version}, зауважень: {len(problems)}")
    return 1 if problems else 0


sys.exit(main())
