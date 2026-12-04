// «Нарахування зарплати»: заповнення, перевірка й виправлення. Рахує лише ядро.
const cents = text => Math.round(Number(String(text).replace(/\s/g, "").replace(",", ".")) * 100) || 0;
// суми показуються так само, як їх віддає ядро: «1 234,50»
const hryvnias = value => (value / 100).toLocaleString("uk", { minimumFractionDigits: 2 });
const sumOf = (rows, ...keys) => hryvnias(rows.reduce((sum, r) => sum + keys.reduce((s, k) => s + cents(r[k]), 0), 0));
// ставка приходить часткою («0,0841»), показується відсотками
const percent = text => (Math.round(Number(String(text).replace(",", ".")) * 10000) / 100).toLocaleString("uk");
const whole = text => Math.max(0, Math.trunc(Number(text) || 0));

function salaryPick(label, holder, key, catalog, { clear = false, changed } = {}) {
  const s = entering.input.salary;
  const b = el("button", s.titles[holder[key]] || "—", "value");
  b.type = "button";
  b.setAttribute("aria-label", label);
  b.onclick = async () => {
    const picked = await pickValue(label, catalog, "");
    if (!picked || (!picked.value && !clear)) return;
    holder[key] = picked.value;
    if (picked.value) s.titles[picked.value] = picked.title;
    changed?.();
    renderForm();
  };
  return b;
}

function cell(label, value, set, type = "text", className = "num") {
  const e = input(value, set, type);
  e.className = className;
  e.setAttribute("aria-label", label);
  return e;
}

function removeButton(rows, i) {
  const b = el("button", "×");
  b.type = "button";
  b.title = T("Прибрати рядок");
  b.setAttribute("aria-label", T("Прибрати рядок"));
  b.onclick = () => { rows.splice(i, 1); renderForm(); };
  return b;
}

function grid(columns, rows) {
  const t = el("table");
  const head = t.createTHead().insertRow();
  head.append(...columns.map(c => el("th", c)));
  const body = t.createTBody();
  for (const cells of rows) {
    const tr = body.insertRow();
    for (const content of cells) tr.insertCell().append(content);
  }
  const box = el("div", undefined, "grid-box");
  box.append(t);
  return box;
}

async function countSalary(fill) {
  const doc = entering.input;
  const counted = await load("salary_count", { input: collected(), fill });
  if (!counted || entering.input !== doc) return;
  doc.salary = counted;
  renderForm();
}

function renderSalary() {
  const doc = entering.input;
  const s = doc.salary;
  s.titles ??= {};
  s.month ||= doc.date.slice(0, 7);
  for (const key of ["accruals", "deductions", "pit", "esv", "warnings"]) s[key] ??= [];
  const scroll = $("form-body").scrollTop;

  const preliminary = el("input");
  preliminary.type = "checkbox";
  preliminary.checked = !!s.preliminary;
  preliminary.onchange = () => s.preliminary = preliminary.checked;

  const head = el("div", undefined, "form-head");
  head.append(
    field(T("Дата"), input(doc.date, v => doc.date = v, "date")),
    field(T("Номер"), Object.assign(input(doc.number, v => doc.number = v), { placeholder: T("наступний") })),
    field(T("Місяць нарахування"), input(s.month, v => { s.month = v; s.norm_days = s.norm_hours = 0; }, "month")),
    field(T("Аванс"), preliminary),
    field(T("Підрозділ"), salaryPick(T("Підрозділ"), s, "department", "ПодразделенияОрганизаций", { clear: true })),
    field(T("Норма днів"), cell(T("Норма днів"), s.norm_days || "", v => s.norm_days = whole(v))),
    field(T("Норма годин"), cell(T("Норма годин"), s.norm_hours || "", v => s.norm_hours = whole(v))),
    field(T("Коментар"), input(doc.comment, v => doc.comment = v)));

  const action = (title, fill, className) => {
    const b = el("button", title, className);
    b.type = "button";
    b.onclick = () => countSalary(fill);
    return b;
  };
  const actions = el("div", undefined, "side");
  actions.append(action(T("Заповнити"), true, "primary"), action(T("Перерахувати"), false));

  const body = [head, actions,
    el("p", T("Заповнення бере працівників і ставки з бази. Перевірте суми, виправте потрібне, натисніть «Перерахувати», потім проведіть."), "hint")];
  const end = monthEnd(s.month);
  if (end) body.push(appliedBlock(end));
  if (s.warnings.length) {
    const list = el("ul", undefined, "warnings");
    list.append(...s.warnings.map(w => el("li", TR(w), "warn")));
    body.push(el("h2", T("Зверніть увагу")), list);
  }

  body.push(el("h2", T("Нарахування")), grid(
    [T("Співробітник"), T("Вид нарахування"), T("Дата з"), T("Дата по"), T("Розмір"), T("Дні"), T("Години"), T("Сума"), T("Вручну"), ""],
    s.accruals.map((a, i) => {
      const manual = el("input");
      manual.type = "checkbox";
      manual.checked = !a.auto;
      manual.setAttribute("aria-label", T("Вручну"));
      manual.onchange = () => a.auto = !manual.checked;
      return [
        // з іншим працівником підрозділ і посада визначаються наново
        salaryPick(T("Співробітник"), a, "employee", "Сотрудники", { changed: () => a.department = a.position = "" }),
        salaryPick(T("Вид нарахування"), a, "kind", "Начисления"),
        cell(T("Дата з"), a.from, v => a.from = v, "date", ""),
        cell(T("Дата по"), a.to, v => a.to = v, "date", ""),
        cell(T("Розмір"), a.size, v => a.size = v),
        cell(T("Дні"), a.days, v => a.days = whole(v), "text", "small"),
        cell(T("Години"), a.hours, v => a.hours = whole(v), "text", "small"),
        // виправлена сума лишається такою, як увели
        cell(T("Сума"), a.result, v => { a.result = v; a.auto = false; manual.checked = true; }),
        manual,
        removeButton(s.accruals, i),
      ];
    })));
  const add = (title, rows, row) => {
    const b = el("button", title);
    b.type = "button";
    b.onclick = () => { rows.push(row()); renderForm(); };
    return b;
  };
  body.push(el("p", T("Разом нараховано: {}", sumOf(s.accruals, "result"))),
    add(T("+ Нарахування"), s.accruals, () => ({
      employee: "", department: "", position: "", kind: "", from: "", to: "", size: "", result: "",
      days: s.norm_days || 0, hours: s.norm_hours || 0, auto: true,
    })));

  body.push(el("h2", T("Утримання")));
  if (s.deductions.length) {
    body.push(grid([T("Співробітник"), T("Вид утримання"), T("Сума"), ""], s.deductions.map((d, i) => [
      salaryPick(T("Співробітник"), d, "employee", "Сотрудники", { changed: () => d.department = "" }),
      salaryPick(T("Вид утримання"), d, "kind", "Удержания"),
      cell(T("Сума"), d.result, v => d.result = v),
      removeButton(s.deductions, i),
    ])));
  }
  body.push(add(T("+ Утримання"), s.deductions, () => ({ employee: "", department: "", kind: "", result: "" })));

  if (s.pit.length) {
    body.push(el("h2", T("ПДФО та військовий збір")), grid(
      [T("Фізична особа"), T("Вид доходу"), T("База"), T("Податкова пільга"), T("Кількість пільг"), T("Сума пільги"), T("Податок")],
      // військовий збір пільг не має
      s.pit.map(p => ({ p, levy: (s.titles[p.income] ?? "").startsWith("Військовий збір") })).map(({ p, levy }) => [
        s.titles[p.person] ?? "",
        s.titles[p.income] ?? "",
        p.base,
        levy ? "" : salaryPick(T("Податкова пільга"), p, "benefit", "ВидыЛьготПоНДФЛ", { clear: true, changed: () => p.benefit_count = p.benefit ? p.benefit_count || 1 : 0 }),
        levy ? "" : cell(T("Кількість пільг"), p.benefit_count || "", v => p.benefit_count = whole(v), "text", "small"),
        p.benefit_sum,
        p.tax,
      ])), el("p", T("Разом податків: {}", sumOf(s.pit, "tax"))));
  }
  if (s.esv.length) {
    body.push(el("h2", T("Єдиний соціальний внесок")), grid(
      [T("Фізична особа"), T("Вид нарахування"), T("Ставка, %"), T("Дохід"), T("База"), T("Доплата до мінімуму"), T("Внесок")],
      s.esv.map(e => [
        s.titles[e.person] ?? "",
        TR(s.titles[e.kind] ?? ""),
        percent(e.rate),
        e.income,
        e.base,
        e.top_up,
        sumOf([e], "amount", "top_up_amount"),
      ])), el("p", T("Разом внесків: {}", sumOf(s.esv, "amount", "top_up_amount"))));
  }
  body.push(el("div", undefined, "preview"));
  $("form-body").replaceChildren(...body);
  $("form-body").scrollTop = scroll;
}
