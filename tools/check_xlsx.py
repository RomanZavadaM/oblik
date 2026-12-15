"""Незалежне читання структури тестових XLSX без встановлення пакетів."""
import posixpath
from decimal import Decimal
from pathlib import Path
import sys
import xml.etree.ElementTree as ET
import zipfile

S = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
REL = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id"


def check(path, names, counts):
    with zipfile.ZipFile(path) as book:
        assert book.testzip() is None
        assert len(book.namelist()) == len(set(book.namelist()))
        parts = {part: ET.fromstring(book.read(part)) for part in book.namelist()}
        assert "[Content_Types].xml" in parts and "_rels/.rels" in parts
        refs = {rel.get("Id"): posixpath.join("xl", rel.get("Target"))
                for rel in parts["xl/_rels/workbook.xml.rels"]}
        assert all(item in parts for item in refs.values())
        sheets = parts["xl/workbook.xml"].findall(f"{S}sheets/{S}sheet")
        assert [s.get("name") for s in sheets] == names
        result = []
        for sheet, count in zip(sheets, counts):
            xml = parts[refs[sheet.get(REL)]]
            rows = xml.findall(f"{S}sheetData/{S}row")
            assert len(rows) == count, (len(rows), count)
            assert not xml.findall(f".//{S}f")
            values = {}
            for cell in xml.iter(S + "c"):
                key = cell.get("r")
                assert key not in values
                if cell.get("t") == "inlineStr":
                    values[key] = cell.findtext(f"{S}is/{S}t")
                else:
                    values[key] = float(cell.findtext(S + "v"))
            result.append(values)
        return result


if __name__ == "__main__":
    with zipfile.ZipFile(sys.argv[1]) as z:
        codes = ET.fromstring(z.read("xl/worksheets/sheet3.xml"))
        n_codes = len(codes.findall(f"{S}sheetData/{S}row"))
        assert n_codes > 2
    summary, days, _, grid = check(sys.argv[1], ["Зведення", "За днями", "Позначення", "Місяць"],
                                   [3, 33, n_codes, 4])
    assert grid["C2"] == "1" and grid["AG2"] == "31"
    assert grid["D3"] == "Р" and grid["D4"] == 8
    assert grid["AH4"] == 22 and grid["AI4"] == summary["G3"]
    closing, = check(sys.argv[3], ["Перевірка"], [6])
    assert closing["D1"] == "91 → 791" and closing["D6"] == "791"
    assert closing["B3"] == "70" and closing["J3"] == 125
    assert closing["E5"] == closing["I5"] == 0.75
    assert summary["G3"] == 176
    assert days["B3"] == "2026-03-01" and days["B33"] == "2026-03-31"
    assert "З графіка" in days.values()
    report, = check(sys.argv[2], ["ЄСВ"], [6])
    assert report["E3"] == 140 and report["F3"] == 30.8
    assert report["J3"] == 33 and report["J4"] == -0.22
    print("Перевірено структуру XLSX, позначки, дати і числові підсумки.")

    ledger, = check(Path(sys.argv[3]).with_name("sample-report.xlsx"), ["Report"], [411])
    assert ledger["B2"] == "Debit" and ledger["C2"] == "Credit"
    for col, expected in [("B", "27.53"), ("C", "2.53")]:
        entries = [ledger[f"{col}{i}"] for i in range(3, 411)]
        assert all(isinstance(v, float) for v in entries if v != "")
        total = sum(Decimal(str(v)) for v in entries if v != "")
        assert total == Decimal(expected) == Decimal(str(ledger[col + "411"]))
    print("Account report XLSX: 408 entries, debit and credit totals OK")

    register, = check(Path(sys.argv[3]).with_name("sample-register.xlsx"), ["Register"], [204])
    assert register["A1"] == "Продажі" and register["C2"] == "Сума"
    assert register["A204"] == "15.01.2026" and register["C204"] == 5
    assert sum(Decimal(str(register[f"C{i}"])) for i in range(3, 205)) == Decimal("208.01")
    print("Register XLSX: 202 filtered rows, both pages OK")
