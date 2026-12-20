// Вікна відкритої бази. Лише показ: усі суми й відбори рахує ядро.
// Усі значення вставляються тільки як текст: вони походять із завантаженого файлу.
const PAGE = 200;
const SECTIONS = ["builder", "archive-view", "reports", "closing", "stock", "reconcile", "esv", "cash", "balance", "journal", "card", "analytics", "document", "form", "data", "policy", "generic", "timesheet", "orders", "military"];
const view = { base: null, session: 0 };

function reset(name) {
  Object.assign(view, {
    base: name, session: view.session + 1, current: "balance", history: [],
    sections: [], menu: [], menuKey: null, table: null, tableName: "", forms: [], doc: null, filter: {}, by: "", account: null, kinds: [], only: null,
  });
}

function el(tag, text, className) {
  const e = document.createElement(tag);
  if (text !== undefined) e.textContent = text;
  if (className) e.className = className;
  return e;
}

// запит; відповідь для вже закритої бази відкидається
async function load(command, args) {
  const session = view.session;
  $("error").textContent = "";
  document.body.classList.add("loading");
  try {
    const result = await invoke(command, { name: view.base, ...args });
    return session === view.session ? result : null;
  } catch (e) {
    if (session === view.session) $("error").textContent = TR(String(e));
    return null;
  } finally {
    document.body.classList.remove("loading");
  }
}

function show(section) {
  view.current = section;
  for (const id of SECTIONS) $(id).hidden = id !== section;
  mark();
}

// підсвічується розділ, з якого починався перегляд
function mark() {
  const first = view.history[0] ?? view.current;
  const root = typeof first === "object" ? "document" : first;
  const key = root === "data" ? (view.menuKey === "registers" ? "reports" : view.menuKey) : ["reports", "balance", "journal", "policy", "generic", "timesheet", "orders", "military", "cash", "esv", "closing", "reconcile", "stock"].includes(root) ? root : null;
  for (const b of $("tabs").children) b.classList.toggle("active", b.dataset.key === key);
  renderFlow();
}

// де ми зараз: розділ, а для картки об'єкта — ще й чия вона
const here = () => view.current === "document" ? { id: view.doc.id } : view.current;

function goBack(otherwise) {
  const previous = view.history.pop() ?? otherwise;
  if (typeof previous === "object") return openDocument(previous.id, true);
  // з відібраних проводок повертаємось до повної картки
  if (view.current === "card" && previous === "analytics") view.only = null;
  show(previous);
}

// перехід углиб із можливістю повернутися
function enter(section) {
  view.history.push(here());
  show(section);
}

function tab(section) {
  view.history = [];
  show(section);
}

// після запису чи вилучення перечитуються списки й відомість
async function refreshData() {
  if (reportState) invalidateTurnovers();
  if (view.journal) await showJournal(view.journalPage ?? 0);
  view.sections = await load("sections", {}) ?? view.sections;
  if (view.menuKey?.startsWith("s")) view.menu = view.sections[Number(view.menuKey.slice(1))]?.groups ?? view.menu;
  if (view.table !== null) {
    renderTables();
    if (view.by) await showGroups(); else await showRows(0);
  }
  const period = await load("data_period", {});
  if (period) {
    view.anchor = period[1].slice(0, 10);
    await loadCounts();
    if (!$("from").value) $("from").value = `${period[1].slice(0, 4)}-01-01`;
    if (!$("to").value || $("to").value < period[1]) $("to").value = period[1];
    await showBalance();
  }
}

// Ділянки обліку списком зліва; під ділянкою — її власні вікна.
const TAIL_SECTIONS = ["Інші документи", "Довідники"];

// «Що за чим» у ділянці: ланцюжки кроків, у кроці — документи на вибір.
const FLOWS = {
  "Банк і каса": [[["ПриходныйКассовыйОрдер"], ["РасходныйКассовыйОрдер"], ["АвансовыйОтчет"]], [["ПлатежноеПоручение"], ["СписаниеСРасчетногоСчета"]]],
  "Купівлі": [[["СчетНаОплатуПоставщика"], ["Доверенность"], ["ПоступлениеТоваровУслуг"], ["РегистрацияВходящегоНалоговогоДокумента", "ВозвратТоваровПоставщику"]]],
  "Продажі": [[["СчетНаОплатуПокупателю"], ["РеализацияТоваровУслуг", "РеализацияУслуг", "АктОбОказанииПроизводственныхУслуг"], ["НалоговаяНакладная"]]],
  "Склад": [[["ИнвентаризацияТоваровНаСкладе"], ["ОприходованиеТоваров", "СписаниеТоваров", "ПеремещениеТоваров"]]],
  "ОЗ і НМА": [[["ВводВЭксплуатациюОС"], ["ИзменениеСостоянияОС"], ["ПередачаОС"]]],
  "Зарплата і кадри": [[["ПриемНаРаботу"], ["КадровыйПеревод"], ["Увольнение"]], [["НачислениеЗарплаты"], ["ВедомостьНаВыплатуЗарплатыВКассу", "ВедомостьНаВыплатуЗарплатыВБанк", "ВедомостьНаВыплатуЗарплаты"]]],
};

function renderFlow() {
  const section = view.current === "data" && view.menuKey?.startsWith("s") ? view.sections?.[Number(view.menuKey.slice(1))] : null;
  const documents = (section?.groups ?? []).flatMap(g => g.tables).filter(t => t.kind === "Документ");
  const chains = [];
  for (const flow of FLOWS[section?.title] ?? []) {
    const steps = flow.map(names => names.map(n => documents.find(t => t.name === n)).filter(Boolean)).filter(s => s.length);
    if (steps.length < 2) continue;
    const chain = el("span", "", "chain");
    steps.forEach((step, i) => {
      if (i) chain.append(el("span", "→", "hint"));
      step.forEach((t, j) => {
        if (j) chain.append(el("span", "/", "hint"));
        const b = el("button", t.title);
        b.type = "button";
        b.onclick = () => selectTable(t);
        chain.append(b);
      });
    });
    chains.push(chain);
  }
  $("flow").hidden = !chains.length;
  $("flow").replaceChildren(...(chains.length ? [el("span", T("Що за чим:"), "hint"), ...chains] : []));
}

function tabList() {
  const own = {
    "Зарплата і кадри": [{ key: "orders", title: T("Накази"), run: openOrders }, { key: "timesheet", title: T("Табель"), run: openTimesheet },
      { key: "esv", title: T("Звірка ЄСВ"), run: openEsv },
      { key: "military", title: T("Військовий облік"), run: openMilitary }],
    "Банк і каса": [{ key: "cash", title: T("Касова книга"), run: openCash }],
    "Операції": [{ key: "journal", title: T("Журнал проводок"), run: openJournal },
      { key: "closing", title: T("Перед закриттям місяця"), run: openClosing }],
    "Звітність": [{ key: "balance", title: T("Відомість"), run: () => tab("balance") }],
  };
  // Обидва входи використовують ті самі обробники та відбори.
  const list = [{ key: "reports", title: T("Звіти"), run: () => openReports(own) }], tail = [];
  view.sections.forEach((s, i) => {
    const to = TAIL_SECTIONS.includes(s.title) ? tail : list;
    to.push({ key: `s${i}`, title: TR(s.title), run: () => openMenu(`s${i}`, s.groups) });
    for (const item of own[s.title] ?? []) to.push({ ...item, sub: true });
  });
  // вікна доступні й тоді, коли в базі немає їхньої ділянки
  const missing = Object.values(own).flat().filter(item => !list.some(t => t.key === item.key));
  list.push(...missing, ...tail,
    { key: "generic", title: T("Усі документи"), run: openGeneric },
    { key: "policy", title: T("Облікова політика"), run: openPolicy },
    { key: "all", title: T("Усі дані"), run: openAll });
  return list;
}

function openReports(own) {
  const actions = new Map(Object.values(own).flat().map(item => [item.key, item]));
  actions.set("analysis", { title: T("Аналіз рахунку"), run: () => openBuilder(null, true) });
  actions.set("registers", { title: T("Регістри"), run: () => openRegisters() });
  actions.set("stock", { title: T("Залишки й рух запасів"), run: openStock });
  actions.set("reconcile", { title: T("Акт звірки за даними обліку"), run: openReconcile });
  actions.set("builder", { title: T("Звіт за рахунком"), run: () => openBuilder() });
  const groups = [
    [T("Стандартні бухгалтерські"), ["balance","analysis","journal","closing"]],
    [T("Банк і каса"), ["cash"]],
    [T("Взаєморозрахунки"), ["reconcile"]],
    [T("Товари та матеріали"), ["stock"]],
    [T("Основні засоби"), []],
    [T("Зарплата і кадри"), ["timesheet","esv"]],
    [T("Податкові"), ["esv"]],
    [T("Фінансова звітність"), []],
    [T("Управлінські звіти"), []],
    [T("Універсальний конструктор"), ["builder", "registers"]],
    [T("Вибрані та власні звіти"), []],
    [T("Архів сформованих звітів"), []],
  ];
  const grid = $("report-groups");
  grid.replaceChildren();
  // Доступні звіти йдуть першими. Порожні групи не мають кнопок.
  for (const [title, keys] of groups.sort((a, b) => Number(!a[1].length) - Number(!b[1].length))) {
    const group = el("div", undefined, "report-group");
    group.append(el("h3", title));
    for (const key of keys) {
      const item = actions.get(key);
      const button = el("button", key === "balance" ? T("Оборотно-сальдова відомість") : item.title);
      button.type = "button";
      button.onclick = item.run;
      group.append(button);
    }
    if (keys.includes("balance")) group.append(el("small", T("Виберіть рахунок у відомості, щоб відкрити його картку."), "hint"));
    if (title === T("Вибрані та власні звіти")) {
      const box = el("div");
      group.append(box);
      renderPresets(box);
    } else if (title === T("Архів сформованих звітів")) {
      const box = el("div");
      group.append(box);
      renderArchive(box);
    } else if (!keys.length) group.append(el("small", T("Поки немає звітів"), "hint"));
    grid.append(group);
  }
  tab("reports");
  grid.scrollTop = 0;
}

function renderTabs() {
  $("tabs").replaceChildren(...tabList().map(t => {
    const b = el("button", t.title, t.sub ? "tab sub" : "tab");
    b.type = "button";
    b.dataset.key = t.key;
    b.onclick = t.run;
    return b;
  }));
  mark();
}

// усі таблиці за видами: нічого не приховано
async function openAll() {
  const all = await load("tables", {});
  if (!all) return;
  const groups = [];
  for (const t of all) {
    if (groups.at(-1)?.title !== t.kind) groups.push({ title: t.kind, tables: [] });
    groups.at(-1).tables.push(t);
  }
  openMenu("all", groups);
}

// Виводимо записи джерела без припущень про залишки або останній зріз.
async function openRegisters(preset = null) {
  const all = await load("tables", {});
  if (!all || view.current !== "reports") return;
  const groups = ["Регістр відомостей", "Регістр накопичення"]
    .map(title => ({ title, tables: all.filter(t => t.kind === title) }))
    .filter(g => g.tables.length);
  if (preset) {
    const source = groups.flatMap(g => g.tables).find(t => t.name === preset.name && t.kind === preset.kind);
    if (!source) return invalidPreset();
    const sample = await load("rows", { table: source.id, filter: {}, page: 0 });
    if (!sample || view.current !== "reports") return;
    if (preset.schema !== JSON.stringify([sample.positions, sample.columns])) return invalidPreset();
    openMenu("registers", groups, source);
    await restoreRegister(preset, source);
    return;
  }
  openMenu("registers", groups);
  if (!groups.length) $("table-title").textContent = T("Немає імпортованих регістрів.");
}

$("register-back").onclick = () => tab("reports");
$("register-export").onclick = async () => {
  const { table, filter } = view;
  if (view.menuKey !== "registers" || table === null || view.by !== "") return;
  const done = await load("export_workbook", {
    month: view.tableName, esv: false, title: T("Зберегти книгу Excel"), register: [table, filter]
  });
  if (done && table === view.table && filter === view.filter) $("register-saved").textContent = T("Збережено в таблицю.");
};

// Залишок (регістр накопичення) або останні записи (регістр відомостей) на дату «по».
$("register-slice").onclick = async () => {
  const { table } = view;
  if (view.menuKey !== "registers" || table === null || view.by !== "") return;
  const date = $("data-to").value;
  const slice = await load("register_slice", { table, date });
  if (!slice || table !== view.table) return;
  const balance = slice.mode === "balance";
  const label = balance ? T("Залишок на {}", date) : T("Останні записи на {}", date);
  const first = slice.columns.indexOf("Рядків");
  $("rows-pager").replaceChildren(el("span", label + " · " + T("рядків: {}", slice.rows.length)));
  $("rows-table").replaceChildren(table_(slice.columns.map(TR), slice.rows, balance ? first : -1));
  view.slice = { label, date, slice };
  $("slice-archive").hidden = !slice.rows.length;
};

$("slice-archive").onclick = async () => {
  const shown = view.slice;
  if (!shown) return;
  const head = shown.slice.columns.map(() => "");
  head[0] = view.tableName + " · " + shown.label;
  const rows = [head, shown.slice.columns, ...shown.slice.rows];
  const params = JSON.stringify({ source: "slice", table: view.tableName, date: shown.date, mode: shown.slice.mode });
  const id = await load("archive_save", { title: head[0], params, rows });
  if (id === null) return;
  $("register-saved").textContent = T("Збережено в архів.");
  const box = $("report-archive");
  if (box) await renderArchive(box);
};

function table_(headers, rows, numericFrom) {
  return table(headers, rows.map(cells => ({ cells })), i => numericFrom >= 0 && i >= numericFrom);
}

$("register-archive").onclick = async () => {
  const { table, filter } = view;
  if (view.menuKey !== "registers" || table === null || view.by !== "") return;
  const title = [view.tableName, filter.search, filter.from, filter.to].filter(Boolean).join(" · ");
  const params = JSON.stringify({ source: "register", table: view.tableName, filter });
  const id = await load("archive_register", { table, filter, title, params });
  if (id === null || table !== view.table || filter !== view.filter) return;
  $("register-saved").textContent = T("Збережено в архів.");
  const box = $("report-archive");
  if (box) await renderArchive(box);
};

function openMenu(key, groups, source = null) {
  $("register-save").hidden = true;
  $("register-back").hidden = $("register-hint").hidden = key !== "registers";
  $("register-saved").textContent = "";
  $("register-export").hidden = key !== "registers" || view.table === null || view.by !== "";
  $("register-slice").hidden = key !== "registers" || view.table === null || view.by !== "";
  $("slice-archive").hidden = true;
  $("register-archive").hidden = key !== "registers" || view.table === null || view.by !== "";
  const same = view.menuKey === key;
  view.menu = groups;
  view.menuKey = key;
  tab("data");
  if (same && key !== "registers") return renderTables();
  $("register-export").hidden = true;
  $("register-slice").hidden = true;
  $("slice-archive").hidden = true;
  $("register-archive").hidden = true;
  $("table-filter").value = "";
  // у розділі відразу відкривається перший журнал
  if (source) return;
  if (key !== "all" && groups[0]) return selectTable(groups[0].tables[0]);
  view.table = null;
  view.filter = {};
  $("new-doc").hidden = true;
  $("table-title").textContent = T("Виберіть зліва");
  $("rows-table").replaceChildren();
  $("rows-pager").replaceChildren();
  $("group").replaceChildren();
  $("dates").hidden = $("group-off").hidden = $("all-fields-label").hidden = true;
  renderTables();
}

async function openWork(name) {
  clearTurnovers();
  reset(name);
  $("title").textContent = name;
  $("lock").textContent = "";
  showLock();
  for (const id of ["time-saved", "esv-saved", "closing-saved", "reconcile-saved", "stock-saved"]) $(id).textContent = "";
  $("ledger-company").replaceChildren(new Option(T("Усі організації"), ""));
  for (const id of ["closing-table", "order-result", "esv-table", "reconcile-table", "stock-table", "balance-table", "journal-table", "journal-pager", "journal-sum", "card-table", "analytics-table", "document-body", "rows-table", "tables", "rows-pager", "group", "tabs", "flow", "policy-sections", "policy-body", "time-body", "order-body"]) $(id).replaceChildren();
  Object.assign(timeView, { month: "", data: null, who: null, regimes: [], edit: null, leaves: [], leave: null });
  Object.assign(orderView, { year: "", data: null, edit: null, people: [], month: "" });
  Object.assign(policyView, { section: null, series: "", data: null, edit: null });
  Object.assign(generic, { specs: [], spec: null, entry: null, id: "", drafts: [], titles: {} });
  $("table-title").textContent = T("Виберіть зліва");
  $("search").value = $("table-filter").value = $("data-from").value = $("data-to").value = "";
  $("dates").hidden = $("group-off").hidden = $("all-fields-label").hidden = $("new-doc").hidden = true;
  $("all-fields").checked = false;
  $("launcher").hidden = true;
  $("work").hidden = false;
  show("balance");
  for (const id of ["from", "to", "debit", "credit", "search", "party", "min", "max", "kind", "problem"]) $(`journal-${id}`).value = "";
  $("journal-view").value = "list";
  $("journal-problems").replaceChildren();
  view.journal = null;
  view.formData = new Map();
  view.sections = await load("sections", {}) ?? [];
  view.forms = await load("forms", {}) ?? [];
  renderTabs();
  const period = await load("data_period", {});
  view.first = period?.[0].slice(0, 10) ?? null;
  view.anchor = period?.[1].slice(0, 10) ?? null;
  await loadCounts();
  if (!period) {
    $("balance-table").replaceChildren(el("p", T("У базі немає проводок. Завантажте дані з 1С у списку баз."), "hint"));
    $("from").value = $("to").value = "";
    return;
  }
  // за замовчуванням — рік останньої проводки
  $("from").value = `${period[1].slice(0, 4)}-01-01`;
  $("to").value = period[1];
  await showBalance();
}

const dateUa = d => d.split("-").reverse().join(".");

// значення з посиланням відкриває картку свого об'єкта; кожна частина — свою
function linked(text, link) {
  if (Array.isArray(link)) {
    const all = document.createDocumentFragment();
    link.forEach((part, i) => all.append(...(i ? ["; "] : []), linked(part.text, part.id)));
    return all;
  }
  if (!link) return document.createTextNode(text ?? "");
  const a = el("a", text);
  a.href = "#";
  a.onclick = e => {
    e.preventDefault();
    e.stopPropagation();
    openDocument(link);
  };
  return a;
}

function table(headers, rows, numeric, short = () => false) {
  const t = el("table");
  const head = t.createTHead().insertRow();
  headers.forEach(h => head.append(el("th", h)));
  const body = t.createTBody();
  for (const { cells, onclick, className, links } of rows) {
    const tr = body.insertRow();
    if (className) tr.className = className;
    if (onclick) { tr.onclick = onclick; tr.classList.add("link"); }
    cells.forEach((c, i) => {
      const td = el("td", undefined, numeric(i) ? "num" : short(i) ? "short" : "");
      td.append(linked(c, links?.[i]));
      tr.append(td);
    });
  }
  return t;
}

async function showBalance() {
  const request = view.balanceRequest = {};
  const session = view.session;
  const picker = $("ledger-company");
  const key = picker.dataset.session === String(session) ? picker.value : "";
  $("balance-table").replaceChildren();
  const companies = await load("ledger_companies", {});
  if (!companies || request !== view.balanceRequest || session !== view.session) return;
  picker.dataset.session = String(session);
  picker.replaceChildren(new Option(T("Усі організації"), ""));
  for (const [id, name] of companies) picker.add(new Option(id === "-" ? T("Без організації") : name || id, id));
  if (key && !companies.some(([id]) => id === key)) picker.add(new Option(T("Немає проводок"), key));
  picker.value = key;
  const period = { from: $("from").value, to: $("to").value, company: key };
  const label = picker.selectedOptions[0]?.textContent || "";
  const balance = await load("balance", period);
  if (!balance || request !== view.balanceRequest || session !== view.session) return;
  const rows = balance.rows.map(r => ({
    cells: [r.code, r.title, ...r.cells],
    className: `level${Math.min(r.level, 3)}${r.off_balance ? " off" : ""}`,
    onclick: () => openCard(r, period, label),
  }));
  rows.push({ cells: ["", T("Разом (без позабалансових)"), ...balance.total], className: "total" });
  $("balance-table").replaceChildren(table(
    [T("Рахунок"), T("Назва"), T("Сальдо поч. Дт"), T("Сальдо поч. Кт"), T("Оборот Дт"), T("Оборот Кт"), T("Сальдо кін. Дт"), T("Сальдо кін. Кт")],
    rows, i => i > 1, i => i === 0));
}

// журнал проводок: спершу за період відомості, далі за власний відбір
// касова книга й журнал ордерів відкриваються одразу як друковані форми
for (const id of ["time", "esv", "closing"]) {
  const button = $(id + "-xlsx");
  $(id + "-month").addEventListener("input", () => { $(id + "-saved").textContent = ""; });
  button.onclick = async () => {
    const field = $(id + "-month");
    const status = $(id + "-saved");
    status.textContent = "";
    if (!field.value || !field.reportValidity()) return;
    button.disabled = true;
    try {
      const month = field.value;
      const overhead = id === "closing" ? $("closing-overhead").checked : null;
      const done = await load("export_workbook", { month, overhead, esv: id === "esv", title: T("Зберегти книгу Excel") });
      if (done && month === field.value && (overhead === null || overhead === $("closing-overhead").checked)) status.textContent = T("Збережено в таблицю.");
    } finally {
      button.disabled = false;
    }
  };
}

function openClosing() {
  tab("closing");
  $("closing-month").value = ($("to").value || view.anchor || "").slice(0, 7);
  $("closing-overhead").checked = false;
  clearClosing();
}

function clearClosing() {
  $("closing-saved").textContent = "";
  view.closingRequest = null;
  $("closing-table").replaceChildren();
}

$("closing-form").oninput = clearClosing;
$("closing-form").onsubmit = async e => {
  e.preventDefault();
  clearClosing();
  const request = view.closingRequest = {};
  const session = view.session;
  const month = $("closing-month").value;
  const overhead = $("closing-overhead").checked;
  const rows = await load("closing_review", { month, overhead });
  if (!rows || request !== view.closingRequest || session !== view.session) return;
  const out = $("closing-table");
  if (!rows.length) {
    out.textContent = T("Немає сальдо й оборотів за вибраними рахунками.");
    return;
  }
  const headers = [T("Організація"), T("Рахунок"), T("Назва"), T("Рахунок результату"),
    T("Сальдо поч. Дт"), T("Сальдо поч. Кт"), T("Оборот Дт"), T("Оборот Кт"), T("Сальдо кін. Дт"), T("Сальдо кін. Кт")];
  out.replaceChildren(table(headers, rows.map(r => ({
    cells: [r.company || T("Без організації"), r.code, r.title, r.target || "—", ...r.cells],
  })), i => i >= 4));
};

const ESV_XML_TEMPLATE = `{
  "tin": "", "name": "", "c_reg": 0, "c_raj": 0, "c_sti": 0, "fill_date": "",
  "boss_tin": "", "boss_name": "", "katottg": "", "address": "", "zip": "", "sti_name": "", "kved": "",
  "verified_cases": []
}`;

// Файли XML складаються в обраній теці; реквізити запам'ятовуються окремо для кожної бази.
$("esv-xml-run").onclick = async () => {
  const month = $("esv-month").value;
  if (!month) return;
  const header = $("esv-xml-header").value;
  localStorage.setItem("esvxml:" + view.base, header);
  const saved = await load("esv_xml", { month, header, pit: $("esv-xml-pit").checked, title: T("Виберіть теку для файлів XML") });
  if (saved && saved.length) $("esv-saved").textContent = T("Збережено файлів: {}", saved.length);
};

// Залишки й рух запасів: лише читання проводок.
function openStock() {
  enter("stock");
  $("stock-table").replaceChildren();
  $("stock-to").value = $("to").value || view.anchor || "";
  $("stock-from").value = $("stock-to").value ? $("stock-to").value.slice(0, 4) + "-01-01" : "";
}

$("stock-form").onsubmit = async e => {
  e.preventDefault();
  const out = $("stock-table");
  out.replaceChildren();
  const found = await load("stock", { from: $("stock-from").value, to: $("stock-to").value });
  if (!found) return;
  const head = [T("Рахунок"), T("Номенклатура"), T("Склад"), T("Кількість на початок"), T("Сума на початок"),
    T("Кількість прихід"), T("Сума прихід"), T("Кількість витрата"), T("Сума витрата"), T("Кількість на кінець"), T("Сума на кінець")];
  if (!found.rows.length) return out.append(el("p", T("немає рядків"), "hint"));
  const rows = found.rows.map(r => ({ cells: [r.account, r.item || T("(порожньо)"), r.store, r.opening_quantity, r.opening,
    r.in_quantity, r.incoming, r.out_quantity, r.outgoing, r.closing_quantity, r.closing] }));
  rows.push({ cells: ["", T("Разом"), "", "", found.opening, "", found.incoming, "", found.outgoing, "", found.closing], className: "total" });
  out.append(table(head, rows, i => i >= 3));
};

$("stock-xlsx").onclick = async () => {
  const status = $("stock-saved");
  status.textContent = "";
  if (!$("stock-form").reportValidity()) return;
  const done = await load("stock_xlsx", { from: $("stock-from").value, to: $("stock-to").value, title: T("Зберегти книгу Excel") });
  if (done) status.textContent = T("Збережено в таблицю.");
};

// Акт звірки: лише читання проводок контрагента.
async function openReconcile() {
  enter("reconcile");
  $("reconcile-table").replaceChildren();
  $("reconcile-to").value = $("to").value || view.anchor || "";
  $("reconcile-from").value = $("reconcile-to").value ? $("reconcile-to").value.slice(0, 4) + "-01-01" : "";
  const parties = await load("reconcile_parties", {});
  if (!parties || view.current !== "reconcile") return;
  $("reconcile-party").replaceChildren(...parties.map(p => {
    const option = el("option", p.title);
    option.value = p.id;
    return option;
  }));
  if (!parties.length) $("reconcile-table").append(el("p", T("У проводках немає контрагентів."), "hint"));
}

$("reconcile-form").onsubmit = async e => {
  e.preventDefault();
  const out = $("reconcile-table");
  out.replaceChildren();
  const found = await load("reconcile", { party: $("reconcile-party").value, from: $("reconcile-from").value, to: $("reconcile-to").value });
  if (!found) return;
  const head = [T("Дата"), T("Документ"), T("Рахунки"), T("Дебет"), T("Кредит")];
  const total = (title, debit, credit) => ({ cells: ["", title, "", debit, credit] });
  out.append(table(head, [
    total(T("Сальдо на початок"), found.opening_debit, found.opening_credit),
    ...found.rows.map(r => ({ cells: [r.date, r.document, r.accounts, r.debit, r.credit] })),
    total(T("Обороти за період"), found.turnover_debit, found.turnover_credit),
    total(T("Сальдо на кінець"), found.closing_debit, found.closing_credit),
  ], i => i >= 3));
};

// Друкована форма складається з проводок щоразу; правки її тут не зберігаються.
$("reconcile-print").onclick = async () => {
  if (!$("reconcile-form").reportValidity()) return;
  const html = await load("reconcile_form", { party: $("reconcile-party").value, from: $("reconcile-from").value, to: $("reconcile-to").value });
  if (!html) return;
  Object.assign(sheet, { id: null, form: null, before: null, edited: false, changed: false });
  $("paper").innerHTML = html;
  $("print-own").hidden = true;
  $("print-error").textContent = "";
  printState();
  $("print-edit").hidden = true;
  $("print").hidden = false;
  document.body.classList.add("printing");
};

$("reconcile-xlsx").onclick = async () => {
  const status = $("reconcile-saved");
  status.textContent = "";
  if (!$("reconcile-form").reportValidity()) return;
  const done = await load("reconcile_xlsx", { party: $("reconcile-party").value, from: $("reconcile-from").value, to: $("reconcile-to").value, title: T("Зберегти книгу Excel") });
  if (done) status.textContent = T("Збережено в таблицю.");
};

function openEsv() {
  tab("esv");
  $("esv-table").replaceChildren();
  $("esv-month").value = ($("to").value || view.anchor || "").slice(0, 7);
  $("esv-xml-header").value = localStorage.getItem("esvxml:" + view.base) || ESV_XML_TEMPLATE;
}

$("esv-month").oninput = () => {
  view.esvRequest = null;
  view.peopleRequest = null;
  view.pitRequest = null;
  $("esv-people-table").replaceChildren();
  $("pit-people-table").replaceChildren();
  $("esv-people-xlsx").hidden = true;
  $("pit-people-xlsx").hidden = true;
  $("esv-table").replaceChildren();
};

$("esv-form").onsubmit = async e => {
  e.preventDefault();
  const month = $("esv-month").value;
  const request = view.esvRequest = {};
  const out = $("esv-table");
  out.replaceChildren();
  const rows = await load("esv_review", { month });
  if (!rows || request !== view.esvRequest || $("esv-month").value !== month) return;
  if (!rows.length) {
    out.textContent = T("За цей місяць немає активних записів ЄСВ.");
    return;
  }
  const headers = [T("Організація"), T("Стаття"), T("Тип нарахування"), T("Записів"),
    T("База без доплати"), T("Внесок без доплати"), T("База доплати"), T("Доплата ЄСВ"),
    T("База разом"), T("ЄСВ разом")];
  const data = rows.map(r => ({ cells: [r.organization, r.article, r.kind, String(r.records),
    r.base, r.contribution, r.extra_base, r.extra, r.total_base, r.total] }));
  out.replaceChildren(table(headers, data, i => i >= 3));
};

// Відомість по особах: ті самі активні рядки регістру, згруповані за фізособою.
$("esv-people-run").onclick = async () => {
  const field = $("esv-month");
  if (!field.value || !field.reportValidity()) return;
  const month = field.value;
  const request = view.peopleRequest = {};
  const out = $("esv-people-table");
  out.replaceChildren();
  $("esv-people-xlsx").hidden = true;
  const data = await load("esv_people", { month });
  if (!data || request !== view.peopleRequest || field.value !== month) return;
  if (!data.rows.length) {
    out.textContent = T("За цей місяць немає активних записів ЄСВ.");
    return;
  }
  const headers = [T("Організація"), T("Особа"), T("ІПН"), T("Записів"), T("Нараховано"),
    T("База без доплати"), T("Внесок без доплати"), T("База доплати"), T("Доплата ЄСВ"),
    T("База разом"), T("ЄСВ разом")];
  const line = r => ({ cells: [r.organization, r.person, r.tax_code, String(r.records), r.accrued,
    r.base, r.contribution, r.extra_base, r.extra, r.total_base, r.total] });
  const rows = [...data.rows.map(line), { ...line(data.totals), className: "total" }];
  rows[rows.length - 1].cells[0] = T("Разом");
  out.replaceChildren(table(headers, rows, i => i >= 3, i => i === 2));
  $("esv-people-xlsx").hidden = false;
};

// ПДФО по особах: лише нараховане за видом доходу, без виплати й перерахування.
$("pit-people-run").onclick = async () => {
  const field = $("esv-month");
  if (!field.value || !field.reportValidity()) return;
  const month = field.value;
  const request = view.pitRequest = {};
  const out = $("pit-people-table");
  out.replaceChildren();
  $("pit-people-xlsx").hidden = true;
  const data = await load("pit_people", { month });
  if (!data || request !== view.pitRequest || field.value !== month) return;
  if (!data.rows.length) {
    out.textContent = T("За цей місяць немає активних записів ПДФО.");
    return;
  }
  const headers = [T("Організація"), T("Особа"), T("ІПН"), T("Вид доходу"), T("Записів"),
    T("Нараховано доходу"), T("Нараховано ПДФО")];
  const line = r => ({ cells: [r.organization, r.person, r.tax_code, r.income_kind, String(r.records), r.income, r.tax] });
  const rows = [...data.rows.map(line), { ...line(data.totals), className: "total" }];
  rows[rows.length - 1].cells[0] = T("Разом");
  out.replaceChildren(table(headers, rows, i => i >= 4, i => i === 2));
  $("pit-people-xlsx").hidden = false;
};

$("pit-people-xlsx").onclick = async () => {
  const field = $("esv-month");
  if (!field.value) return;
  const month = field.value;
  const done = await load("export_workbook", { month, esv: true, people: "pit", title: T("Зберегти книгу Excel") });
  if (done && month === field.value) $("esv-saved").textContent = T("Збережено в таблицю.");
};

$("esv-people-xlsx").onclick = async () => {
  const field = $("esv-month");
  if (!field.value) return;
  const month = field.value;
  const done = await load("export_workbook", { month, esv: true, people: "esv", title: T("Зберегти книгу Excel") });
  if (done && month === field.value) $("esv-saved").textContent = T("Збережено в таблицю.");
};

async function openCash() {
  tab("cash");
  resetOrderCheck();
  const org = $("cash-org");
  const session = view.session;
  const chosen = org.dataset.session === String(session) ? org.value : "";
  org.dataset.session = String(session);
  org.replaceChildren(new Option(T("Виберіть організацію каси."), ""));
  const picker = $("cash-currency");
  const keep = picker.dataset.session === String(view.session) ? picker.value : "";
  picker.dataset.session = String(view.session);
  picker.replaceChildren(new Option(T("Національна валюта"), ""));
  if (!$("cash-from").value) $("cash-from").value = periodStart() || (view.first ?? $("from").value);
  if (!$("cash-to").value) $("cash-to").value = $("to").value;
  const companies = await load("cash_organizations", {});
  if (!companies || session !== view.session) return;
  for (const [key, title] of companies) org.add(new Option(key === "-" ? T("Без організації") : title || key, key));
  if (companies.length === 1) org.value = companies[0][0];
  else if (!companies.length) org.replaceChildren(new Option(T("Без організації"), "-"));
  else if (companies.some(([key]) => key === chosen)) org.value = chosen;
  const currencies = await load("cash_currencies", {});
  if (!currencies || session !== view.session) return;
  for (const [key, title] of currencies) picker.add(new Option(title, key));
  if (currencies.some(([key]) => key === keep)) picker.value = keep;
}

function resetOrderCheck() {
  view.orderCheck = null;
  $("order-result").replaceChildren();
}

$("cash-from").addEventListener("input", resetOrderCheck);
$("order-check").onclick = async () => {
  const start = $("cash-from");
  if (!start.reportValidity()) return;
  resetOrderCheck();
  const year = start.value.slice(0, 4);
  const request = view.orderCheck = {};
  const session = view.session;
  const groups = await load("check_orders", { year });
  if (!groups || request !== view.orderCheck || session !== view.session) return;
  const out = $("order-result");
  out.append(el("h3", T("Нумерація ордерів за {} рік", year)));
  out.append(el("p", T("Враховано непроведені ордери. Позначені на видалення пропущено."), "hint"));
  if (!groups.length) out.append(el("p", T("За цей рік ордерів немає.")));
  const issues = { invalid: T("Немає додатного числового номера"), duplicate: T("Повтор номера"), gap: T("Можливий пропуск") };
  for (const g of groups) {
    const title = g.incoming ? T("Прибутковий касовий ордер (КО-1)") : T("Видатковий касовий ордер (КО-2)");
    out.append(el("h4", [g.company || T("Без організації"), title, T("Перевірено ордерів — {}", g.checked)].join(" · ")));
    if (!g.findings.length) out.append(el("p", T("Повторів і пропусків не знайдено.")));
    else out.append(table([T("Номер"), T("Дата"), T("Результат звірки")], g.findings.map(r => ({
      cells: [r.number || "—", r.date, issues[r.issue]], links: [r.id, r.id, null],
    })), () => false));
  }
};

$("cash-form").onsubmit = async e => {
  e.preventDefault();
  const which = e.submitter?.value === "journal" ? "journal" : "book";
  const options = { first: Number($("cash-first").value), limit: Number($("cash-limit").value),
    organization: $("cash-org").value, currency: $("cash-currency").value };
  const forms = await load("cash_forms", { from: $("cash-from").value, to: $("cash-to").value, options });
  if (!forms) return;
  if (forms.shortage && !await ask(T("Від’ємний залишок каси за {}. Відкрити звіт?", forms.shortage))) return;
  Object.assign(sheet, { id: null, form: null, before: null, edited: false, changed: false });
  $("paper").innerHTML = forms[which];
  $("print-own").hidden = true;
  $("print-error").textContent = "";
  printState();
  // правки бланка тут не зберігаються: форма щоразу складається з проводок
  $("print-edit").hidden = true;
  $("print").hidden = false;
  document.body.classList.add("printing");
};

async function openJournal() {
  tab("journal");
  if (view.journal) return;
  $("journal-from").value = periodStart() || (view.first ?? $("from").value);
  $("journal-to").value = $("to").value;
  if ($("journal-from").value && $("journal-to").value) await formJournal();
}

const JOURNAL_FIELDS = { debit: "journal-debit", credit: "journal-credit", search: "journal-search",
  party: "journal-party", min: "journal-min", max: "journal-max", kind: "journal-kind", org: "journal-org", problem: "journal-problem" };
const JOURNAL_SORTS = { 0: "period", 1: "doc", 2: "dt", 5: "ct", 8: "amount" };

async function formJournal() {
  const old = view.journal?.filter;
  const filter = Object.fromEntries(Object.entries(JOURNAL_FIELDS).map(([key, id]) => [key, $(id).value]));
  if (old?.sort) { filter.sort = old.sort; filter.desc = old.desc; }
  const asked = view.journal = { from: $("journal-from").value, to: $("journal-to").value, filter };
  await fillKinds(asked);
  if (asked !== view.journal) return;
  filter.kind = $("journal-kind").value;
  filter.org = $("journal-org").value;
  await showJournal(0);
  showProblems(asked);
}

// види документів, що є в періоді, з кількістю проводок; поточний вибір зберігається
async function fillKinds(asked) {
  const kinds = await load("journal_groups", { from: asked.from, to: asked.to, filter: { ...asked.filter, kind: "" }, by: "kind" });
  if (!kinds || asked !== view.journal) return;
  const keep = asked.filter.kind;
  const options = kinds.map(k => new Option(`${k.key === "none" ? T("Без документа") : k.title} (${k.count})`, k.key));
  $("journal-kind").replaceChildren(new Option(T("Усі види"), ""), ...options);
  $("journal-kind").value = options.some(o => o.value === keep) ? keep : "";
  // організації: порожній список, якщо вона одна, щоб не захаращувати відбір
  const orgs = await load("journal_groups", { from: asked.from, to: asked.to, filter: { ...asked.filter, org: "" }, by: "org" });
  if (!orgs || asked !== view.journal) return;
  const choices = orgs.map(o => new Option(`${o.key === "none" ? T("Без організації") : o.title} (${o.count})`, o.key));
  $("journal-org").replaceChildren(new Option(T("Усі організації"), ""), ...choices);
  $("journal-org").value = choices.some(o => o.value === asked.filter.org) ? asked.filter.org : "";
  $("journal-org").closest("label").hidden = orgs.length < 2;
}

// скільки підозрілих проводок у періоді; натискання відбирає їх
async function showProblems(asked) {
  const found = await load("journal_problems", { from: asked.from, to: asked.to });
  if (!found || asked !== view.journal) return;
  const names = { zero: "Нульові суми", same: "Дт = Кт", nodoc: "Без документа", storno: "Сторно (від'ємні суми)" };
  const buttons = found.filter(([, count]) => count).map(([key, count]) => {
    const b = el("button", `${T(names[key])}: ${count.toLocaleString(lang)}`);
    b.type = "button";
    b.onclick = () => { $("journal-problem").value = key; $("journal-more").open = true; formJournal(); };
    return b;
  });
  $("journal-problems").replaceChildren(...(buttons.length ? [T("Підозрілі проводки:"), " ", ...buttons] : []));
}

async function showJournal(page) {
  const asked = view.journal;
  $("journal-table").replaceChildren();
  $("journal-pager").replaceChildren();
  $("journal-sum").textContent = "";
  const mode = $("journal-view").value;
  if (mode !== "list") return showJournalGroups(asked, mode);
  const found = await load("journal", { ...asked, page });
  if (!found || asked !== view.journal) return;
  view.journalPage = page;
  pager("journal-pager", page, found.total, showJournal);
  $("journal-sum").textContent = T("Разом за відбором: {}", found.sum || "0,00");
  const shown = entryTable(found.rows, true);
  const { sort, desc } = asked.filter;
  [...shown.tHead.rows[0].cells].forEach((th, i) => {
    const key = JOURNAL_SORTS[i];
    if (!key) return;
    th.classList.add("link");
    th.title = T("Сортувати");
    if (key === (sort || "period")) { th.classList.add("sorted"); th.textContent += desc ? " ▼" : " ▲"; }
    th.onclick = () => {
      const same = key === (sort || "period");
      asked.filter.sort = key;
      asked.filter.desc = same ? !desc : false;
      showJournal(0);
    };
  });
  $("journal-table").replaceChildren(shown);
  $("journal-table").scrollTop = 0;
}

// зведення за відбором: натискання рядка звужує відбір і повертає список проводок
async function showJournalGroups(asked, by) {
  const groups = await load("journal_groups", { from: asked.from, to: asked.to, filter: asked.filter, by });
  if (!groups || asked !== view.journal) return;
  $("journal-sum").textContent = T("Груп: {}", groups.length.toLocaleString(lang));
  const narrow = (set) => { set(); $("journal-view").value = "list"; formJournal(); };
  const rows = groups.map(g => ({
    cells: [g.key === "none" ? T("Без документа") : g.title || g.key || "—", g.count.toLocaleString(lang), g.sum],
    onclick: by === "document" && g.key !== "none" ? () => openDocument(g.key)
      : by === "debit" ? () => narrow(() => { $("journal-debit").value = g.key; })
      : by === "credit" ? () => narrow(() => { $("journal-credit").value = g.key; })
      : by === "month" ? () => narrow(() => {
          $("journal-from").value = `${g.key}-01`;
          $("journal-to").value = `${g.key}-${String(new Date(+g.key.slice(0, 4), +g.key.slice(5), 0).getDate()).padStart(2, "0")}`;
        })
      : by === "org" ? () => narrow(() => { $("journal-more").open = true; $("journal-org").value = g.key; })
      : by === "kind" ? () => narrow(() => { $("journal-more").open = true; $("journal-kind").value = g.key; })
      : undefined,
  }));
  const heads = { org: "Організація", document: "Документ", debit: "Рахунок Дт", credit: "Рахунок Кт", month: "Місяць", kind: "Вид документа" };
  $("journal-table").replaceChildren(table([T(heads[by]), T("Проводок"), T("Сума")], rows, i => i > 0));
}

$("journal-view").onchange = () => { if (view.journal) showJournal(0); };

$("journal-reset").onclick = () => {
  for (const id of Object.values(JOURNAL_FIELDS)) $(id).value = "";
  $("journal-view").value = "list";
  if (view.journal) { view.journal.filter.sort = ""; view.journal.filter.desc = false; }
  if ($("journal-from").value && $("journal-to").value) formJournal();
};

// пари Дт/Кт відбору замість списку проводок; «Сформувати» повертає список
$("journal-pairs").onclick = async () => {
  const asked = view.journal;
  if (!asked) return;
  const pairs = await load("journal_correspondence", asked);
  if (!pairs || asked !== view.journal) return;
  $("journal-pager").replaceChildren();
  const rows = pairs.map(p => [p.debit || "—", p.credit || "—", String(p.count), p.sum]);
  $("journal-table").replaceChildren(grid([T("Дт"), T("Кт"), T("Проводок"), T("Сума")], rows));
};

$("journal-export").onclick = async () => {
  const asked = view.journal;
  if (!asked) return;
  const done = await load("journal_export", { ...asked, title: T("Куди зберегти проводки"), file: T("Проводки {} — {}", asked.from, asked.to) });
  if (done) $("journal-sum").textContent += ` ${T("Збережено в таблицю.")}`;
};

function pager(id, page, total, go) {
  const back = el("button", "‹"), next = el("button", "›");
  back.type = next.type = "button";
  back.disabled = page === 0;
  next.disabled = (page + 1) * PAGE >= total;
  back.onclick = () => go(page - 1);
  next.onclick = () => go(page + 1);
  const shown = total ? T("{}–{} з {}", page * PAGE + 1, Math.min((page + 1) * PAGE, total), total.toLocaleString(lang)) : T("немає рядків");
  $(id).replaceChildren(back, el("span", shown), next);
}

const accountTitle = () =>
  T("Рахунок {} «{}», {} — {}", view.account.code, view.account.title, dateUa(view.period.from), dateUa(view.period.to)) + (view.companyLabel ? " · " + view.companyLabel : "");

async function openCard(account, period = null, label = "") {
  view.account = account;
  view.period = period || { from: $("from").value, to: $("to").value, company: "" };
  view.companyLabel = label;
  view.only = null;
  $("kinds-label").hidden = true;
  enter("card");
  await showCard(0);
  const kinds = await load("analytics_kinds", { account: account.id, company: view.period.company });
  if (!kinds || account !== view.account) return;
  view.kinds = kinds;
  $("kinds").replaceChildren(new Option(T("— усі проводки —"), ""), ...kinds.map(k => new Option(k.title, k.id)));
  $("kinds-label").hidden = !kinds.length;
}

function entryTable(entries, withDocument) {
  const headers = [T("Дата"), T("Документ"), T("Дт"), T("Аналітика Дт"), T("К-сть Дт"), T("Кт"), T("Аналітика Кт"), T("К-сть Кт"), T("Сума"), T("Зміст")];
  const rows = entries.map(r => ({
    cells: [r.period, r.document, r.debit_account, r.debit_analytics, r.debit_quantity,
      r.credit_account, r.credit_analytics, r.credit_quantity, r.amount, r.note],
    links: [null, r.id, r.debit_account_link, r.debit_links, null,
      r.credit_account_link, r.credit_links, null, null, null],
    onclick: withDocument && r.id ? () => openDocument(r.id) : undefined,
  }));
  return table(headers, rows, i => i === 4 || i === 7 || i === 8, i => i === 0 || i === 2 || i === 5);
}

async function showCard(page) {
  const { account, only } = view;
  $("card-title").textContent = accountTitle() + (only ? `, ${only.title}` : "");
  $("card-table").replaceChildren();
  const card = await load("card", { account: account.id, ...view.period, only: only && { kind: only.kind, value: only.value }, page });
  if (!card || account !== view.account || only !== view.only) return;
  pager("card-pager", page, card.total, showCard);
  $("card-table").replaceChildren(entryTable(card.rows, true));
  $("card-table").scrollTop = 0;
}

async function showAnalytics(kind) {
  const title = view.kinds.find(k => k.id === kind).title;
  $("analytics-title").textContent = `${accountTitle()}: ${title}`;
  $("analytics-table").replaceChildren();
  const data = await load("analytics", { account: view.account.id, kind, ...view.period });
  if (!data) return;
  const rows = data.rows.map(r => ({
    cells: [r.title === "(не заповнено)" ? T("(не заповнено)") : r.title, ...r.cells, r.quantity],
    links: [r.link],
    onclick: () => {
      view.only = { kind, value: r.key, title: `${title}: ${r.title}` };
      enter("card");
      showCard(0);
    },
  }));
  rows.push({ cells: [T("Разом"), ...data.total, ""], className: "total" });
  $("analytics-table").replaceChildren(localTools(table(
    [title, T("Сальдо поч. Дт"), T("Сальдо поч. Кт"), T("Оборот Дт"), T("Оборот Кт"), T("Сальдо кін. Дт"), T("Сальдо кін. Кт"), T("Кількість кін.")],
    rows, i => i > 0)));
}

// Картка будь-якого об'єкта: довідника, документа, рахунку.
async function openDocument(id, back = false) {
  const doc = await load("document", { id });
  if (!doc) return;
  if (!back && !(view.current === "document" && view.doc.id === id)) view.history.push(here());
  view.doc = { id, form: doc.form };
  $("doc-prints").replaceChildren(...doc.prints.map(f => {
    const b = el("button", `${T("Друк")}: ${TR(f.title)}`);
    b.type = "button";
    b.onclick = () => openPrint(id, f.id);
    return b;
  }));
  // нарахування зарплати не копіюється: його заповнюють з даних
  $("doc-copy").hidden = !doc.form || doc.form === "НачислениеЗарплаты" || doc.form.startsWith("ВедомостьНаВыплату");
  $("doc-edit").hidden = $("doc-delete").hidden = !doc.own;
  $("document-title").textContent = doc.kind === "Документ" ? doc.title
    : doc.account ? `${TR("Рахунок")} ${doc.title}`
    : `${TR(doc.kind)} «${doc.table}»: ${doc.title}`;
  const fields = el("table", undefined, "fields");
  for (const { name, value, link } of doc.fields) {
    const tr = fields.insertRow();
    const td = el("td");
    td.append(linked(value, link));
    tr.append(el("th", TR(name)), td);
  }
  const body = [el("h2", T("Реквізити")), fields];
  if (doc.account) {
    const open = el("button", T("Картка рахунку"));
    open.type = "button";
    open.onclick = () => accountCard(id, doc.title);
    body.push(open);
  }
  if (doc.rates_date) body.push(appliedBlock(doc.rates_date));
  const section = s => body.push(el("h2", TR(s.title)),
    table(s.columns.map(TR), s.rows.map((cells, i) => ({ cells, links: s.links[i] })), () => false));
  doc.parts.forEach(section);
  if (doc.kind === "Документ") {
    body.push(el("h2", T("Проводки")), doc.entries.length ? entryTable(doc.entries, false) : el("p", T("Документ не робить проводок."), "hint"));
  }
  if (doc.movements.length) body.push(el("h2", T("Рухи регістрів"), "group"));
  doc.movements.forEach(section);
  const usage = el("div", undefined, "usages");
  usage.append(el("h2", T("Де використано")), el("p", T("Пошук…"), "hint"));
  body.push(usage);
  $("document-body").replaceChildren(...body);
  show("document");
  $("document-body").scrollTop = 0;
  showUsages(id, usage);
}

// бланк лягає поверх вікна; друкується лише він
const sheet = { id: null, form: null, before: null, edited: false, changed: false };

function printState() {
  const editing = sheet.before !== null;
  const archived = sheet.locked && sheet.edited && !sheet.preview;
  $("print-locked").hidden = !sheet.locked;
  $("print-run").disabled = archived;
  $("print-edit").hidden = editing || sheet.preview || sheet.locked;
  $("print-compare").hidden = editing || sheet.current == null;
  $("print-compare").textContent = sheet.preview ? T("Показати мої правки") : T("Показати поточні дані");
  $("print-current").hidden = !sheet.preview;
  $("print-save").hidden = $("print-cancel").hidden = !editing;
  $("print-reset").hidden = sheet.locked || editing || sheet.preview || !sheet.edited;
  $("print-reset").textContent = T("Повернути з даних");
  delete $("print-reset").dataset.sure;
  $("print-edited").hidden = sheet.preview || !sheet.edited;
  $("print-changed").hidden = sheet.preview || !sheet.changed;
  $("paper").contentEditable = editing;
}

async function openPrint(id, form) {
  const printed = await load("print_form", { id, form });
  if (!printed) return;
  Object.assign(sheet, { id, form, before: null, edited: printed.edited, changed: printed.changed });
  const preview = printed.locked && printed.current != null;
  Object.assign(sheet, { current: printed.current, manual: printed.html, preview, locked: printed.locked });
  $("paper").innerHTML = preview ? printed.current : printed.html;
  $("print-own").hidden = !printed.own;
  $("print-error").textContent = "";
  printState();
  $("print").hidden = false;
  document.body.classList.add("printing");
}

async function printCommand(command, extra) {
  $("print-error").textContent = "";
  try {
    await invoke(command, { name: view.base, id: sheet.id, form: sheet.form, ...extra });
    return true;
  } catch (e) {
    $("print-error").textContent = TR(String(e));
    return false;
  }
}

// false — зберегти не вдалось, правки лишаються на екрані
async function saveSheet() {
  if (sheet.before === null) return true;
  const html = $("paper").innerHTML;
  if (html !== sheet.before) {
    if (!await printCommand("print_save", { html })) return false;
    sheet.edited = true;
    sheet.changed = false;
    sheet.current = null;
    sheet.manual = html;
  }
  sheet.before = null;
  printState();
  return true;
}

// вихід під час редагування зберігає правки: набране не губиться
async function closePrint() {
  if (!await saveSheet()) return;
  $("print").hidden = true;
  Object.assign(sheet, { current: null, manual: null, preview: false });
  $("paper").replaceChildren();
  document.body.classList.remove("printing");
}
// Обидві версії отримані за один запит. Перегляд нічого не записує в базу.
$("print-compare").onclick = () => {
  if (sheet.before !== null || sheet.current == null) return;
  sheet.preview = !sheet.preview;
  $("paper").innerHTML = sheet.preview ? sheet.current : sheet.manual;
  printState();
};
$("print-close").onclick = closePrint;
$("print-run").onclick = () => load("print_window");
$("print-edit").onclick = () => {
  if (sheet.locked || sheet.preview) return;
  sheet.before = $("paper").innerHTML;
  printState();
  $("paper").focus();
};
$("print-save").onclick = saveSheet;
$("print-cancel").onclick = () => {
  $("paper").innerHTML = sheet.before;
  sheet.before = null;
  printState();
};
// ручна робота зникає лише після повторного натискання
$("print-reset").onclick = async () => {
  if (sheet.locked || sheet.preview) return;
  const button = $("print-reset");
  if (!button.dataset.sure) {
    button.dataset.sure = "1";
    button.textContent = T("Натисніть ще раз: правки буде вилучено");
  } else if (await printCommand("print_reset")) {
    openPrint(sheet.id, sheet.form);
  }
};
// вставляється лише текст: чуже оформлення й розмітка у форму не потрапляють
$("paper").addEventListener("paste", e => {
  e.preventDefault();
  document.execCommand("insertText", false, e.clipboardData.getData("text/plain"));
});
$("paper").addEventListener("drop", e => e.preventDefault());
document.addEventListener("keydown", e => {
  if (e.key === "Escape" && !$("print").hidden && sheet.before === null) closePrint();
});

async function accountCard(id, title) {
  const code = title.split(" ")[0];
  if (!$("from").value) return;
  await openCard({ id, code, title: title.slice(code.length + 1) });
}

// усі місця, де згадано об'єкт; кожне розгортається тут же, а з нього — далі
async function showUsages(id, box) {
  const found = await load("usages", { id });
  if (!found || view.doc?.id !== id || !box.isConnected) return;
  const title = el("h2", T("Де використано"));
  const places = found.places.map(p => place(
    `${TR(p.kind)} «${p.title}» — ${TR(p.column)}`, p.count,
    async page => {
      const data = await load("usage_rows", { id, table: p.table, pos: p.pos, page });
      if (!data) return null;
      const rows = data.rows.map((cells, i) => ({
        cells,
        links: data.links[i],
        onclick: data.documents[i] ? () => openDocument(data.documents[i]) : undefined,
      }));
      return localTools(table(data.columns.map(TR), rows, () => false));
    }));
  if (found.entries) {
    places.push(place(T("Проводки з цим об'єктом"), found.entries, async page => {
      const card = await load("usage_entries", { id, page });
      return card && entryTable(card.rows, true);
    }));
  }
  box.replaceChildren(title, ...(places.length ? places : [el("p", T("Ніде не використано."), "hint")]));
}

function place(label, count, rows) {
  const details = el("details");
  details.append(el("summary", `${label}: ${count.toLocaleString(lang)}`));
  const content = el("div");
  details.append(content);
  const show = async page => {
    const shown = await rows(page);
    if (!shown) return;
    const pages = el("span", undefined, "pager");
    content.replaceChildren(shown);
    if (count > PAGE) {
      const back = el("button", "‹"), next = el("button", "›");
      back.type = next.type = "button";
      back.disabled = page === 0;
      next.disabled = (page + 1) * PAGE >= count;
      back.onclick = () => show(page - 1);
      next.onclick = () => show(page + 1);
      pages.append(back, el("span", T("{}–{} з {}", page * PAGE + 1, Math.min((page + 1) * PAGE, count), count.toLocaleString(lang))), next);
      content.prepend(pages);
    }
  };
  details.ontoggle = () => { if (details.open && !content.firstChild) show(0); };
  return details;
}

// лічильники документів — за робочий період, а не за всі роки
async function loadCounts() {
  const from = periodStart();
  const found = from ? await load("document_counts", { from }) : null;
  view.counts = new Map(found ?? []);
  renderTables();
}

function renderTables() {
  const needle = $("table-filter").value.toLocaleLowerCase("uk");
  const items = [];
  for (const group of view.menu) {
    const found = group.tables.filter(t => `${TR(group.title)} ${t.title}`.toLocaleLowerCase("uk").includes(needle));
    if (!found.length) continue;
    items.push(el("li", TR(group.title), "group"));
    for (const t of found) {
      const li = el("li", `${t.title} (${(view.counts?.get(t.id) ?? t.rows).toLocaleString(lang)})`);
      li.setAttribute("aria-selected", t.id === view.table);
      li.onclick = () => selectTable(t);
      items.push(li);
    }
  }
  $("tables").replaceChildren(...items);
}

// Робочий період: у документи й проводки глибше без потреби не заглядаємо.
// Відлік — від останньої дати в базі; верхньої межі немає, щоб не сховати нове.
function periodStart() {
  const kind = $("work-period").value, last = view.anchor;
  if (kind === "all" || !last) return "";
  const year = Number(last.slice(0, 4)), month = Number(last.slice(5, 7));
  const first = (y, m) => `${y}-${String(m).padStart(2, "0")}-01`;
  if (kind === "month") return first(year, month);
  if (kind === "quarter") return first(year, month - (month - 1) % 3);
  return first(kind === "two" ? year - 1 : year, 1);
}

try { $("work-period").value = localStorage.getItem("period") || "year"; } catch { /* лишається рік */ }
$("work-period").value ||= "year";
$("work-period").onchange = async () => {
  try { localStorage.setItem("period", $("work-period").value); } catch { /* вибір діє до закриття */ }
  view.journal = null;
  await loadCounts();
  if (view.current === "journal") await openJournal();
  const t = view.menu.flatMap(g => g.tables).find(t => t.id === view.table);
  if (view.current === "data" && t) selectTable(t);
};

function selectTable(t, defer = false) {
  view.source = t;
  view.schema = null;
  view.table = t.id;
  view.tableName = t.name;
  $("new-doc").hidden = t.kind !== "Документ" || !view.forms.some(f => f.name === t.name);
  view.filter = { search: "", from: "", to: "", group: null, journal: false, columns: [], sort: null };
  view.filter.journal = t.kind === "Документ" && !$("all-fields").checked;
  view.by = "";
  view.document = t.kind === "Документ";
  $("search").value = $("data-from").value = $("data-to").value = "";
  if (view.document) view.filter.from = $("data-from").value = periodStart();
  $("group").replaceChildren();
  $("dates").hidden = $("group-off").hidden = true;
  $("all-fields-label").hidden = !view.document;
  $("table-title").textContent = `${TR(t.kind)}: ${t.title}`;
  $("rows-table").replaceChildren();
  $("rows-pager").replaceChildren();
  renderTables();
  if (!defer) return showRows(0);
}

async function showRows(page) {
  $("register-save").hidden = true;
  $("register-export").hidden = true;
  $("register-slice").hidden = true;
  $("slice-archive").hidden = true;
  $("register-archive").hidden = true;
  $("register-saved").textContent = "";
  const { table: id, filter } = view;
  const data = await load("rows", { table: id, filter, page });
  if (!data || id !== view.table || filter !== view.filter) return;
  if (view.by !== "") return;
  view.schema = JSON.stringify([data.positions, data.columns]);
  $("register-save").hidden = view.menuKey !== "registers";
  $("register-export").hidden = view.menuKey !== "registers" || !data.total;
  $("register-slice").hidden = view.menuKey !== "registers" || !data.total;
  $("slice-archive").hidden = true;
  $("register-archive").hidden = view.menuKey !== "registers" || !data.total;
  $("dates").hidden = !data.dated;
  if (!$("group").options.length) {
    $("group").replaceChildren(new Option(T("— без групування —"), ""), ...data.groupable.map(g => new Option(TR(g.title), g.pos)));
  }
  pager("rows-pager", page, data.total, showRows);
  const rows = data.rows.map((cells, i) => ({
    cells,
    links: data.links[i],
    onclick: data.documents[i] ? () => openDocument(data.documents[i]) : undefined,
  }));
  const shown = table(data.columns.map(TR), rows, () => false);
  columnTools(shown, data.positions);
  const { scrollLeft } = $("rows-table");
  // таблиця перемальовується, а користувач уже міг перейти в інше поле відбору
  const active = $("rows-table").contains(document.activeElement) ? document.activeElement : null;
  const typed = active?.dataset.pos !== undefined ? { pos: active.dataset.pos, value: active.value } : null;
  $("rows-table").replaceChildren(shown);
  $("rows-table").scrollTop = 0;
  $("rows-table").scrollLeft = scrollLeft;
  const field = typed && shown.querySelector(`input[data-pos="${typed.pos}"]`);
  if (field) {
    field.value = typed.value;
    field.focus();
  }
}

// заголовок сортує (за зростанням, за спаданням, як було); під ним — відбір по колонці
function columnTools(shown, positions) {
  const [head] = shown.tHead.rows;
  const inputs = shown.tHead.insertRow();
  const apply = changes => {
    view.filter = { ...view.filter, ...changes };
    showRows(0);
  };
  positions.forEach((pos, i) => {
    const th = head.cells[i];
    const [sorted, down] = view.filter.sort ?? [];
    th.classList.add("link");
    if (sorted === pos) th.textContent += down ? " ▼" : " ▲";
    th.onclick = () => apply({ sort: sorted !== pos ? [pos, false] : down ? null : [pos, true] });
    const field = el("input");
    field.dataset.pos = pos;
    field.value = view.filter.columns?.find(([p]) => p === pos)?.[1] ?? "";
    field.placeholder = T("відбір");
    field.title = T("Числа: 100, >100, <=200, 100..200");
    field.setAttribute("aria-label", `${T("відбір")}: ${th.textContent}`);
    field.onchange = () => {
      const others = (view.filter.columns ?? []).filter(([p]) => p !== pos);
      apply({ columns: field.value.trim() ? [...others, [pos, field.value]] : others });
    };
    field.onkeydown = e => {
      if (e.key !== "Enter") return;
      e.preventDefault();
      field.onchange();
    };
    const cell = el("th");
    cell.append(field);
    inputs.append(cell);
  });
}

// готовий (повністю завантажений) список сортується й відбирається на місці
function localTools(shown) {
  const [head] = shown.tHead.rows;
  const body = shown.tBodies[0];
  const all = [...body.rows];
  const total = all.filter(r => r.classList.contains("total"));
  const rows = all.filter(r => !r.classList.contains("total"));
  const inputs = shown.tHead.insertRow();
  const wanted = [];
  let sort = null;
  const value = (row, i) => row.cells[i].textContent;
  const asNumber = text => Number(text.replace(/\s/g, "").replace(",", "."));
  const compare = new Intl.Collator("uk", { numeric: true }).compare;
  const apply = () => {
    const found = rows.filter(r => wanted.every((w, i) => !w || value(r, i).toLocaleLowerCase("uk").includes(w)));
    if (sort) {
      const [i, direction] = sort;
      found.sort((a, b) => {
        const [x, y] = [asNumber(value(a, i)), asNumber(value(b, i))];
        const order = Number.isNaN(x) || Number.isNaN(y) ? compare(value(a, i), value(b, i)) : x - y;
        return order * direction;
      });
    } else {
      found.sort((a, b) => rows.indexOf(a) - rows.indexOf(b));
    }
    body.replaceChildren(...found, ...total);
  };
  [...head.cells].forEach((th, i) => {
    const title = th.textContent;
    th.classList.add("link");
    th.onclick = () => {
      sort = sort?.[0] !== i ? [i, 1] : sort[1] === 1 ? [i, -1] : null;
      [...head.cells].forEach(c => c.textContent = c.textContent.replace(/ [▲▼]$/, ""));
      if (sort) th.textContent = `${title} ${sort[1] === 1 ? "▲" : "▼"}`;
      apply();
    };
    const field = el("input");
    field.placeholder = T("відбір");
    field.setAttribute("aria-label", `${T("відбір")}: ${title}`);
    field.oninput = () => {
      wanted[i] = field.value.trim().toLocaleLowerCase("uk");
      apply();
    };
    const cell = el("th");
    cell.append(field);
    inputs.append(cell);
  });
  return shown;
}

async function showGroups() {
  $("register-save").hidden = true;
  $("register-export").hidden = true;
  $("register-slice").hidden = true;
  $("slice-archive").hidden = true;
  $("register-archive").hidden = true;
  $("register-saved").textContent = "";
  const { table: id, filter, by } = view;
  const data = await load("groups", { table: id, by: Number(by), filter });
  if (!data || id !== view.table || filter !== view.filter || by !== view.by) return;
  const rows = data.rows.map((cells, i) => ({
    cells,
    links: [data.links[i]],
    onclick: () => {
      view.filter = { ...filter, group: [Number(by), data.keys[i]] };
      view.by = $("group").value = "";
      $("group-off").textContent = `✕ ${TR(data.columns[0])}: ${cells[0] || T("(порожньо)")}`;
      $("group-off").hidden = false;
      showRows(0);
    },
  }));
  $("register-save").hidden = view.menuKey !== "registers" || !view.schema;
  const more = data.total > data.rows.length ? T(" (перші {})", data.rows.length) : "";
  $("rows-pager").replaceChildren(el("span", T("груп: {}{}", data.total.toLocaleString(lang), more)));
  $("rows-table").replaceChildren(localTools(table(data.columns.map(TR), rows, i => i >= data.text_columns)));
  $("rows-table").scrollTop = 0;
}

$("period").oninput = () => {
  view.balanceRequest = null;
  $("balance-table").replaceChildren();
};
$("ledger-company").onchange = () => $("period").requestSubmit();
$("period").onsubmit = e => { e.preventDefault(); tab("balance"); showBalance(); };
$("journal-form").onsubmit = e => {
  // кнопки гортання теж лежать у формі
  e.preventDefault();
  formJournal();
};
for (const button of document.querySelectorAll(".back")) button.onclick = () => goBack("balance");
$("kinds").onchange = () => {
  const kind = $("kinds").value;
  $("kinds").value = "";
  if (!kind) return;
  enter("analytics");
  showAnalytics(kind);
};
$("table-filter").oninput = renderTables;
$("search-form").onsubmit = e => {
  e.preventDefault();
  if (view.table === null) return;
  view.filter = { search: $("search").value, from: $("data-from").value, to: $("data-to").value, group: view.filter.group, journal: view.document && !$("all-fields").checked, columns: view.filter.columns ?? [], sort: view.filter.sort ?? null };
  view.by = $("group").value;
  if (view.by === "") showRows(0); else showGroups();
};
$("group").onchange = () => $("search-form").requestSubmit();
$("all-fields").onchange = () => {
  $("group").replaceChildren();
  $("search-form").requestSubmit();
};
$("group-off").onclick = () => {
  view.filter = { ...view.filter, group: null };
  $("group-off").hidden = true;
  $("search-form").requestSubmit();
};
async function showLock() {
  const date = await load("lock", {});
  if (date === null || date === undefined) return;
  $("lock").dataset.date = date;
  $("lock").textContent = date ? T("Закрито по {}", date.split("-").reverse().join(".")) : T("Період відкритий");
}

$("lock").onclick = async () => {
  const now = $("lock").dataset.date?.split("-").reverse().join(".") ?? "";
  const answer = await ask(T("Заборонити зміни документів по дату (дд.мм.рррр); порожньо — зняти заборону"), now);
  if (answer === null) return;
  let date = "";
  if (typeof answer === "string" && answer.trim()) {
    const parts = answer.trim().match(/^(\d{2})\.(\d{2})\.(\d{4})$/);
    if (!parts) { $("error").textContent = T("Дата має вигляд дд.мм.рррр."); return; }
    date = `${parts[3]}-${parts[2]}-${parts[1]}`;
  }
  await load("set_lock", { date });
  const failed = $("error").textContent;
  await showLock();
  if (failed) $("error").textContent = failed;
};

$("close").onclick = () => {
  clearTurnovers();
  view.session++;
  $("work").hidden = true;
  $("launcher").hidden = false;
};

// Звіт прив'язаний до поточного сеансу. Зміна бази скидає і дані, і запити.
let reportState;
function clearTurnovers(keepMenu = false) {
  reportState = null;
  if (!keepMenu) $("report-groups").replaceChildren();
  for (const id of ["br-extra", "br-account", "br-kind", "br-grid", "br-pages", "br-total", "br-balance", "br-status"]) $(id).replaceChildren();
  $("br-export").disabled = true;
  $("br-export").onclick = null;
  $("br-archive").disabled = true;
  $("br-archive").onclick = null;
  $("br-summary").hidden = true;
  $("br-summary").onclick = null;
}

function reportAmount(value) {
  const n = value < 0n ? -value : value;
  return (value < 0n ? "-" : "") + (n / 100n) + "," + String(n % 100n).padStart(2, "0");
}

async function openBuilder(preset = null, pairs = false) {
  clearTurnovers(true);
  enter("builder");
  const columns = [
    ["period", T("Дата")], ["document", T("Документ")], ["debit_account", T("Дт")],
    ["debit_analytics", T("Аналітика Дт")], ["credit_account", T("Кт")],
    ["credit_analytics", T("Аналітика Кт")], ["note", T("Зміст")]
  ];
  reportState = { columns, serial: 0, direction: 1, collapsed: new Set(), extra: new Map() };
  $("br-from").value = $("from").value;
  $("br-to").value = $("to").value;
  $("br-find").value = "";
  $("br-month").checked = false;
  $("br-pairs").checked = preset ? !!preset.pairs : pairs;
  $("br-title").textContent = $("br-pairs").checked ? T("Аналіз рахунку") : T("Звіт за рахунком");
  $("br-direction").textContent = "↑";
  $("br-sort").replaceChildren(...columns.map(([k, t]) => new Option(t, k)), new Option(T("Сума"), "amount"));
  $("br-cols").replaceChildren(...columns.map(([key, title]) => {
    const label = el("label");
    const check = el("input");
    check.type = "checkbox";
    check.checked = !key.endsWith("_analytics");
    check.onchange = renderTurnovers;
    label.append(check, " " + title);
    return label;
  }));
  if (preset) {
    $("br-from").value = preset.from;
    $("br-to").value = preset.to;
  }
  const state = reportState;
  await reportAccounts();
  if (preset && reportState === state && view.current === "builder") await restoreAccount(preset, state);
}

function invalidateTurnovers() {
  const s = reportState;
  s.serial++;
  s.rows = null;
  s.collapsed.clear();
  $("br-export").disabled = true;
  $("br-export").onclick = null;
  $("br-archive").disabled = true;
  $("br-archive").onclick = null;
  $("br-summary").hidden = true;
  $("br-summary").onclick = null;
  for (const id of ["br-grid", "br-pages", "br-total", "br-balance", "br-status"]) $(id).replaceChildren();
}

async function reportAccounts() {
  const s = reportState;
  invalidateTurnovers();
  const seq = s.serial, picker = $("br-account"), selected = picker.value;
  const previousTitle = picker.selectedOptions[0]?.text;
  $("br-run").disabled = true;
  picker.replaceChildren();
  $("br-add").disabled = true;
  $("br-kind").replaceChildren();
  const from = $("br-from").value, to = $("br-to").value;
  $("br-to").min = from;
  if (!from || !to || from > to) return;
  const balance = await load("balance", { from, to, company: "" });
  if (!balance || reportState !== s || seq !== s.serial) return;
  picker.replaceChildren(...balance.rows.map(r => new Option(r.code + " " + r.title, r.id)));
  if (selected) {
    if (!balance.rows.some(r => r.id === selected)) picker.add(new Option(previousTitle, selected));
    picker.value = selected;
  }
  // Збережені додаткові рахунки залишаються у відборі і за відсутності
  // рухів у новому періоді. Зміна бази очищає весь відбір.
  if (picker.value) await reportKinds();
  else $("br-status").textContent = T("Немає проводок");
}

function reportSelection() {
  const picked = $("br-account").selectedOptions[0];
  const selection = new Map(reportState.extra);
  if (picked) selection.set(picked.value, picked.text);
  return selection;
}

// Плюс закріплює поточний рахунок. Після цього можна вибрати наступний.
$("br-add").onclick = () => {
  const picked = $("br-account").selectedOptions[0];
  if (!picked) return;
  reportState.extra.set(picked.value, picked.text);
  reportKinds();
};

async function reportKinds() {
  const s = reportState;
  invalidateTurnovers();
  const seq = s.serial;
  $("br-run").disabled = true;
  $("br-kind").replaceChildren(new Option("—", ""));
  $("br-extra").replaceChildren(...[...s.extra].map(([id, title]) => {
    const remove = el("button", title + " ×");
    remove.type = "button";
    remove.onclick = () => { s.extra.delete(id); reportKinds(); };
    return remove;
  }));
  $("br-add").disabled = s.extra.has($("br-account").value);
  const kinds = new Map();
  for (const account of reportSelection().keys()) {
    const found = await load("analytics_kinds", { account, company: "" });
    if (reportState !== s || seq !== s.serial) return;
    for (const k of found || []) kinds.set(k.id, k.title);
  }
  for (const [id, title] of kinds) $("br-kind").add(new Option(title, id));
  $("br-run").disabled = false;
}

$("br-form").onsubmit = async event => {
  event.preventDefault();
  const s = reportState;
  invalidateTurnovers();
  const seq = s.serial, selected = reportSelection(), kind = $("br-kind").value || null;
  const from = $("br-from").value, to = $("br-to").value;
  const rows = await load("account_turnovers", { accounts: [...selected.keys()], from, to, kind });
  if (!rows || reportState !== s || seq !== s.serial) return;
  s.title = [view.base, [...selected.values()].join(", "), from, to, kind && $("br-kind").selectedOptions[0].text].filter(Boolean).join(" · ");
  s.rows = rows;
  renderTurnovers();
  const balance = await load("account_balance", { accounts: [...selected.keys()], from, to });
  if (!balance || reportState !== s || seq !== s.serial) return;
  const side = (debit, credit) => credit ? T("Кт") + " " + credit : T("Дт") + " " + (debit || "0,00");
  $("br-balance").textContent = T("Сальдо на початок") + " " + side(balance.opening_debit, balance.opening_credit) +
    " · " + T("Сальдо на кінець") + " " + side(balance.closing_debit, balance.closing_credit);
};

function renderTurnovers(anchor) {
  const s = reportState;
  if (!s?.rows) return;
  const query = $("br-find").value.trim().toLowerCase();
  const sort = $("br-sort").value;
  const pairs = $("br-pairs").checked;
  const byMonth = $("br-month").checked, byKind = !!$("br-kind").value;
  const cols = s.columns.filter((_, i) => $("br-cols").children[i].firstChild.checked);
  const headers = [pairs ? T("Кореспонденція рахунків") : T("Група"), ...cols.map(c => c[1]), T("Оборот Дт"), T("Оборот Кт")];
  const groups = new Map();
  let dt = 0n, ct = 0n;
  for (const row of s.rows) {
    if (query && ![...s.columns.map(([k]) => row.entry[k]), row.group_title, row.entry.amount].join(" ").toLowerCase().includes(query)) continue;
    // У дебетовому обороті вибраного рахунку показуємо рахунок кредиту і навпаки.
    const side = row.debit ? "credit_account" : "debit_account";
    const opposite = row.entry[side] || row.entry[side + "_link"] || T("(порожньо)");
    const name = [byMonth && row.month, pairs && opposite, byKind && (row.group_title || T("Без аналітики"))].filter(Boolean).join(" · ");
    const key = JSON.stringify([byMonth && row.month, pairs && (row.entry[side + "_link"] || opposite), byKind && row.group_id]);
    if (!groups.has(key)) groups.set(key, { key, name, rows: [], d: 0n, c: 0n });
    const g = groups.get(key), amount = BigInt(row.kopecks);
    if (row.debit) { g.d += amount; dt += amount; } else { g.c += amount; ct += amount; }
    g.rows.push(row);
  }
  const subtotal = (name, d, c) => [name, ...cols.map(() => ""), reportAmount(d), reportAmount(c)];
  const display = [], details = [], summary = [];
  const collator = new Intl.Collator(lang, { numeric: true });
  const value = r => sort === "amount" ? BigInt(r.kopecks) : r.entry[sort];
  for (const g of [...groups.values()].sort((a,b) => collator.compare(a.name, b.name))) {
    // У режимі аналізу починаємо з підсумків. Зберігаємо лише відхилення
    // від початкового стану, щоб не розгортати всі групи після пошуку.
    const folded = g.name && (pairs !== s.collapsed.has(g.key));
    if (g.name) summary.push([g.name, reportAmount(g.d), reportAmount(g.c)]);
    if (g.name) {
      const heading = (folded ? "▸ " : "▾ ") + g.name;
      display.push({ cells: subtotal(heading, g.d, g.c), className: "br-group", key: g.key,
        onclick: () => {
          if (s.collapsed.has(g.key)) s.collapsed.delete(g.key);
          else s.collapsed.add(g.key);
          renderTurnovers(g.key);
        }
      });
    }
    // Ядро повертає записи за датою й часом, тому не сортуємо текст дд.мм.рррр.
    if (sort === "period") {
      if (s.direction < 0) g.rows.reverse();
    } else g.rows.sort((a,b) => {
      const x = value(a), y = value(b);
      return s.direction * (sort === "amount" ? Number(x - y) : collator.compare(x, y));
    });
    for (const r of g.rows) {
      const amount = reportAmount(BigInt(r.kopecks));
      const cells = [g.name, ...cols.map(([k]) => r.entry[k]), r.debit ? amount : "", r.debit ? "" : amount];
      details.push(cells);
      if (!folded) display.push({ cells, onclick: r.entry.id ? () => openDocument(r.entry.id) : undefined });
    }
  }
  const total = subtotal(T("Разом"), dt, ct);
  $("br-total").textContent = T("Оборот Дт") + " " + reportAmount(dt) + " · " + T("Оборот Кт") + " " + reportAmount(ct);
  $("br-status").textContent = details.length ? "" : T("немає рядків");
  function page(index) {
    pager("br-pages", index, display.length, page);
    $("br-grid").replaceChildren(table(headers, display.slice(index * PAGE, (index + 1) * PAGE), i => i >= headers.length - 2));
    $("br-grid").scrollTop = 0;
  }
  const position = typeof anchor === "string" ? display.findIndex(r => r.key === anchor) : 0;
  page(Math.floor(Math.max(position, 0) / PAGE));
  $("br-export").disabled = !details.length;
  $("br-summary").hidden = !summary.length;
  $("br-summary").onclick = async () => {
    const label = s.title + (query ? " · " + query : "");
    const report = [[label, "", ""], [headers[0], ...headers.slice(-2)], ...summary,
      [T("Разом"), reportAmount(dt), reportAmount(ct)]];
    const done = await load("export_workbook", { month: $("br-from").value + "_summary",
      esv: false, title: T("Зберегти книгу Excel"), report });
    if (done && s === reportState) $("br-status").textContent = T("Збережено в таблицю.");
  };
  // Усі відібрані рядки без повторного додавання проміжних сум.
  const sheet = () => {
    const title = headers.map(() => "");
    title[0] = s.title + (query ? " · " + query : "");
    return [title, headers, ...details, total];
  };
  $("br-export").onclick = async () => {
    const done = await load("export_workbook", { month: $("br-from").value, esv: false,
      title: T("Зберегти книгу Excel"), report: sheet() });
    if (done && s === reportState) $("br-status").textContent = T("Збережено в таблицю.");
  };
  // Архів зберігає саме ці рядки. Подальші зміни проводок їх не переписують.
  $("br-archive").disabled = !details.length;
  $("br-archive").onclick = async () => {
    const rows = sheet();
    const params = JSON.stringify({ source: "account", from: $("br-from").value, to: $("br-to").value,
      accounts: [...reportSelection().keys()], kind: $("br-kind").value, pairs, find: query, month: byMonth });
    const id = await load("archive_save", { title: rows[0][0], params, rows });
    if (id === null || s !== reportState) return;
    $("br-status").textContent = T("Збережено в архів.");
    const box = $("report-archive");
    if (box) await renderArchive(box);
  };
}

$("br-back").onclick = () => goBack("reports");
$("br-from").onchange = $("br-to").onchange = reportAccounts;
$("br-account").onchange = reportKinds;
$("br-kind").onchange = invalidateTurnovers;
$("br-find").oninput = renderTurnovers;
$("br-pairs").onchange = () => {
  $("br-title").textContent = $("br-pairs").checked ? T("Аналіз рахунку") : T("Звіт за рахунком");
  reportState.collapsed.clear();
  renderTurnovers();
};
$("br-month").onchange = $("br-sort").onchange = renderTurnovers;
$("br-direction").onclick = () => {
  reportState.direction *= -1;
  $("br-direction").textContent = reportState.direction > 0 ? "↑" : "↓";
  renderTurnovers();
};
