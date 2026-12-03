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
      if (!found.length) list.append(el("li", "Нічого не знайдено", "empty"));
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
    [["", "— рахунок —"], ...accounts.map(a => [a.id, `${a.code} ${a.title}`])],
    side.account,
    id => { side.account = id; side.dims = []; side.quantity = ""; renderForm(); });
  box.append(field(title, chosen));
  const account = accounts.find(a => a.id === side.account);
  if (!account) return box;
  for (const kind of account.dims) {
    let dim = side.dims.find(d => d.kind === kind.id);
    if (!dim) side.dims.push(dim = { kind: kind.id, value: "", title: "" });
    const b = el("button", dim.title || (auto && kind.auto ? "визначиться саме" : "—"), "value");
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
  if (account.quantitative) box.append(field("Кількість", input(side.quantity, v => side.quantity = v)));
  return box;
}

function renderForm() {
  const { data, input: doc } = entering;
  const money = data.form.money;
  const scroll = $("form-body").scrollTop;
  const head = el("div", undefined, "form-head");
  head.append(
    field("Дата", input(doc.date, v => doc.date = v, "date")),
    field("Номер", Object.assign(input(doc.number, v => doc.number = v), { placeholder: "наступний" })));
  if (data.operations.length) {
    head.append(field("Вид операції", select(
      [["", "—"], ...data.operations.map(o => [o.value, o.title])],
      doc.operation,
      operation => changeOperation(operation))));
  }
  head.append(field("Коментар", input(doc.comment, v => doc.comment = v)));
  const body = [head];

  const cash = money === "dt" ? "dt" : "ct", other = money === "dt" ? "ct" : "dt";
  if (money !== "no") {
    body.push(el("h2", money === "dt" ? "Куди надійшли гроші" : "Звідки списані гроші"));
    // грошова сторона одна на весь документ
    body.push(sideFields(doc.lines[0][cash], "Рахунок", false));
  }
  body.push(el("h2", "Рядки"));
  doc.lines.forEach((line, i) => {
    const row = el("fieldset");
    row.append(el("legend", `Рядок ${i + 1}`));
    if (money === "no") {
      row.append(sideFields(line.dt, "Дебет", false), sideFields(line.ct, "Кредит", false));
    } else {
      row.append(sideFields(line[other], "Рахунок розрахунків", true));
    }
    const tail = el("div", undefined, "side");
    tail.append(
      field("Сума", input(line.amount, v => line.amount = v)),
      field("Зміст", input(line.note, v => line.note = v)));
    if (money !== "no" && data.articles.length) {
      tail.append(field("У книгу доходів", select(
        [["", "не записувати"], ...data.articles.map(a => [`b${a.value}`, a.title])],
        line.income,
        v => line.income = v)));
    }
    if (doc.lines.length > 1) {
      const remove = el("button", "Прибрати рядок");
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
  const add = el("button", "+ Рядок");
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

const today = () => new Date().toLocaleDateString("sv");

async function openForm(name, doc, title) {
  const data = await load("form_data", { form: name });
  if (!data) return;
  if (!doc.date) doc.date = today();
  if (!doc.lines.length) doc.lines.push({ dt: { account: "", dims: [], quantity: "" }, ct: { account: "", dims: [], quantity: "" }, amount: "", note: "", income: "" });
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
  // звичні рахунки для вибраної операції; дата, номер і суми лишаються
  const sample = await load("blank", { form: doc.form, operation });
  if (!sample || entering.input !== doc || !sample.lines.length) return;
  sample.lines[0].amount = doc.lines[0].amount;
  doc.lines = sample.lines;
  renderForm();
}

async function newDocument() {
  const doc = await load("blank", { form: view.tableName, operation: "" });
  if (doc) await openForm(view.tableName, doc, "новий");
}

$("new-doc").onclick = newDocument;
$("doc-copy").onclick = async () => {
  const doc = await load("draft", { id: view.doc.id });
  if (doc) await openForm(view.doc.form, doc, "копія");
};
$("doc-edit").onclick = async () => {
  const doc = await load("own", { id: view.doc.id });
  if (doc) await openForm(view.doc.form, doc, "зміна");
};
$("doc-delete").onclick = async () => {
  if (!await ask(`Вилучити «${$("document-title").textContent}» разом із проводками?`)) return;
  const done = await load("delete_document", { id: view.doc.id });
  if (done === undefined || $("error").textContent) return;
  show(view.history.pop() ?? "data");
  const back = view.current;
  await refreshData();
  if (back === "card" || back === "analytics") tab("balance");
};
$("form-cancel").onclick = () => show(view.history.pop() ?? "data");
$("form-preview").onclick = async () => {
  const rows = await load("preview", { input: collected() });
  if (!rows) return;
  const box = $("form-body").querySelector(".preview");
  box.replaceChildren(el("h2", "Проводки"), entryTable(rows, false));
  box.scrollIntoView();
};
$("form-save").onclick = async () => {
  $("form-save").disabled = true;
  try {
    const id = await load("save_document", { input: collected() });
    if (!id) return;
    // форма й попередній перегляд документа прибираються з історії
    view.history.pop();
    if (view.history.at(-1) === "document") view.history.pop();
    show(view.history.pop() ?? "data");
    await refreshData();
    await openDocument(id);
  } finally {
    $("form-save").disabled = false;
  }
};
