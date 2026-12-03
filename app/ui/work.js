// Вікно відкритої бази: відомість, картка рахунку, перегляд даних.
// Усі значення вставляються лише як текст: вони походять із завантаженого файлу.
const PAGE = 200;
const view = { base: null, session: 0, tables: [], table: null, search: "", rowsPage: 0, account: null, cardPage: 0 };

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
    if (session === view.session) $("error").textContent = String(e);
    return null;
  } finally {
    document.body.classList.remove("loading");
  }
}

function show(section) {
  for (const id of ["balance", "card", "data"]) $(id).hidden = id !== section;
  $("tab-balance").classList.toggle("active", section !== "data");
  $("tab-data").classList.toggle("active", section === "data");
}

async function openWork(name) {
  view.base = name;
  view.session++;
  view.table = null;
  view.tables = [];
  $("title").textContent = name;
  for (const id of ["balance-table", "card-table", "rows-table", "tables", "rows-pager"]) $(id).replaceChildren();
  $("table-title").textContent = "Виберіть таблицю зліва";
  $("search").value = $("table-filter").value = "";
  $("launcher").hidden = true;
  $("work").hidden = false;
  show("balance");
  const period = await load("data_period", {});
  if (!period) {
    $("balance-table").replaceChildren(el("p", "У базі немає проводок. Завантажте дані з 1С у списку баз.", "hint"));
    $("from").value = $("to").value = "";
    return;
  }
  // за замовчуванням — рік останньої проводки
  $("from").value = `${period[1].slice(0, 4)}-01-01`;
  $("to").value = period[1];
  await showBalance();
}

const dateUa = d => d.split("-").reverse().join(".");

function table(headers, rows, numeric, short = () => false) {
  const t = el("table");
  const head = t.createTHead().insertRow();
  headers.forEach(h => head.append(el("th", h)));
  const body = t.createTBody();
  for (const { cells, onclick, className } of rows) {
    const tr = body.insertRow();
    if (className) tr.className = className;
    if (onclick) { tr.onclick = onclick; tr.classList.add("link"); }
    cells.forEach((c, i) => tr.append(el("td", c, numeric(i) ? "num" : short(i) ? "short" : "")));
  }
  return t;
}

async function showBalance() {
  const balance = await load("balance", { from: $("from").value, to: $("to").value });
  if (!balance) return;
  const rows = balance.rows.map(r => ({
    cells: [r.code, r.title, ...r.cells],
    className: `level${Math.min(r.level, 3)}${r.off_balance ? " off" : ""}`,
    onclick: () => openCard(r),
  }));
  rows.push({ cells: ["", "Разом (без позабалансових)", ...balance.total], className: "total" });
  $("balance-table").replaceChildren(table(
    ["Рахунок", "Назва", "Сальдо поч. Дт", "Сальдо поч. Кт", "Оборот Дт", "Оборот Кт", "Сальдо кін. Дт", "Сальдо кін. Кт"],
    rows, i => i > 1, i => i === 0));
}

function pager(id, page, total, go) {
  const back = el("button", "‹"), next = el("button", "›");
  back.type = next.type = "button";
  back.disabled = page === 0;
  next.disabled = (page + 1) * PAGE >= total;
  back.onclick = () => go(page - 1);
  next.onclick = () => go(page + 1);
  const shown = total ? `${page * PAGE + 1}–${Math.min((page + 1) * PAGE, total)} з ${total.toLocaleString("uk")}` : "немає рядків";
  $(id).replaceChildren(back, el("span", shown), next);
}

async function openCard(account) {
  view.account = account;
  view.period = { from: $("from").value, to: $("to").value };
  $("card-title").textContent = `Рахунок ${account.code} «${account.title}», ${dateUa(view.period.from)} — ${dateUa(view.period.to)}`;
  $("card-table").replaceChildren();
  $("card-pager").replaceChildren();
  show("card");
  await showCard(0);
}

async function showCard(page) {
  const card = await load("card", { account: view.account.id, ...view.period, page });
  if (!card) return;
  pager("card-pager", page, card.total, showCard);
  $("card-table").replaceChildren(table(
    ["Дата", "Документ", "Дт", "Аналітика Дт", "К-сть Дт", "Кт", "Аналітика Кт", "К-сть Кт", "Сума", "Зміст"],
    card.rows.map(r => ({ cells: [r.period, r.document, r.debit_account, r.debit_analytics, r.debit_quantity,
      r.credit_account, r.credit_analytics, r.credit_quantity, r.amount, r.note] })),
    i => i === 4 || i === 7 || i === 8, i => i === 0 || i === 2 || i === 5));
  $("card-table").scrollTop = 0;
}

function renderTables() {
  const needle = $("table-filter").value.toLocaleLowerCase("uk");
  const items = [];
  let kind = null;
  for (const t of view.tables) {
    if (!`${t.kind} ${t.title}`.toLocaleLowerCase("uk").includes(needle)) continue;
    if (t.kind !== kind) { kind = t.kind; items.push(el("li", kind, "group")); }
    const li = el("li", `${t.title} (${t.rows.toLocaleString("uk")})`);
    li.setAttribute("aria-selected", t.id === view.table);
    li.onclick = () => {
      view.table = t.id;
      view.search = $("search").value = "";
      $("table-title").textContent = `${t.kind}: ${t.title}`;
      $("rows-table").replaceChildren();
      renderTables();
      showRows(0);
    };
    items.push(li);
  }
  $("tables").replaceChildren(...items);
}

async function showRows(page) {
  const table_ = view.table;
  const data = await load("rows", { table: table_, search: view.search, page });
  if (!data || table_ !== view.table) return;
  pager("rows-pager", page, data.total, showRows);
  $("rows-table").replaceChildren(table(data.columns, data.rows.map(cells => ({ cells })), () => false));
  $("rows-table").scrollTop = 0;
}

$("period").onsubmit = e => { e.preventDefault(); show("balance"); showBalance(); };
$("back").onclick = () => show("balance");
$("tab-balance").onclick = () => show("balance");
$("tab-data").onclick = async () => {
  show("data");
  if (!view.tables.length) {
    view.tables = await load("tables", {}) ?? [];
    renderTables();
  }
};
$("table-filter").oninput = renderTables;
$("search-form").onsubmit = e => {
  e.preventDefault();
  if (view.table === null) return;
  view.search = $("search").value;
  showRows(0);
};
$("close").onclick = () => {
  view.session++;
  $("work").hidden = true;
  $("launcher").hidden = false;
};
