"""Перевірка друку справжніх HTML-бланків через Chromium на вигаданих даних."""
import os
from pathlib import Path
import re
import subprocess

root = Path(os.environ["OBLIK_CASH_PDF_DIR"])
style = Path("app/ui/style.css").read_text(encoding="utf-8")
for form in ("ko1", "ko2", "payroll"):
    for warning in ("true", "false"):
        name = f"{form}-{warning}"
        html = root / (name + ".html")
        pdf = html.with_suffix(".pdf")
        sample = html.read_text(encoding="utf-8")
        html.write_text(
            '<!doctype html><meta charset="utf-8"><style>' + style +
            '</style><body class="printing"><div id="print"><div id="paper">' +
            sample + '</div></div></body>', encoding="utf-8")
        subprocess.run(["google-chrome", "--headless", "--disable-gpu",
                        "--no-pdf-header-footer", f"--user-data-dir={root / name}",
                        f"--print-to-pdf={pdf}", html.as_uri()], check=True, timeout=60)
        info = subprocess.check_output(["pdfinfo", pdf], text=True)
        size = re.search(r"Page size:\s+([\d.]+) x ([\d.]+) pts", info)
        pages = 3 if name == "payroll-true" else 1
        assert size and re.search(rf"Pages:\s+{pages}\b", info), info
        width, height = map(float, size.groups())
        assert (width > height) == (form == "ko1"), info
        assert abs(min(width, height) - 595) < 3 and abs(max(width, height) - 842) < 3
        text = subprocess.check_output(["pdftotext", "-layout", pdf, "-"], text=True)
        compact = "".join(text.split())
        if form == "payroll":
            cash = warning == "true"
            assert ("TAXTEST" in compact) == (not cash), name
            assert ("BANKTEST" in compact) == (not cash), name
            assert compact.count("Учасник") == 13, name
            if cash:
                assert compact.count("Разомзааркушем") == 2, name
                assert compact.count("Відомістьперевірив") == 1, name
                assert all(f"STAFF{i:02}" in compact for i in range(1, 14)), name
            print(name, pages, "OK")
            continue
        amount = "120,04" if warning == "true" else "120,05"
        assert amount in compact and "TEST-042" in compact, name
        assert "05копійок" in compact and "361" in compact, name
        assert ("Перевіртепроводки" in compact) == (warning == "true"), name
        assert ("Квитанція" in compact) == (form == "ko1"), name
        assert compact.count("Тестовийучасник") == (2 if form == "ko1" else 1), name
        print(name, width, height, "OK")
