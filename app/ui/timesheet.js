// «Табель»: план за режимом і факт по днях. Вікно лише показує; рахує й перевіряє ядро.
const timeView = { month: "", data: null, brush: { code: "Р", hours: "", night: "", evening: "", overtime: "" }, who: null, regimes: [], edit: null, leaves: [], leave: null };
const WEEKDAYS = ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Нд"];

async function openTimesheet() {
  tab("timesheet");
  mark();
  if (!timeView.month) {
    const period = await load("data_period", {});
    timeView.month = (period?.[1] ?? new Date().toISOString()).slice(0, 7);
  }
  $("time-month").value = timeView.month;
  await showTimesheet();
}

async function showTimesheet(keepError = false) {
  const month = timeView.month, error = $("error").textContent;
  const data = await load("timesheet", { month });
  if (!data || month !== timeView.month) return;
  timeView.data = data;
  renderTimesheet();
  if (keepError) $("error").textContent = error;
}

const dateOf = day => `${timeView.month}-${String(day).padStart(2, "0")}`;

async function markDay(row, day) {
  const b = timeView.brush;
  await load("timesheet_mark", { mark: { employee: row.employee, date: dateOf(day), ...b } });
  await showTimesheet(true);
}

async function fillTimesheet(employee) {
  await load("timesheet_fill", { month: timeView.month, employee });
  await showTimesheet(true);
}

function regimeTitle(r) {
  if (r.kind === "cycle") return T("змінний {}/{}, {} год", r.work, r.rest, r.hours[0]);
  const days = r.hours.map((h, i) => h ? `${T(WEEKDAYS[i])} ${h}` : "").filter(Boolean).join(", ");
  return r.period ? `${days}; ${T("підсумований облік, {} міс.", r.period)}` : days;
}

async function chooseEmployee(row) {
  timeView.who = row ? { employee: row.employee, name: row.name } : null;
  timeView.edit = timeView.leave = null;
  if (row) {
    timeView.regimes = await load("regimes", { employee: row.employee }) ?? [];
    timeView.leaves = await load("leaves", { employee: row.employee }) ?? [];
  }
  renderTimesheet();
}

function editRegime(old) {
  const from = old ?? timeView.regimes[0];
  timeView.edit = {
    was: old?.since ?? "",
    since: old?.since ?? dateOf(1),
    kind: from?.kind ?? "week",
    week: from?.kind === "week" ? [...from.hours] : ["8", "8", "8", "8", "8", "", ""],
    shift: from?.kind === "cycle" ? from.hours[0] : "12",
    work: from?.work || 2,
    rest: from?.kind === "cycle" ? from.rest : 2,
    period: from?.period ?? 0,
  };
  renderTimesheet();
}

async function reloadRegimes() {
  const row = timeView.who;
  timeView.regimes = await load("regimes", { employee: row.employee }) ?? [];
  timeView.edit = null;
  await showTimesheet();
}

async function saveRegime() {
  const e = timeView.edit, cycle = e.kind === "cycle";
  const regime = { since: e.since, kind: e.kind, hours: cycle ? [e.shift] : e.week, work: cycle ? e.work : 0, rest: cycle ? e.rest : 0, period: e.period };
  await load("regime_save", { employee: timeView.who.employee, was: e.was, regime });
  if (!$("error").textContent) await reloadRegimes();
}

async function deleteRegime(r) {
  if (!await ask(T("Вилучити запис, що діє з {}?", isoDay(r.since)))) return;
  await load("regime_delete", { employee: timeView.who.employee, since: r.since });
  if (!$("error").textContent) await reloadRegimes();
}

function timeButton(title, onclick, className) {
  const b = el("button", title, className);
  b.type = "button";
  b.onclick = onclick;
  return b;
}

function editLeave(old) {
  timeView.leave = { was: old?.since ?? "", since: old?.since ?? dateOf(1), till: old?.till ?? "", code: old?.code ?? "НА", basis: old?.basis ?? "" };
  renderTimesheet();
}

async function reloadLeaves() {
  timeView.leaves = await load("leaves", { employee: timeView.who.employee }) ?? [];
  timeView.leave = null;
  await showTimesheet();
}

async function saveLeave() {
  const { was, ...leave } = timeView.leave;
  await load("leave_save", { employee: timeView.who.employee, was, leave });
  if (!$("error").textContent) await reloadLeaves();
}

async function deleteLeave(l) {
  if (!await ask(T("Вилучити відсутність, що почалась {}?", isoDay(l.since)))) return;
  await load("leave_delete", { employee: timeView.who.employee, since: l.since });
  if (!$("error").textContent) await reloadLeaves();
}

function leaveBlock() {
  const box = el("fieldset");
  box.append(el("legend", T("Тривала відсутність: {}", timeView.who.name)));
  const title = code => `${code} ${TR(timeView.data.codes.find(c => c.code === code)?.title ?? "")}`;
  if (timeView.leaves.length) {
    box.append(grid(["", T("З"), T("По"), T("Вид"), T("Підстава")], timeView.leaves.map(l => {
      const buttons = el("span", undefined, "row-actions");
      // відсутність за наказом правиться в самому наказі
      if (!l.order) buttons.append(timeButton(T("Змінити"), () => editLeave(l)), timeButton(T("Вилучити"), () => deleteLeave(l)));
      return [buttons, isoDay(l.since), l.till ? isoDay(l.till) : T("без строку"), title(l.code), l.basis];
    })));
  }
  const e = timeView.leave;
  const actions = el("div", undefined, "side");
  if (e) {
    // відсутністю може бути відрядження чи неявка, але не робота
    const kinds = timeView.data.codes.filter(c => c.code === "ВД" || !c.timed);
    const line = el("div", undefined, "form-head");
    line.append(
      field(T("З"), input(e.since, v => e.since = v, "date")),
      field(T("По (порожньо — без строку)"), input(e.till, v => e.till = v, "date")),
      field(T("Вид"), select(kinds.map(c => [c.code, `${c.code} (${c.number}) ${TR(c.title)}`]), e.code, v => e.code = v)),
      field(T("Підстава"), input(e.basis, v => e.basis = v)));
    box.append(line);
    actions.append(timeButton(T("Записати"), saveLeave, "primary"), timeButton(T("Скасувати"), () => { timeView.leave = null; $("error").textContent = ""; renderTimesheet(); }));
  } else {
    actions.append(timeButton(T("+ Відсутність"), () => editLeave(null), "primary"));
  }
  box.append(actions);
  return box;
}

function regimeBlock() {
  const box = el("fieldset");
  box.append(el("legend", T("Режим роботи: {}", timeView.who.name)));
  if (!timeView.regimes.length) box.append(el("p", T("Записів немає: діє п’ятиденний тиждень по 8 годин."), "hint"));
  else {
    box.append(grid(["", T("Діє з"), T("Режим")], timeView.regimes.map(r => {
      const buttons = el("span", undefined, "row-actions");
      buttons.append(timeButton(T("Змінити"), () => editRegime(r)), timeButton(T("Вилучити"), () => deleteRegime(r)));
      return [buttons, isoDay(r.since), regimeTitle(r)];
    })));
  }
  const e = timeView.edit;
  if (e) {
    const line = el("div", undefined, "form-head");
    line.append(
      field(T("Діє з"), input(e.since, v => e.since = v, "date")),
      field(T("Вид режиму"), select([["week", T("за днями тижня")], ["cycle", T("змінний (цикл)")]], e.kind, v => { e.kind = v; renderTimesheet(); })),
      field(T("Обліковий період, міс. (0 — звичайний облік)"), cell(T("Обліковий період, міс. (0 — звичайний облік)"), e.period, v => e.period = whole(v), "text", "small")));
    if (e.kind === "week") {
      line.append(...WEEKDAYS.map((d, i) => field(T(d), cell(T(d), e.week[i], v => e.week[i] = v, "text", "small"))));
    } else {
      line.append(
        field(T("Днів роботи"), cell(T("Днів роботи"), e.work, v => e.work = whole(v), "text", "small")),
        field(T("Днів відпочинку"), cell(T("Днів відпочинку"), e.rest, v => e.rest = whole(v), "text", "small")),
        field(T("Годин у зміні"), cell(T("Годин у зміні"), e.shift, v => e.shift = v, "text", "small")));
      box.append(el("p", T("Цикл відлічується від дати «Діє з»; свята зміни не скасовують."), "hint"));
    }
    box.append(line);
  }
  const actions = el("div", undefined, "side");
  if (e) actions.append(timeButton(T("Записати"), saveRegime, "primary"), timeButton(T("Скасувати"), () => { timeView.edit = null; $("error").textContent = ""; renderTimesheet(); }));
  else actions.append(timeButton(T("+ Нова зміна"), () => editRegime(null), "primary"), timeButton(T("Заповнити з графіка"), () => fillTimesheet(timeView.who.employee)), timeButton(T("Закрити"), () => chooseEmployee(null)));
  box.append(actions);
  return box;
}

function dayButton(row, cellData, day) {
  const c = cellData;
  const extra = [c.night && T("нічні {}", c.night), c.evening && T("вечірні {}", c.evening), c.overtime && T("надурочні {}", c.overtime), c.planned && T("з графіка"), c.period && T("тривала відсутність")].filter(Boolean);
  const b = timeButton(c.code ? [c.code, c.hours].filter(Boolean).join(" ") : c.out ? "" : "·", () => markDay(row, day), "day");
  b.disabled = c.out;
  if (c.checks.length) {
    b.textContent = "⚠ " + b.textContent;
    extra.push(...c.checks.map(TR));
  }
  b.classList.toggle("planned", c.planned);
  b.classList.toggle("period", c.period);
  b.classList.toggle("off", !c.plan);
  b.classList.toggle("missing", !c.code && !!c.plan);
  b.title = [`${row.name}, ${isoDay(dateOf(day))}`, c.plan ? T("за графіком {} год", c.plan) : T("вихідний за графіком"), ...extra].join("; ");
  b.setAttribute("aria-label", `${b.title}: ${c.code}`);
  return b;
}

function timeChecks(rows) {
  const box = el("details");
  const list = el("ul");
  let count = 0;
  for (const row of rows) {
    const byReason = new Map();
    row.days.forEach((day, index) => {
      if (day.checks.length) count++;
      for (const key of day.checks) {
        if (!byReason.has(key)) byReason.set(key, []);
        byReason.get(key).push(index + 1);
      }
    });
    for (const [reason, dates] of byReason) {
      const item = el("li");
      item.append(timeButton(row.name, () => chooseEmployee(row), "value"),
        document.createTextNode(" · " + TR(reason) + " · " + dates.join(", ")));
      list.append(item);
    }
  }
  if (!count) return el("p", T("Зауважень до відміток немає."), "hint");
  box.append(el("summary", T("До нарахування перевірте дні з позначкою ⚠ ({})", count)), list);
  return box;
}

function renderTimesheet() {
  const data = timeView.data;
  if (!data) return;
  const body = $("time-body");
  const scroll = [body.scrollTop, body.querySelector(".grid-box")?.scrollLeft ?? 0];
  const brush = timeView.brush;
  const code = select(
    [...data.codes.map(c => [c.code, `${c.code} (${c.number}) ${TR(c.title)}`]), ["", T("стерти відмітку")]],
    brush.code, v => { brush.code = v; renderTimesheet(); });
  const timed = data.codes.find(c => c.code === brush.code)?.timed;
  const tools = el("div", undefined, "form-head");
  tools.append(field(T("Відмітка"), code));
  if (timed) {
    for (const [key, title] of [["hours", T("Години")], ["night", T("Нічні")], ["evening", T("Вечірні")], ["overtime", T("Надурочні")]]) {
      const box = cell(title, brush[key], v => brush[key] = v, "text", "small");
      if (key === "hours") box.placeholder = T("графік");
      tools.append(field(title, box));
    }
  }
  const content = [tools, el("p", T("Виберіть відмітку й клацайте по днях. Клацніть прізвище, щоб задати відсутність або режим роботи. Крапка — день без відмітки."), "hint")];
  if (data.rows.length) content.push(timeChecks(data.rows));
  if (timeView.who) content.push(leaveBlock(), regimeBlock());

  if (!data.rows.length) content.push(el("p", T("У цьому місяці працівників у базі немає."), "hint"));
  else {
    const days = data.calendar.map((kind, i) => el("span", String(i + 1), kind));
    const table = grid(
      [T("Співробітник"), ...days.map(() => ""), T("Дні"), T("Години"), T("За графіком"), T("Без відмітки"), T("Неявки")],
      data.rows.map(row => {
        const name = timeButton(row.name, () => chooseEmployee(row), "value");
        name.title = [row.position, row.department, regimeTitle(row.regime), row.period_overtime ? T("надурочні за період: {} год", row.period_overtime) : ""].filter(Boolean).join("; ");
        return [
          name,
          ...row.days.map((c, i) => dayButton(row, c, i + 1)),
          String(row.worked_days + row.rest_days),
          row.worked_hours,
          `${row.plan_days} / ${row.plan_hours || 0}`,
          row.missing ? String(row.missing) : "",
          row.absences.map(a => `${a.group}: ${a.days}`).join("; "),
        ];
      }));
    const head = table.querySelector("thead tr").children;
    days.forEach((d, i) => head[i + 1].replaceChildren(d));
    table.classList.add("timesheet");
    content.push(table);
  }
  body.replaceChildren(...content);
  body.scrollTop = scroll[0];
  const box = body.querySelector(".timesheet");
  if (box) box.scrollLeft = scroll[1];
}

$("time-month").onchange = () => {
  if (!$("time-month").value) return;
  timeView.month = $("time-month").value;
  timeView.who = timeView.edit = timeView.leave = null;
  showTimesheet();
};
$("time-fill").onclick = () => fillTimesheet("");
for (const form of ["p5", "grid", "summary"]) $(`time-${form}`).onclick = () => openPrint(`ts:${timeView.month}`, form);
