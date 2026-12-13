// Відомість на виплату зарплати та виплата за нею. Рахує лише ядро.
const SHEET_KINDS = () => [["regular", T("Чергова виплата")], ["advance", T("Аванс")], ["funds", T("Перерахування внесків")]];

function docPick(label, holder, key, catalog, { clear = false } = {}) {
  const titles = (entering.input.sheet ?? entering.input.payout).titles;
  const b = el("button", titles[holder[key]] || "—", "value");
  b.type = "button";
  b.setAttribute("aria-label", label);
  b.onclick = async () => {
    const picked = await pickValue(label, catalog, "");
    if (!picked || (!picked.value && !clear)) return;
    holder[key] = picked.value;
    if (picked.value) titles[picked.value] = picked.title;
    renderForm();
  };
  return b;
}

async function countSheet(fill) {
  const doc = entering.input;
  const counted = await load("sheet_count", { input: collected(), fill });
  if (!counted || entering.input !== doc) return;
  doc.sheet = counted;
  renderForm();
}

function renderSheet() {
  const doc = entering.input;
  const s = doc.sheet;
  s.titles ??= {};
  s.month ||= doc.date.slice(0, 7);
  s.kind ||= "regular";
  for (const key of ["rows", "taxes", "funds", "warnings"]) s[key] ??= [];
  const scroll = $("form-body").scrollTop;
  const titled = key => TR(s.titles[key] ?? "");

  const head = el("div", undefined, "form-head");
  head.append(
    field(T("Дата"), input(doc.date, v => doc.date = v, "date")),
    field(T("Номер"), Object.assign(input(doc.number, v => doc.number = v), { placeholder: T("наступний") })),
    field(T("Місяць нарахування"), input(s.month, v => s.month = v, "month")),
    field(T("Вид виплати"), select(SHEET_KINDS(), s.kind, kind => {
      // рядки іншого виду виплати не годяться
      Object.assign(s, { kind, rows: [], taxes: [], funds: [], warnings: [] });
      renderForm();
    })),
    field(T("Підрозділ"), docPick(T("Підрозділ"), s, "department", "ПодразделенияОрганизаций", { clear: true })),
    field(T("Округлення"), docPick(T("Округлення"), s, "rounding", "СпособыОкругленияПриВыплатеЗарплаты")),
    field(T("Коментар"), input(doc.comment, v => doc.comment = v)));

  const action = (title, fill, className) => {
    const b = el("button", title, className);
    b.type = "button";
    b.onclick = () => countSheet(fill);
    return b;
  };
  const actions = el("div", undefined, "side");
  actions.append(action(T("Заповнити"), true, "primary"), action(T("Перерахувати"), false));
  const body = [head, actions,
    el("p", T("Заповнення бере борги за вибраний місяць на дату відомості. Зайві рядки приберіть, суми за потреби виправте, натисніть «Перерахувати», потім проведіть."), "hint")];
  if (s.warnings.length) {
    const list = el("ul", undefined, "warnings");
    list.append(...s.warnings.map(w => el("li", TR(w), "warn")));
    body.push(el("h2", T("Зверніть увагу")), list);
  }

  if (s.kind !== "funds" && s.rows.length) {
    const advance = s.kind === "advance";
    body.push(el("h2", T("До виплати")), grid(
      [T("Фізична особа"), T("Рахунок"), ...(advance ? [T("Нараховано")] : []), T("Належить"), T("Сума"), T("Копійки далі"), T("Вручну"), ""],
      s.rows.map((r, i) => {
        const manual = el("input");
        manual.type = "checkbox";
        manual.checked = !r.auto;
        manual.setAttribute("aria-label", T("Вручну"));
        manual.onchange = () => r.auto = !manual.checked;
        return [
          s.titles[r.person] ?? "",
          s.titles[r.account] ?? "",
          ...(advance ? [r.gross] : []),
          r.due,
          cell(T("Сума"), r.amount, v => { r.amount = v; r.auto = false; manual.checked = true; }),
          r.rounding,
          manual,
          removeButton(s.rows, i),
        ];
      })), el("p", T("Разом до виплати: {}", sumOf(s.rows, "amount"))));
  }
  if (s.taxes.length) {
    body.push(el("h2", T("ПДФО та військовий збір")), grid(
      [T("Фізична особа"), T("Вид доходу"), T("База"), T("Податок")],
      s.taxes.map(t => [s.titles[t.person] ?? "", titled(t.income), t.base, t.tax])),
      el("p", T("Разом податків: {}", sumOf(s.taxes, "tax"))));
  }
  if (s.funds.length) {
    const editable = s.kind === "funds";
    body.push(el("h2", T("Єдиний соціальний внесок")), grid(
      [T("Податок"), T("Стаття"), T("Сума"), ...(editable ? [""] : [])],
      s.funds.map((f, i) => [
        titled(f.tax),
        titled(f.article),
        ...(editable ? [cell(T("Сума"), f.amount, v => f.amount = v), removeButton(s.funds, i)] : [f.amount]),
      ])), el("p", T("Разом внесків: {}", sumOf(s.funds, "amount"))));
  }
  body.push(el("div", undefined, "preview"));
  $("form-body").replaceChildren(...body);
  $("form-body").scrollTop = scroll;
}

function renderPayout() {
  const { data, input: doc } = entering;
  const p = doc.payout;
  p.titles ??= {};
  p.sheets ??= [];
  const scroll = $("form-body").scrollTop;
  const head = el("div", undefined, "form-head");
  head.append(
    field(T("Дата"), input(doc.date, v => doc.date = v, "date")),
    field(T("Номер"), Object.assign(input(doc.number, v => doc.number = v), { placeholder: T("наступний") })),
    field(T("Вид операції"), select(
      [["", "—"], ...data.operations.map(o => [o.value, o.title])],
      doc.operation,
      operation => changeOperation(operation))),
    field(T("Коментар"), input(doc.comment, v => doc.comment = v)));

  headerChoices(head, data, doc);
  const money = el("div", undefined, "form-head");
  money.append(field(T("Рахунок"), select(
    [["", T("— рахунок —")], ...data.accounts.map(a => [a.id, `${a.code} ${a.title}`])],
    p.account,
    id => p.account = id)));
  if (doc.form !== "РасходныйКассовыйОрдер") {
    money.append(field(T("Банківський рахунок"), docPick(T("Банківський рахунок"), p, "bank_account", "БанковскиеСчета")));
  }
  money.append(field(T("Стаття руху грошей"), docPick(T("Стаття руху грошей"), p, "article", "СтатьиДвиженияДенежныхСредств", { clear: true })));

  const body = [head, el("h2", T("Звідки списані гроші")), money, el("h2", T("Відомості"))];
  if (p.sheets.length) {
    body.push(grid([T("Відомість"), ""], p.sheets.map((key, i) => [p.titles[key] ?? "", removeButton(p.sheets, i)])));
  }
  const add = el("button", T("+ Відомість"));
  add.type = "button";
  add.onclick = async () => {
    const found = await load("unpaid_sheets", { input: collected() });
    if (!found || entering.input !== doc) return;
    const free = found.filter(v => !p.sheets.includes(v.value));
    const choice = select(
      [["", free.length ? T("— виберіть відомість —") : T("Невиплачених відомостей немає")],
        ...free.map(v => [v.value, `${v.title} — ${v.amount}`])],
      "",
      key => {
        if (!key) return;
        p.sheets.push(key);
        p.titles[key] = free.find(v => v.value === key).title;
        renderForm();
      });
    choice.setAttribute("aria-label", T("Відомість"));
    add.replaceWith(choice);
    choice.focus();
  };
  body.push(add, el("p", T("Суми й проводки беруться з відомостей."), "hint"), el("div", undefined, "preview"));
  $("form-body").replaceChildren(...body);
  $("form-body").scrollTop = scroll;
}
