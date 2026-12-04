// «Облікова політика»: значення з датою дії. Вікно лише показує ряд і передає зміну ядру.
const policyView = { section: null, series: "", data: null, edit: null };

const isoDay = date => date ? date.split("-").reverse().join(".") : "";
const flagText = value => value === "так" || value === "ні" ? T(value) : value;

async function openPolicy() {
  const sections = await load("policy_sections", {});
  if (!sections) return;
  tab("policy");
  mark();
  if (!sections.some(s => s.key === policyView.section)) policyView.section = sections[0]?.key ?? null;
  $("policy-sections").replaceChildren(...sections.map(s => {
    const li = el("li", TR(s.title));
    li.dataset.key = s.key;
    li.setAttribute("role", "option");
    li.onclick = () => { policyView.section = s.key; policyView.series = ""; showPolicy(); };
    return li;
  }));
  await showPolicy();
}

async function showPolicy() {
  for (const li of $("policy-sections").children) li.setAttribute("aria-selected", li.dataset.key === policyView.section);
  policyView.edit = null;
  if (!policyView.section) return;
  const section = policyView.section;
  const data = await load("policy", { section, series: policyView.series });
  if (!data || section !== policyView.section) return;
  policyView.data = data;
  policyView.series = data.selected;
  renderPolicy();
}

function policyControl(f, value, set) {
  if (f.kind === "flag") {
    const box = el("input");
    box.type = "checkbox";
    box.checked = value === "1";
    box.onchange = () => set(box.checked ? "1" : "");
    return box;
  }
  if (f.kind === "ref" && f.catalog) {
    const titles = policyView.edit.titles;
    const b = el("button", titles[value] || "—", "value");
    b.type = "button";
    b.onclick = async () => {
      const picked = await pickValue(TR(f.title), f.catalog, "");
      if (!picked) return;
      titles[picked.value] = picked.title;
      set(picked.value);
      b.textContent = picked.title || "—";
    };
    return b;
  }
  if (f.kind === "ref") return select([["", "—"], ...f.choices.map(c => [c.value, c.title])], value, set);
  return input(value, set, f.kind === "date" ? "date" : "text");
}

// row — запис, який правиться; null — новий, заповнений останніми значеннями
function editPolicy(row) {
  const data = policyView.data;
  const from = row ?? data.rows[0];
  const titles = {};
  data.fields.forEach((f, i) => { if (f.kind === "ref" && from?.values[i]) titles[from.values[i]] = from.shown[i]; });
  policyView.edit = {
    was: row?.since ?? "",
    since: row?.since ?? "",
    values: data.fields.map((_, i) => from?.values[i] ?? ""),
    titles,
  };
  renderPolicy();
}

async function savePolicy() {
  const e = policyView.edit, data = policyView.data;
  if (!e.since) { $("error").textContent = T("Вкажіть, з якої дати діє запис."); return; }
  const change = { section: data.key, series: data.selected, was: e.was, since: e.since, values: e.values };
  if (await load("policy_save", { change }) === null && $("error").textContent) return;
  await showPolicy();
}

async function deletePolicy(row) {
  if (!await ask(T("Вилучити запис, що діє з {}?", isoDay(row.since)))) return;
  const data = policyView.data;
  await load("policy_delete", { section: data.key, series: data.selected, since: row.since });
  if (!$("error").textContent) await showPolicy();
}

function renderPolicy() {
  const data = policyView.data;
  $("policy-title").textContent = TR(data.title);
  const series = $("policy-series");
  series.hidden = !data.series.length;
  series.replaceChildren(...data.series.map(s => new Option(s.title || "—", s.value)));
  series.value = data.selected;
  series.onchange = () => { policyView.series = series.value; showPolicy(); };
  // воєнний стан — один проміжок: його правлять, а не додають
  $("policy-new").hidden = data.key === "martial" && data.rows.length > 0;
  $("policy-new").onclick = () => editPolicy(null);

  const body = [el("p", T("Кожен запис діє з указаної дати до наступного. На документ діє те, що чинне на його дату; пізніші зміни старих документів не чіпають."), "hint")];
  if (data.key === "vat") body.push(el("p", T("Типові ставки ПДВ узято з Податкового кодексу: звірте їх."), "hint"));

  const e = policyView.edit;
  if (e) {
    const box = el("fieldset");
    box.append(el("legend", e.was ? T("Зміна запису") : T("Новий запис")));
    const line = el("div", undefined, "form-head");
    line.append(field(T("Діє з"), input(e.since, v => e.since = v, "date")),
      ...data.fields.map((f, i) => field(TR(f.title), policyControl(f, e.values[i], v => e.values[i] = v))));
    const save = el("button", T("Записати"), "primary");
    save.type = "button";
    save.onclick = savePolicy;
    const cancel = el("button", T("Скасувати"));
    cancel.type = "button";
    cancel.onclick = () => { policyView.edit = null; $("error").textContent = ""; renderPolicy(); };
    const actions = el("div", undefined, "side");
    actions.append(save, cancel);
    box.append(line, actions);
    body.push(box);
  }

  if (!data.rows.length) {
    body.push(el("p", T("Записів ще немає."), "hint"));
  } else {
    const source = data.key === "vat" ? T("типово") : T("з довідника 1С");
    body.push(grid(
      ["", T("Діє з"), T("Діє по"), ...data.fields.map(f => TR(f.title))],
      data.rows.map(row => {
        const buttons = el("span", undefined, "row-actions");
        if (row.since) {
          const change = el("button", T("Змінити"));
          change.type = "button";
          change.onclick = () => editPolicy(row);
          const remove = el("button", T("Вилучити"));
          remove.type = "button";
          remove.onclick = () => deletePolicy(row);
          buttons.append(change, remove);
        }
        return [
          buttons,
          row.since ? isoDay(row.since) : source,
          row.till ? isoDay(row.till) : T("донині"),
          ...row.shown.map((v, i) => data.fields[i].kind === "flag" ? flagText(v) : v),
        ];
      })));
  }
  if (data.key === "org") body.push(logoBlock());
  $("policy-body").replaceChildren(...body);
}

// логотип один на підприємство й без дати: це оформлення, а не облікова величина
function logoBlock() {
  const box = el("fieldset", undefined, "logo-box");
  box.append(el("legend", T("Логотип для друкованих форм")));
  const picture = el("img");
  picture.alt = "";
  picture.hidden = true;
  const file = el("input");
  file.type = "file";
  file.accept = "image/png,image/jpeg";
  const remove = timeButton(T("Прибрати логотип"), () => save(""));
  remove.hidden = true;
  const show = data => {
    picture.hidden = remove.hidden = !data;
    if (data) picture.src = data;
  };
  async function save(data) {
    await load("logo_set", { data });
    if (!$("error").textContent) show(data);
  }
  file.onchange = () => {
    const picked = file.files[0];
    if (!picked) return;
    const reader = new FileReader();
    reader.onload = () => save(reader.result);
    reader.readAsDataURL(picked);
  };
  box.append(picture, file, remove, el("p", T("PNG або JPEG до 500 КБ. Друкується на наказах, рахунках, актах, накладних, акті звірки та розрахунковому листку."), "hint"));
  load("logo", {}).then(data => show(data || ""));
  return box;
}

// ставки та межі, чинні на дату документа, з періодом дії кожної
function appliedBlock(date) {
  const box = el("details");
  box.append(el("summary", T("Чинне на {}: ставки та межі з облікової політики", isoDay(date))));
  const content = el("div");
  box.append(content);
  box.ontoggle = async () => {
    if (!box.open || content.firstChild) return;
    const found = await load("policy_applied", { date });
    if (!found || content.firstChild) return;
    content.append(grid(
      [T("Показник"), T("Вид"), T("Значення"), T("Діє з"), T("Діє по")],
      found.map(a => [TR(a.title), a.series, a.value, isoDay(a.since), a.till ? isoDay(a.till) : T("донині")])));
  };
  return box;
}

// останній день місяця «РРРР-ММ»: на нього беруться ставки нарахування
function monthEnd(month) {
  const [y, m] = month.split("-").map(Number);
  return y && m ? `${month}-${String(new Date(y, m, 0).getDate()).padStart(2, "0")}` : "";
}
