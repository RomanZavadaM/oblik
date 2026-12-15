"""Перевірка друку справжніх HTML-бланків через Chromium на вигаданих даних."""
import os
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import re
import subprocess

root = Path(os.environ["OBLIK_CASH_PDF_DIR"])
style = Path("app/ui/style.css").read_text(encoding="utf-8")
for form in ("ko1", "ko2", "payroll"):
    for warning in (("true", "false", "blank") if form == "ko1" else ("true", "false")):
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
        if form == "ko1":
            # У макеті ордер займає дві третини робочої ширини. Читаємо
            # окремо по обидва боки лінії відриву, щоб дубль не сховав пропуск.
            cut = round(width * 0.63)
            for x, w, expected in [(0, cut, amount), (cut, round(width) - cut, "120,05")]:
                part = subprocess.check_output([
                    "pdftotext", "-r", "72", "-x", str(x), "-y", "0", "-W", str(w),
                    "-H", str(round(height)), "-layout", pdf, "-"
                ], text=True)
                side = "".join(part.split())
                for field in ("TEST-042", "14.12.2026", "00000000", "Навчальнепідприємство",
                              "Прийнятовід:", "Перевіркадрукунавигаданихданих",
                              expected, "05копійок"):
                    assert field in side, (name, x, field, part)
                assert "Іншийконтрагент" not in side, (name, x)
                assert side.count("Тестовийучасник") == int(warning != "blank"), (name, x)
        else:
            assert compact.count("Тестовийучасник") == 1, name
        print(name, width, height, "OK")

# Перевіряємо справжні кнопки й обробники. Немає доступу до реальної бази.
index = Path("app/ui/index.html").read_text(encoding="utf-8")
ui = index[index.index('<div id="print"'):index.index('<script src="strings.js"')]
work = Path("app/ui/work.js").read_text(encoding="utf-8")
handlers = work[work.index("const sheet ="):work.index("async function accountCard(")]
fixture = root / "compare.html"
fixture.write_text(
    '<!doctype html><meta charset="utf-8">' + ui + """<script>
const $ = id => document.getElementById(id);
const T = text => text;
let writes = 0, prints = 0;
const view = {base: "sample"};
const invoke = async () => { writes++; };
const load = async (command, args) => {
  if (command === "print_window") { prints++; return; }
  return {html: "manual", current: "source", edited: true, changed: true,
          own: false, locked: args.form === "ko1"};
};
""" + handlers + """
(async () => {
  function check(ok, reason) { if (!ok) throw Error(reason); }
  await openPrint("demo", "ko1");
  check($("paper").innerHTML === "source", "posted source");
  check($("print-edit").hidden && $("print-reset").hidden, "posted lock");
  check(!$("print-compare").hidden, "compare");
  $("print-compare").click();
  check($("paper").innerHTML === "manual", "archive");
  $("print-run").click();
  check(prints === 0 && $("print-run").disabled, "archive print");
  $("print-compare").click();
  $("print-run").click();
  check(prints === 1 && $("paper").innerHTML === "source", "source print");
  await closePrint();
  await openPrint("demo", "bill");
  check($("paper").innerHTML === "manual" && !$("print-edit").hidden, "editable");
  $("print-compare").click();
  check($("print-edit").hidden && $("paper").innerHTML === "source", "preview");
  $("print-compare").click();
  $("print-edit").click();
  check($("print-compare").hidden, "editing");
  $("paper").textContent = "unsaved";
  $("print-cancel").click();
  check($("paper").innerHTML === "manual" && writes === 0, "unchanged");
  document.body.dataset.test = "passed";
})().catch(e => { document.body.dataset.error = String(e); });
</script>""", encoding="utf-8")
dom = subprocess.check_output(["google-chrome", "--headless", "--disable-gpu",
                               f"--user-data-dir={root / 'check-compare'}",
                               "--virtual-time-budget=2000", "--dump-dom", fixture.as_uri()],
                              text=True, timeout=60)
assert 'data-test="passed"' in dom, re.search(r"<body[^>]*>", dom)
print("Print comparison controls OK")

# Без Tauri, файлового діалогу та запису у 1С. Використовуємо справжнє вікно вибору.
app = Path("app/ui/app.js").read_text(encoding="utf-8")
picker = app[app.index("function selectFor1c("):app.index("async function toOneC(")]
dialog = index[index.index('<dialog id="export-documents">'):index.index('<dialog id="ask">')]
fixture = root / "choose.html"
fixture.write_text('<!doctype html><meta charset="utf-8">' + dialog + """
<script>
const $ = id => document.getElementById(id);
""" + picker + """
const T = (key, ...args) => key.replaceAll("{}", () => args.shift());
(async () => {
  const rows = [["aa", "same"], ["bb", "same"]];
  const ok = $("export-ok");
  let step = 0;
  const check = value => { step++; if (!value) throw Error("selection " + step); };
  check(exportSummary(false, 0, 2)[1]);
  check(exportSummary(false, 1, 2)[0] === "Проведено: 1. Пропущено: 1.");
  check(!exportSummary(false, 2, 2)[1]);
  check(exportSummary(true, 2, 2)[0] === "Скасовано проведень: 2. Пропущено: 0.");
  let answer = selectFor1c(rows);
  check(ok.disabled);
  $("export-list").querySelectorAll("input")[1].click();
  check(!ok.disabled);
  ok.click();
  check(JSON.stringify(await answer) === '["bb"]');
  answer = selectFor1c(rows);
  check(ok.disabled);
  $("export-all").click();
  check(!ok.disabled);
  $("export-documents").close("cancel");
  check((await answer).length === 0);
  answer = selectFor1c(rows);
  check(ok.disabled);
  $("export-all").click();
  ok.click();
  check((await answer).length === 2);
  await fetch("/passed");
})().catch(e => fetch("/failed-" + encodeURIComponent(e.message)));
</script>""", encoding="utf-8")


# Закриття dialog викликає close у наступному кадрі. Чекаємо на відповідь
# сторінки у справжньому часі, а не на знімок DOM одразу після завантаження.
class SelectionCheck(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/":
            data = fixture.read_bytes()
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
            return
        if self.path == "/passed" or self.path.startswith("/failed-"):
            self.server.outcome = self.path
        self.send_response(204)
        self.end_headers()


with ThreadingHTTPServer(("127.0.0.1", 0), SelectionCheck) as server:
    server.timeout = 1
    server.outcome = None
    url = f"http://127.0.0.1:{server.server_port}/"
    with subprocess.Popen(["google-chrome", "--headless", "--disable-gpu",
                           f"--user-data-dir={root / 'check-selection'}", url]) as browser:
        try:
            deadline = time.monotonic() + 30
            while server.outcome is None and time.monotonic() < deadline:
                server.handle_request()
            assert server.outcome == "/passed", server.outcome
        finally:
            browser.terminate()
print("1C selection OK")

# Перевіряємо звіт у тому самому середовищі Chromium.
subprocess.run(["python3", "tools/check_report.py"], check=True)
