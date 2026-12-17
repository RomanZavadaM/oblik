"""Перевірка реальних елементів звіту у Chromium із заміною лише команд бази."""
import os
from pathlib import Path
import subprocess

root = Path(os.environ["OBLIK_CASH_PDF_DIR"])
page = Path("app/ui/index.html").read_text(encoding="utf-8").split('<script src="strings.js"')[0]
work = Path("app/ui/work.js").read_text(encoding="utf-8")
work += "\n" + Path("app/ui/presets.js").read_text(encoding="utf-8")
fixture = root / "report.html"
fixture.write_text(page + """
<script>
const $ = id => document.getElementById(id), T = t => t, TR = T, lang = "uk";
let saved;
const archive = [];
const presets = new Map();
let label = "A";
const ask = async () => label;
const invoke = async (cmd, args) => {
  if (cmd === "report_presets") {
    if (args.change) {
      const [key, old, value] = args.change;
      if (value === null) presets.delete(key); else presets.set(key, value);
    }
    return [...presets];
  }
  if (cmd === "report_archive") return archive.map(a => ({ id: a.id, created: a.created, title: a.title, lines: a.rows.length }));
  if (cmd === "archive_save") {
    archive.push({ id: archive.length + 1, created: "2026-12-15 10:00:00", title: args.title, rows: args.rows, params: args.params });
    return archive.length;
  }
  if (cmd === "register_slice") {
    return {mode:"balance", columns:["Склад","Рядків","Сума"], rows:[["A","2","75,00"]]};
  }
  if (cmd === "archive_register") {
    archive.push({ id: archive.length + 1, created: "2026-12-15 10:00:00", title: args.title,
      rows: [[args.title, ""], ["Period", "Sum"], ["15.01.2026", "1,00"]], params: args.params });
    return archive.length;
  }
  if (cmd === "archive_rows") return archive.find(a => a.id === args.id);
  if (cmd === "archive_remove") { archive.splice(archive.findIndex(a => a.id === args.id), 1); return null; }
  if (cmd === "balance") return {rows:[{code:"30", id:"01", title:"Test"},{code:"70", id:"03", title:"Other"}]};
  if (cmd === "analytics_kinds") return [{id:"11", title:"Party"}];
  if (cmd === "account_balance") return {opening_debit:"7,00", opening_credit:"", closing_debit:"", closing_credit:"3,00"};
  if (cmd === "account_turnovers") {
    if (args.kind !== "11" || args.accounts.join(",") !== "01,03") throw Error("selection");
    return Array.from({length:408}, (_,i) => ({
      month:"2026-01", group_title:"Sample", group_id:"party", debit:i%2===0, kopecks:"1",
      entry:{debit_account:"301",credit_account:"70",debit_account_link:"02",credit_account_link:"03",
        document:i ? "B" : "Unique", id:String(i), period:"01.01.2026", amount:"0,01"}
    }));
  }
  if (cmd === "document") return {kind:"Документ", title:"Demo", prints:[], fields:[], parts:[], entries:[], movements:[]};
  if (cmd === "tables") return [
    {kind:"Регістр накопичення", title:"Sales", name:"Sales", rows:3, id:3},
    {kind:"Документ", title:"Hidden", name:"Hidden", rows:1, id:1},
    {kind:"Регістр відомостей", title:"Rate", name:"Rate", rows:1, id:4}
  ];
  if (cmd === "rows") return {dated:true, total:1, columns:["Period"], positions:[0],
    rows:[["15.01.2026"]], links:[[null]], documents:[args.table===3?"bb":null], groupable:[]};
  if (cmd === "esv_people") {
    const row = {organization:"A",person:"P",tax_code:"1",records:2,accrued:"1",base:"1",contribution:"1",
      extra_base:"0",extra:"0",total_base:"1",total:"1"};
    return {rows:[row], totals:row};
  }
  if (cmd === "pit_people") {
    const row = {organization:"A",person:"P",tax_code:"1",income_kind:"Salary",records:2,income:"1",tax:"1"};
    return {rows:[row], totals:row};
  }
  if (cmd === "export_workbook") { saved=args.register || args.report || (args.people && "people-" + args.people); return true; }
  return null;
};
</script><script>
""" + work + """
</script><script>
(async () => {
  const check = (ok, label) => { if (!ok) throw Error(label); };
  const tick = () => new Promise(resolve => setTimeout(resolve, 5));
  reset("A");
  $("work").hidden = false;
  $("from").value="2026-01-01"; $("to").value="2026-01-31";
  openReports(Object.fromEntries([["test", ["balance","journal","closing","cash","timesheet","esv"].map(key=>({key,title:key,run:()=>{}}))]]));
  const start = [...$("report-groups").querySelectorAll("button")].find(b=>b.textContent==="Звіт за рахунком");
  start.click(); await tick();
  $("br-add").click(); await tick();
  $("br-account").value="03"; $("br-account").dispatchEvent(new Event("change")); await tick();
  check($("br-extra").children.length===1,"extra account");
  $("br-kind").value="11"; $("br-month").checked=true;
  $("br-run").click(); await tick();
  check($("br-total").textContent.split("2,04").length===3,"totals");
  await tick();
  check($("br-balance").textContent.includes("7,00") && $("br-balance").textContent.includes("3,00"),"balances");
  $("br-pairs").click();
  check($("br-grid").querySelectorAll("tbody tr").length===2,"two opposite accounts");
  $("br-summary").click(); await tick();
  check(saved.length===5 && saved[4][1]==="2,04" && saved[4][2]==="2,04","summary total");
  const debit = saved.find(r=>r[0].includes(" · 70 · "));
  const credit = saved.find(r=>r[0].includes(" · 301 · "));
  check(debit[1]==="2,04" && debit[2]==="0,00","credit account on debit side");
  check(credit[1]==="0,00" && credit[2]==="2,04","debit account on credit side");
  $("br-grid").querySelector("tr.br-group").click();
  check($("br-grid").querySelector("tr.link"),"expand opposite account");
  $("br-pairs").click();
  const toggle = () => $("br-grid").querySelector("tr.br-group").click();
  toggle();
  check($("br-grid").querySelectorAll("tbody tr").length===1,"fold");
  $("br-export").click(); await tick();
  check(saved.length===411,"folded export");
  toggle();
  const next = () => $("br-pages").querySelector("button:last-child").click();
  next(); next();
  $("br-grid").querySelector("tbody tr.link").click(); await tick();
  check(view.current==="document" && view.doc.id==="399","document");
  $("document").querySelector(".back").click();
  check(view.current==="builder" && $("br-kind").value==="11","return");
  $("br-export").click(); await tick();
  check(saved.length===411 && saved.at(-1).at(-1)==="2,04","all pages");
  $("br-find").value="Unique"; $("br-find").dispatchEvent(new Event("input"));
  $("br-export").click(); await tick();
  check(saved.length===4 && saved[2][0]==="2026-01 · Sample","group");
  check(saved[3].at(-2)==="0,01" && saved[3].at(-1)==="0,00","filter");
  $("br-archive").click(); await tick();
  check(archive.length===1 && archive[0].rows.length===4 && archive[0].rows.at(-1).at(-2)==="0,01","archived rows");
  $("br-save").click(); await tick();
  check(presets.has("A"),"saved account");
  $("br-back").click();
  $("report-presets").querySelector("button").click(); await tick();
  check(JSON.parse(presets.get("A")).star, "favorite");
  $("report-presets").querySelector("button:nth-child(2)").click(); await tick();
  check($("br-find").value==="Unique" && $("br-total").textContent.includes("0,01"),"recalculate");
  clearTurnovers(true);
  check(!$("br-grid").children.length && !$("br-export").onclick,"clear");
  $("br-back").click();
  const registers = [...$("report-groups").querySelectorAll("button")].find(b=>b.textContent==="Регістри");
  registers.click(); await tick();
  check(view.table===4 && $("tables").querySelectorAll(".group").length===2,"register kinds");
  check(!$("tables").textContent.includes("Hidden"),"registers only");
  $("tables").lastElementChild.click(); await tick();
  $("data-from").value="2026-01-01";
  $("search-form").requestSubmit(); await tick();
  check(view.table===3 && !$("register-export").hidden,"register controls");
  $("register-export").click(); await tick();
  check(saved[0]===3 && saved[1].from==="2026-01-01","register export");
  $("rows-table").querySelector("tbody tr").click(); await tick();
  check(view.doc.id==="bb" && view.current==="document","recorder");
  $("document").querySelector(".back").click();
  check(view.current==="data" && $("data-from").value==="2026-01-01","register return");
  label="B"; $("register-save").click(); await tick();
  check(presets.has("B"),"saved register");
  $("register-back").click();
  $("report-presets").lastElementChild.children[1].click(); await tick();
  check(view.current==="data" && view.table===3 && $("data-from").value==="2026-01-01","register preset");
  check(!$("register-archive").hidden,"register archive button");
  $("register-archive").click(); await tick();
  check(archive.length===2 && archive[1].title.includes("Sales") && JSON.parse(archive[1].params).source==="register","register archived");
  archive.pop();
  check(!$("register-slice").hidden,"slice button");
  $("data-to").value="2026-01-31";
  $("register-slice").click(); await tick();
  check($("rows-table").querySelectorAll("tbody tr").length===1 && !$("slice-archive").hidden,"slice shown");
  $("slice-archive").click(); await tick();
  check(archive.length===2 && archive[1].rows.length===3 && JSON.parse(archive[1].params).source==="slice","slice archived");
  archive.pop(); await renderArchive($("report-archive"));
  $("register-back").click();
  check(view.current==="reports","report menu");
  check($("report-archive").querySelectorAll(".archive-item").length===1,"archive listed");
  $("report-archive").querySelector(".archive-item button").click(); await tick();
  check(view.current==="archive-view" && $("ar-title").textContent.includes("unique"),"archive opened");
  check($("ar-grid").querySelectorAll("tbody tr").length===2 && $("ar-count").textContent==="рядків: {}" && $("ar-note").textContent.length>0,"archive rows");
  saved=null; $("ar-export").click(); await tick();
  check(saved && saved.length===4,"archive export");
  $("ar-back").click();
  check(view.current==="reports","archive back");
  $("report-archive").querySelector(".archive-item button:last-child").click(); await tick();
  check(archive.length===0 && !$("report-archive").querySelector(".archive-item"),"archive removed");
  const analysis = [...$("report-groups").querySelectorAll("button")].find(b=>b.textContent==="Аналіз рахунку");
  analysis.click(); await tick();
  check($("br-pairs").checked && view.current==="builder","analysis shortcut");
  $("esv-month").value="2026-02";
  $("esv-people-run").click(); await tick();
  check($("esv-people-table").querySelectorAll("tbody tr").length===2 && !$("esv-people-xlsx").hidden,"esv people");
  saved=null; $("esv-people-xlsx").click(); await tick();
  check(saved==="people-esv","esv people export");
  check($("pit-people-xlsx").hidden,"pit hidden before run");
  $("pit-people-run").click(); await tick();
  check($("pit-people-table").querySelectorAll("tbody tr").length===2 && !$("pit-people-xlsx").hidden,"pit people");
  saved=null; $("pit-people-xlsx").click(); await tick();
  check(saved==="people-pit","pit people export");
  document.body.dataset.test="passed";
})().catch(e=>{document.body.dataset.error=String(e);});
</script>""", encoding="utf-8")
dom = subprocess.check_output(["google-chrome", "--headless", "--disable-gpu",
                               f"--user-data-dir={root / 'check-report'}",
                               "--virtual-time-budget=4000", "--dump-dom", fixture.as_uri()],
                              text=True, timeout=60)
assert 'data-test="passed"' in dom, dom[dom.find("<body"):dom.find("<body")+240]
print("Account and register navigation, filters and export OK")
