// «Кадрові накази»: вікно лише збирає наказ; перевіряє, рахує вплив і складає текст ядро.
const ORDER_KINDS = [["hire", "Прийняття на роботу"], ["transfer", "Переведення"], ["unpaid", "Відпустка без збереження зарплати"], ["annual", "Щорічна відпустка"], ["military", "Військова служба"], ["dismiss", "Звільнення"]];
const orderView = { year: "", data: null, edit: null, people: [], month: "", report: [], choices: { positions: [], departments: [] } };
const orderKind = kind => T(ORDER_KINDS.find(k => k[0] === kind)?.[1] ?? kind);

async function openOrders() {
  tab("orders");
  orderView.report = [];
  mark();
  if (!orderView.month) {
    const period = await load("data_period", {});
    orderView.month = (period?.[1] ?? new Date().toISOString()).slice(0, 7);
  }
  orderView.edit = null;
  await showOrders();
}

async function showOrders() {
  const data = await load("orders", { year: orderView.year });
  if (!data) return;
  orderView.data = data;
  orderView.year ||= data.years[0] ?? "";
  renderOrders();
}

// edit — наказ, який правиться; новий має id 0
async function editOrder(order) {
  orderView.edit = order;
  orderView.people = await load("order_people", { date: order.date }) ?? [];
  if (order.kind === "hire" || order.kind === "transfer") orderView.choices = await load("order_choices", {}) ?? { positions: [], departments: [] };
  renderOrders();
}

async function newOrder(kind) {
  const date = monthEnd(orderView.month) < isoToday() ? monthEnd(orderView.month) : isoToday();
  const number = await load("order_number", { date });
  if (number === null) return;
  await editOrder({ id: 0, kind, number, date, ground: "", basis: "", items: [blankItem(date, "")] });
}

const blankItem = (since, till) => ({ employee: "", name: "", since, till, person: "", new_person: false, tax_code: "", birth: "", position: "", department: "", salary: "", linked: false });

const isoToday = () => new Date().toLocaleDateString("sv-SE");

// накази, видані поза програмою: що не завантажилось, показується списком
async function loadOrders() {
  const done = await load("orders_load", { title: T("Таблиця наказів"), filter: T("Таблиця CSV") });
  if (!done) return;
  orderView.report = [T("Завантажено наказів: {}, уже були: {}.", done.orders, done.known),
    ...done.skipped.map(s => `${s.what} — ${TR(s.why)}`)];
  orderView.edit = null;
  orderView.year = "";
  await showOrders();
}

async function renewOrders() {
  const order = await load("order_renew", { month: orderView.month });
  if (order) await editOrder(order);
}

async function changeOrder(id) {
  const order = await load("order", { id });
  if (order) await editOrder(order);
}

async function saveOrder() {
  const order = orderView.edit;
  const id = await load("order_save", { order: { ...order, items: order.items.filter(i => order.kind === "hire" ? i.name || i.person : i.employee) } });
  if (id === null) return;
  orderView.edit = null;
  orderView.year = order.date.slice(0, 4);
  await showOrders();
}

async function deleteOrder(row) {
  if (!await ask(T("Вилучити наказ № {} від {}?", row.number, isoDay(row.date)))) return;
  await load("order_delete", { id: row.id });
  if (!$("error").textContent) { orderView.year = ""; await showOrders(); }
}

function orderForm() {
  const o = orderView.edit;
  const box = el("fieldset");
  box.append(el("legend", `${o.id ? T("Зміна наказу") : T("Новий наказ")}: ${orderKind(o.kind)}`));
  const head = el("div", undefined, "form-head");
  head.append(
    field(T("Номер"), input(o.number, v => o.number = v)),
    field(T("Дата наказу"), input(o.date, async v => { o.date = v; if (v) await editOrder(o); }, "date")),
    field(T("Підстава"), input(o.basis, v => o.basis = v)));
  if (o.kind === "dismiss") head.append(field(T("Стаття закону"), input(o.ground, v => o.ground = v)));
  box.append(head);

  const leave = !["dismiss", "hire", "transfer"].includes(o.kind);
  if (o.kind === "hire") {
    box.append(...o.items.map((item, n) => hireBlock(o, item, n)));
  } else if (o.kind === "transfer") {
    box.append(...transferRows(o), el("p", T("Заповніть лише те, що змінюється."), "hint"));
  } else {
  const columns = [T("Співробітник"), leave ? T("З") : T("Останній день роботи"), ...(leave ? [T("По")] : []), ""];
  box.append(grid(columns, o.items.map((item, n) => {
    const remove = timeButton("×", () => { o.items.splice(n, 1); renderOrders(); });
    remove.title = T("Вилучити");
    return [
      select(employeeOptions(item), item.employee, v => item.employee = v),
      input(item.since, v => item.since = v, "date"),
      ...(leave ? [input(item.till, v => item.till = v, "date")] : []),
      remove,
    ];
  })));
  }
  if (o.kind === "unpaid" || o.kind === "military") box.append(el("p", T("Порожнє «По» — без строку."), "hint"));

  const actions = el("div", undefined, "side");
  actions.append(
    timeButton(T("+ Працівник"), () => {
      const last = o.items.at(-1);
      o.items.push(blankItem(last?.since ?? o.date, last?.till ?? ""));
      renderOrders();
    }),
    timeButton(T("Записати наказ"), saveOrder, "primary"),
    timeButton(T("Скасувати"), () => { orderView.edit = null; $("error").textContent = ""; renderOrders(); }));
  box.append(actions);
  return box;
}

function employeeOptions(item) {
  const options = [["", "—"], ...orderView.people.map(p => [p.employee, p.position ? `${p.name} — ${p.position}` : p.name])];
  // людина з наказу лишається у списку, навіть коли в штаті на цю дату її немає
  if (item.employee && !orderView.people.some(p => p.employee === item.employee)) options.push([item.employee, item.name]);
  return options;
}

// переведення: з якої дати та нові посада, підрозділ, оклад
function transferRows(o) {
  const positions = el("datalist");
  positions.id = "positions-transfer";
  positions.append(...orderView.choices.positions.map(p => new Option(p)));
  const rows = o.items.map((item, n) => {
    const position = input(item.position, v => item.position = v);
    position.setAttribute("list", positions.id);
    const remove = timeButton("×", () => { o.items.splice(n, 1); renderOrders(); });
    remove.title = T("Вилучити");
    return [
      select(employeeOptions(item), item.employee, v => item.employee = v),
      input(item.since, v => item.since = v, "date"),
      position,
      select([["", "—"], ...orderView.choices.departments], item.department, v => item.department = v),
      input(item.salary, v => item.salary = v),
      remove,
    ];
  });
  return [grid([T("Співробітник"), T("З"), T("Посада"), T("Підрозділ"), T("Оклад"), ""], rows), positions];
}

// прийняття: особа з довідника або нова, посада, підрозділ, оклад
function hireBlock(o, item, n) {
  const block = el("fieldset");
  block.append(el("legend", `${T("Працівник")} ${n + 1}`));
  const line = el("div", undefined, "form-head");
  const known = item.person && !item.new_person;
  const name = input(item.name, v => item.name = v);
  name.disabled = !!known;
  const pick = timeButton(T("Вибрати з довідника"), async () => {
    const picked = await pickValue(T("Фізична особа"), "ФизическиеЛица", "");
    if (!picked) return;
    Object.assign(item, { person: picked.value, name: picked.title, new_person: false, tax_code: "", birth: "" });
    renderOrders();
  });
  // у записаному наказі особу не замінюють
  pick.hidden = !!item.employee;
  line.append(field(T("Прізвище Ім’я По батькові"), name), pick);
  if (!known) {
    line.append(
      field(T("Податковий номер"), input(item.tax_code, v => item.tax_code = v)),
      field(T("Дата народження"), input(item.birth, v => item.birth = v, "date")));
  }
  const position = input(item.position, v => item.position = v);
  const positions = el("datalist");
  positions.id = `positions-${n}`;
  positions.append(...orderView.choices.positions.map(p => new Option(p)));
  position.setAttribute("list", positions.id);
  const job = el("div", undefined, "form-head");
  job.append(
    field(T("Посада"), position), positions,
    field(T("Підрозділ"), select([["", "—"], ...orderView.choices.departments], item.department, v => item.department = v)),
    field(T("Оклад"), input(item.salary, v => item.salary = v)),
    field(T("З"), input(item.since, v => item.since = v, "date")),
    timeButton(T("Вилучити"), () => { o.items.splice(n, 1); renderOrders(); }));
  block.append(line, job);
  return block;
}

function renderOrders() {
  const data = orderView.data;
  const year = $("order-year");
  year.replaceChildren(...data.years.map(y => new Option(y, y)));
  year.value = orderView.year;
  year.hidden = !data.years.length;
  $("order-month").value = orderView.month;
  const kind = $("order-kind"), picked = kind.value;
  kind.replaceChildren(...ORDER_KINDS.map(k => new Option(T(k[1]), k[0])));
  if (picked) kind.value = picked;

  const content = orderView.report.map(line => el("p", line, "hint"));
  if (orderView.edit) content.push(orderForm());
  if (!data.rows.length) {
    content.push(el("p", T("Наказів ще немає."), "hint"));
  } else {
    content.push(grid(["", T("Номер"), T("Дата"), T("Вид"), T("Співробітник"), T("З"), T("По")], data.rows.map(row => {
      const buttons = el("span", undefined, "row-actions");
      buttons.append(
        timeButton(T("Друк"), () => openPrint(`hr:${row.id}`, "order")),
        timeButton(T("Змінити"), () => changeOrder(row.id)),
        timeButton(T("Вилучити"), () => deleteOrder(row)));
      const till = row.till ? isoDay(row.till) : ["dismiss", "hire", "transfer"].includes(row.kind) ? "" : T("без строку");
      return [buttons, row.number, isoDay(row.date), orderKind(row.kind), row.people.join(", "), isoDay(row.since), till];
    })));
  }
  $("order-body").replaceChildren(...content);
}

$("order-year").onchange = () => { orderView.year = $("order-year").value; orderView.edit = null; showOrders(); };
$("order-month").onchange = () => { orderView.month = $("order-month").value || orderView.month; };
$("order-renew").onclick = renewOrders;
$("order-load").onclick = loadOrders;
$("order-new").onclick = () => newOrder($("order-kind").value);
