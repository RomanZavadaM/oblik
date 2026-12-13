// Введення документа. Вікно лише збирає введене; перевіряє й проводить ядро.
const entering = { data: null, input: null };

function pickValue(label, kind, owner) {
  const dialog = $("pick"), search = $("pick-search"), list = $("pick-list");
  $("pick-label").textContent = label;
  search.value = "";
  list.replaceChildren();
  dialog.returnValue = "";
  return new Promise(done => {
    let chosen = null, request = 0;
    const find = async () => {
      const mine = ++request;
      const found = await load("values", { kind, search: search.value, owner });
      if (!found || mine !== request) return;
      list.replaceChildren(...found.map(v => {
        const li = el("li", v.title);
        li.onclick = () => { chosen = v; dialog.close(); };
        return li;
      }));
      if (!found.length) list.append(el("li", T("Нічого не знайдено"), "empty"));
    };
    search.oninput = find;
    search.onkeydown = e => { if (e.key === "Enter") e.preventDefault(); };
    dialog.addEventListener("close",
      () => done(chosen ?? (dialog.returnValue === "clear" ? { value: "", title: "" } : null)), { once: true });
    dialog.showModal();
    find();
  });
}

function field(label, control) {
  const l = el("label", label, "field");
  l.append(control);
  return l;
}

function input(value, set, type = "text") {
  const e = el("input");
  e.type = type;
  e.value = value;
  e.autocomplete = "off";
  e.oninput = () => set(e.value);
  return e;
}

function select(options, value, set) {
  const e = el("select");
  e.append(...options.map(([v, t]) => new Option(t, v)));
  e.value = value;
  e.onchange = () => set(e.value);
  return e;
}

// рахунок і поля його субконто
function sideFields(side, title, auto) {
  const box = el("div", undefined, "side");
  const accounts = entering.data.accounts;
  const chosen = select(
    [["", T("— рахунок —")], ...accounts.map(a => [a.id, `${a.code} ${a.title}`])],
    side.account,
    id => { side.account = id; side.dims = []; side.quantity = ""; renderForm(); });
  box.append(field(title, chosen));
  const account = accounts.find(a => a.id === side.account);
  if (!account) return box;
  for (const kind of account.dims) {
    let dim = side.dims.find(d => d.kind === kind.id);
    if (!dim) side.dims.push(dim = { kind: kind.id, value: "", title: "" });
    const b = el("button", dim.title || (auto && kind.auto ? T("визначиться саме") : "—"), "value");
    b.type = "button";
    b.onclick = async () => {
      // договори обмежуються вибраним контрагентом
      const owner = kind.catalog === "ДоговорыКонтрагентов"
        ? side.dims.find(d => account.dims.some(k => k.id === d.kind && k.catalog === "Контрагенты"))?.value ?? ""
        : "";
      const picked = await pickValue(kind.title, kind.id, owner);
      if (!picked) return;
      dim.value = picked.value;
      dim.title = picked.title;
      renderForm();
    };
    box.append(field(kind.title, b));
  }
  if (account.quantitative) box.append(field(T("Кількість"), input(side.quantity, v => side.quantity = v)));
  return box;
}

function headerChoices(head, data, doc) {
  for (const [key, choices, label] of [
    ["organization", data.organizations, T("Організація")],
    ["currency", data.currencies, T("Валюта документа")]
  ]) {
    if (!choices.length) continue;
    const options = [["", "—"], ...choices.map(o => [o.value, o.title])];
    head.append(field(label, select(options, doc[key], value => doc[key] = value)));
  }
}

function renderForm() {
  const { data, input: doc } = entering;
  if (doc.salary) return renderSalary();
  if (doc.sheet) return renderSheet();
  if (doc.payout) return renderPayout();
  if (doc.goods) return renderGoods();
  const money = data.form.money;
  const scroll = $("form-body").scrollTop;
  const head = el("div", undefined, "form-head");
  head.append(
    field(T("Дата"), input(doc.date, v => doc.date = v, "date")),
    field(T("Номер"), Object.assign(input(doc.number, v => doc.number = v), { placeholder: T("наступний") })));
  if (data.operations.length) {
    head.append(field(T("Вид операції"), select(
      [["", "—"], ...data.operations.map(o => [o.value, o.title])],
      doc.operation,
      operation => changeOperation(operation))));
  }
  headerChoices(head, data, doc);
  head.append(field(T("Коментар"), input(doc.comment, v => doc.comment = v)));
  const body = [head];

  const cash = money === "dt" ? "dt" : "ct", other = money === "dt" ? "ct" : "dt";
  if (money !== "no") {
    body.push(el("h2", money === "dt" ? T("Куди надійшли гроші") : T("Звідки списані гроші")));
    // грошова сторона одна на весь документ
    body.push(sideFields(doc.lines[0][cash], T("Рахунок"), false));
  }
  body.push(el("h2", T("Рядки")));
  doc.lines.forEach((line, i) => {
    const row = el("fieldset");
    row.append(el("legend", T("Рядок {}", i + 1)));
    if (money === "no") {
      row.append(sideFields(line.dt, T("Дебет"), false), sideFields(line.ct, T("Кредит"), false));
    } else {
      row.append(sideFields(line[other], T("Рахунок розрахунків"), true));
    }
    const tail = el("div", undefined, "side");
    tail.append(
      field(T("Сума"), input(line.amount, v => line.amount = v)),
      field(T("Зміст"), input(line.note, v => line.note = v)));
    if (money !== "no" && data.articles.length) {
      tail.append(field(T("У книгу доходів"), select(
        [["", T("не записувати")], ...data.articles.map(a => [`b${a.value}`, a.title])],
        line.income,
        v => line.income = v)));
    }
    if (doc.lines.length > 1) {
      const remove = el("button", T("Прибрати рядок"));
      remove.type = "button";
      remove.onclick = () => {
        const kept = doc.lines[0][cash];
        doc.lines.splice(i, 1);
        if (money !== "no") doc.lines[0][cash] = kept;
        renderForm();
      };
      tail.append(remove);
    }
    row.append(tail);
    body.push(row);
  });
  const add = el("button", T("+ Рядок"));
  add.type = "button";
  add.onclick = () => {
    const last = structuredClone(doc.lines.at(-1));
    last.amount = "";
    doc.lines.push(last);
    renderForm();
  };
  body.push(add, el("div", undefined, "preview"));
  $("form-body").replaceChildren(...body);
  $("form-body").scrollTop = scroll;
}

const emptySide = () => ({ account: "", dims: [], quantity: "" });
const emptyRow = service => ({ service, item: "", account: "", account_to: "", quantity: "", amount: "", tax: "", side: emptySide() });

// вибір значення з довідника; `holder[key]` — ключ, назва — в `titles`
function choose(label, holder, key, catalog, owner = () => "", cleared = []) {
  const titles = entering.input.titles;
  const b = el("button", titles[holder[key]] || "—", "value");
  b.type = "button";
  b.onclick = async () => {
    const picked = await pickValue(label, catalog, owner());
    if (!picked) return;
    holder[key] = picked.value;
    if (picked.value) titles[picked.value] = picked.title;
    for (const other of cleared) holder[other] = "";
    renderForm();
  };
  return field(label, b);
}

function account(label, holder, key, empty = T("— рахунок —"), filter = () => true) {
  return field(label, select(
    [["", empty], ...entering.data.accounts.filter(a => filter(a) || a.id === holder[key]).map(a => [a.id, `${a.code} ${a.title}`])],
    holder[key],
    id => { holder[key] = id; renderForm(); }));
}

// рахунки, на яких обліковується номенклатура
const stockAccount = a => a.quantitative && a.dims.some(k => k.catalog === "Номенклатура");

function renderGoods() {
  const { data, input: doc } = entering;
  const scheme = data.form.scheme, goods = doc.goods;
  const trade = scheme === "purchase" || scheme === "sale";
  const scroll = $("form-body").scrollTop;
  const head = el("div", undefined, "form-head");
  head.append(
    field(T("Дата"), input(doc.date, v => doc.date = v, "date")),
    field(T("Номер"), Object.assign(input(doc.number, v => doc.number = v), { placeholder: T("наступний") })));
  if (data.operations.length) {
    head.append(field(T("Вид операції"), select(
      [["", "—"], ...data.operations.map(o => [o.value, o.title])],
      doc.operation,
      v => doc.operation = v)));
  }
  headerChoices(head, data, doc);
  head.append(field(T("Коментар"), input(doc.comment, v => doc.comment = v)));
  const body = [head];

  const who = el("div", undefined, "form-head");
  if (trade) {
    who.append(
      choose(T("Контрагент"), goods, "counterparty", "Контрагенты", undefined, ["contract"]),
      choose(T("Договір"), goods, "contract", "ДоговорыКонтрагентов", () => goods.counterparty),
      account(T("Рахунок розрахунків"), goods, "settlement"));
  }
  if (scheme === "transfer") {
    who.append(choose(T("Зі складу"), goods, "warehouse", "Склады"), choose(T("На склад"), goods, "warehouse_to", "Склады"));
  } else if (scheme !== "sale") {
    who.append(choose(T("Склад"), goods, "warehouse", "Склады"));
  }
  body.push(who);
  if (scheme === "writeoff") {
    body.push(el("h2", T("Куди списати")), sideFields(goods.expense, T("Рахунок витрат"), false));
  }

  body.push(el("h2", T("Рядки")));
  goods.rows.forEach((row, i) => {
    const box = el("fieldset");
    box.append(el("legend", T("Рядок {}", i + 1) + (scheme === "purchase" ? ` — ${row.service ? T("послуга") : T("товар")}` : "")));
    const main = el("div", undefined, "side");
    // з новим товаром податкове призначення визначається наново
    main.append(choose(row.service ? T("Послуга") : T("Номенклатура"), row, "item", "Номенклатура", undefined, ["tax"]));
    if (!row.service) main.append(account(T("Рахунок обліку"), row, "account", T("— рахунок —"), stockAccount));
    if (scheme === "transfer") main.append(account(T("Рахунок в отримувача"), row, "account_to", T("той самий"), stockAccount));
    main.append(field(T("Кількість"), input(row.quantity, v => row.quantity = v)));
    if (trade) main.append(field(T("Сума"), input(row.amount, v => row.amount = v)));
    box.append(main);
    if (row.service) box.append(sideFields(row.side, scheme === "sale" ? T("Рахунок доходу") : T("Рахунок витрат"), false));
    if (goods.rows.length > 1) {
      const remove = el("button", T("Прибрати рядок"));
      remove.type = "button";
      remove.onclick = () => { goods.rows.splice(i, 1); renderForm(); };
      box.append(remove);
    }
    body.push(box);
  });
  const adding = (title, service) => {
    const b = el("button", title);
    b.type = "button";
    b.onclick = () => {
      // рахунки й аналітика — як у попередньому такому самому рядку
      const like = goods.rows.findLast(r => r.service === service);
      const row = like ? structuredClone(like) : emptyRow(service);
      row.item = row.tax = row.quantity = row.amount = "";
      goods.rows.push(row);
      renderForm();
    };
    return b;
  };
  if (scheme === "purchase") body.push(adding(T("+ Товар"), false), adding(T("+ Послуга"), true));
  else body.push(adding(T("+ Рядок"), scheme === "sale"));
  body.push(el("div", undefined, "preview"));
  $("form-body").replaceChildren(...body);
  $("form-body").scrollTop = scroll;
}

// у грошових документах усі рядки мають ту саму грошову сторону
function collected() {
  const doc = structuredClone(entering.input);
  const money = entering.data.form.money;
  if (money !== "no") {
    const cash = money === "dt" ? "dt" : "ct";
    for (const line of doc.lines) line[cash] = doc.lines[0][cash];
  }
  return doc;
}

const emptyLine = () => ({ dt: emptySide(), ct: emptySide(), amount: "", note: "", income: "" });
const today = () => new Date().toLocaleDateString("sv");

// рахунки та види аналітики за час роботи з базою не міняються, а читаються довго
async function formData(name) {
  view.formData ??= new Map();
  const cached = view.formData.get(name);
  if (cached) return cached;
  const data = await load("form_data", { form: name });
  if (data) view.formData.set(name, data);
  return data;
}

async function openForm(name, doc, title) {
  const data = await formData(name);
  if (!data) return;
  if (!doc.date) doc.date = today();
  doc.titles ??= {};
  if (!doc.goods && !doc.salary && !doc.sheet && !doc.payout && !doc.lines.length) doc.lines.push(emptyLine());
  Object.assign(entering, { data, input: doc });
  $("form-title").textContent = `${data.form.title}: ${title}`;
  renderForm();
  $("form-body").scrollTop = 0;
  enter("form");
}

async function changeOperation(operation) {
  const { data, input: doc } = entering;
  doc.operation = operation;
  if (data.form.money === "no" || doc.id) return;
  // Зміна звичайної операції не очищає вже заповнені рядки.
  const sample = await load("blank", { form: doc.form, operation });
  if (!sample || entering.input !== doc || doc.operation !== operation) return;
  // виплата за відомостями має інший вигляд, ніж звичайні рядки
  if (sample.payout) {
    doc.payout = sample.payout;
    doc.lines = [];
  } else if (doc.payout) {
    doc.payout = null;
    doc.lines = [emptyLine()];
  } else {
    return;
  }
  renderForm();
}

async function newDocument() {
  const doc = await load("blank", { form: view.tableName, operation: "" });
  if (doc) await openForm(view.tableName, doc, T("новий"));
}

$("new-doc").onclick = newDocument;
$("doc-copy").onclick = async () => {
  const doc = await load("draft", { id: view.doc.id });
  if (doc) await openForm(view.doc.form, doc, T("на підставі"));
};
$("doc-edit").onclick = async () => {
  const doc = await load("own", { id: view.doc.id });
  if (doc) await openForm(view.doc.form, doc, T("зміна"));
};
$("doc-delete").onclick = async () => {
  if (!await ask(T("Вилучити «{}» разом із проводками?", $("document-title").textContent))) return;
  const done = await load("delete_document", { id: view.doc.id });
  if (done === undefined || $("error").textContent) return;
  await goBack("data");
  const back = view.current;
  await refreshData();
  if (back === "card" || back === "analytics") tab("balance");
};
$("form-cancel").onclick = () => goBack("data");
$("form-preview").onclick = async () => {
  const rows = await load("preview", { input: collected() });
  if (!rows) return;
  const box = $("form-body").querySelector(".preview");
  box.replaceChildren(el("h2", T("Проводки")), entryTable(rows, false));
  box.scrollIntoView();
};
$("form-save").onclick = async () => {
  $("form-save").disabled = true;
  try {
    const input = collected();
    const session = view.session;
    let id = "", confirmed = "";
    while (!id) {
      const result = await load("save_document", { input, confirmed });
      if (!result) return;
      [id, confirmed] = result;
      if (id) break;
      if (!confirmed || !await ask(T("Після видачі залишок у касі становитиме {}. Усе одно провести ордер?", confirmed))) return;
      if (session !== view.session) return;
    }
    // форма й попередній перегляд документа прибираються з історії
    let from = view.history.pop() ?? "data";
    if (typeof from === "object") from = view.history.pop() ?? "data";
    if (typeof from === "object") await openDocument(from.id, true);
    else show(from);
    await refreshData();
    await openDocument(id);
  } finally {
    $("form-save").disabled = false;
  }
};
