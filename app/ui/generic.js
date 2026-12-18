// «Усі документи»: форма введення будь-якого виду за описом із конфігурації бази.
// Вікно лише збирає введене; перевіряє й зберігає ядро. Це чернетки: в облік вони не потрапляють.
const generic = { specs: [], spec: null, entry: null, id: "", drafts: [], titles: {} };

async function openGeneric() {
  const specs = await load("generic_specs", {});
  if (!specs) return;
  tab("generic");
  mark();
  // невикористовувані види — в кінці списку
  generic.specs = [...specs.filter(s => !s.title.startsWith("(")), ...specs.filter(s => s.title.startsWith("("))];
  $("generic-kinds").replaceChildren(...generic.specs.map(s => {
    const li = el("li", s.title);
    li.dataset.key = s.name;
    li.setAttribute("role", "option");
    li.onclick = () => pickGenericKind(s.name);
    return li;
  }));
  if (!specs.length) {
    $("generic-title").textContent = "";
    $("generic-body").replaceChildren(el("p", T("Описів видів документів у цій базі немає. Імпортуйте базу з 1С заново."), "empty"));
    return;
  }
  const keep = generic.spec && specs.some(s => s.name === generic.spec.name);
  await pickGenericKind(keep ? generic.spec.name : generic.specs[0].name);
}

async function pickGenericKind(name) {
  generic.spec = generic.specs.find(s => s.name === name) ?? null;
  if (!generic.spec) return;
  for (const li of $("generic-kinds").children) li.setAttribute("aria-selected", li.dataset.key === name);
  generic.id = "";
  generic.entry = genericBlank(generic.spec);
  generic.titles = {};
  await refreshGenericDrafts();
  renderGeneric();
}

function genericBlank(spec) {
  const fields = {};
  for (const f of spec.fields) fields[f.name] = null;
  const parts = {};
  for (const p of spec.parts) parts[p.name] = [];
  return { fields, parts };
}

async function refreshGenericDrafts() {
  generic.drafts = await load("generic_list", { kind: generic.spec.name }) ?? [];
}

async function openGenericDraft(id) {
  if (!id) {
    generic.id = "";
    generic.entry = genericBlank(generic.spec);
    generic.titles = {};
    return renderGeneric();
  }
  const draft = await load("generic_load", { id });
  if (!draft) return;
  generic.id = id;
  generic.entry = draft.entry;
  generic.titles = {};
  renderGeneric();
}

// control — елемент для поля f; get/set читають і пишуть значення в record
function genericControl(f, record) {
  const get = () => record[f.name];
  const set = v => { record[f.name] = v === "" ? null : v; };
  switch (f.type) {
    case "bool": {
      const box = el("input");
      box.type = "checkbox";
      box.checked = get() === true;
      box.onchange = () => { record[f.name] = box.checked; };
      return box;
    }
    case "date":
      return input(get() ?? "", set, "date");
    case "ref":
      return genericRef(f.title, [f.target], record, f.name, false);
    case "composite": {
      // посилання, чий об'єкт не вдалося назвати, вводяться текстом
      const targets = f.options.filter(o => o.type === "ref" && !/^[0-9a-f]{8}-/.test(o.target)).map(o => o.target);
      if (targets.length) return genericRef(f.title, targets, record, f.name, true);
      return input(get() ?? "", set);
    }
    default:
      return input(get() ?? "", set);
  }
}

// посилання: вибір зі списку довідника або ідентифікатор, введений текстом
function genericRef(title, targets, record, key, composite) {
  const box = el("span", undefined, "generic-ref");
  const current = () => record[key];
  const idOf = () => (composite ? current()?.id : current()) ?? "";
  let target = composite ? (current()?.target ?? targets[0]) : targets[0];
  const store = id => {
    record[key] = id === "" ? null : composite ? { target, id } : id;
  };
  const shown = el("button", generic.titles[idOf()] || idOf() || "—", "value");
  shown.type = "button";
  shown.onclick = async () => {
    const picked = await pickValue(title, target, "");
    if (!picked) return;
    const id = picked.value.startsWith("b") ? picked.value.slice(1) : picked.value;
    generic.titles[id] = picked.title;
    store(id);
    shown.textContent = picked.title || id || "—";
    typed.value = id;
  };
  const typed = input(idOf(), id => { store(id.trim()); }, "text");
  typed.placeholder = T("Ідентифікатор");
  typed.className = "small-id";
  if (targets.length > 1) {
    const kinds = select(targets.map(t => [t, t]), target, v => { target = v; store(idOf()); });
    box.append(kinds);
  }
  box.append(shown, typed);
  return box;
}

function renderGeneric() {
  const spec = generic.spec, body = $("generic-body");
  $("generic-title").textContent = spec.title;
  $("generic-saved").textContent = "";
  const drafts = select(
    [["", T("— нова чернетка —")], ...generic.drafts.map(d => [d.id, d.saved])],
    generic.id, id => openGenericDraft(id));
  const remove = el("button", T("Вилучити чернетку"));
  remove.type = "button";
  remove.disabled = !generic.id;
  remove.onclick = async () => {
    if (!generic.id || await load("generic_delete", { id: generic.id }) === null) return;
    await pickGenericKind(spec.name);
  };
  const head = el("div", undefined, "bar");
  head.append(drafts, remove);
  const note = el("p", T("Чернетки не потрапляють в облік і у файл 1С, доки для цього виду немає правил проведення."), "hint");
  const fields = el("div", undefined, "generic-fields");
  for (const f of spec.fields) fields.append(field(f.title, genericControl(f, generic.entry.fields)));
  body.replaceChildren(head, note, fields, ...spec.parts.map(genericPart));
}

function genericPart(part) {
  const rows = generic.entry.parts[part.name];
  const wrap = el("div", undefined, "generic-part");
  wrap.append(el("strong", part.title));
  const table = el("table");
  const head = el("tr");
  head.append(...part.fields.map(f => el("th", f.title)), el("th"));
  table.append(head);
  rows.forEach((row, i) => {
    const tr = el("tr");
    for (const f of part.fields) {
      const td = el("td");
      td.append(genericControl(f, row));
      tr.append(td);
    }
    const del = el("button", "×");
    del.type = "button";
    del.onclick = () => { rows.splice(i, 1); renderGeneric(); };
    const last = el("td");
    last.append(del);
    tr.append(last);
    table.append(tr);
  });
  const add = el("button", T("+ Рядок"));
  add.type = "button";
  add.onclick = () => {
    const row = {};
    for (const f of part.fields) row[f.name] = null;
    rows.push(row);
    renderGeneric();
  };
  const scroll = el("div", undefined, "generic-scroll");
  scroll.append(table);
  wrap.append(scroll, add);
  return wrap;
}

async function saveGeneric() {
  if (!generic.spec) return;
  const id = await load("generic_save", { kind: generic.spec.name, entry: generic.entry, id: generic.id });
  if (id === null) return;
  generic.id = id;
  await refreshGenericDrafts();
  renderGeneric();
  $("generic-saved").textContent = T("Збережено");
}

$("generic-save").onclick = saveGeneric;
