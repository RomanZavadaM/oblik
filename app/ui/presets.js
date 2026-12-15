// Налаштування зберігаються в поточному файлі. Результати завжди читаємо заново.
function invalidPreset() {
  $("error").textContent = T("Перевірте налаштування звіту.");
}

async function renderPresets(box) {
  box.id = "report-presets";
  const request = box.request = {};
  const list = await load("report_presets", {});
  if (!list || request !== box.request) return;
  const entries = list.map(([name, raw]) => {
    let data;
    try { data = JSON.parse(raw); } catch { data = null; }
    return { name, raw, data };
  });
  entries.sort((a,b) => Number(!!b.data?.star) - Number(!!a.data?.star) || a.name.localeCompare(b.name, lang));
  box.replaceChildren();
  if (!entries.length) box.append(el("small", T("Поки немає звітів"), "hint"));
  for (const { name, raw, data } of entries) {
    const line = el("div", undefined, "preset-item");
    const open = el("button", name), star = el("button", data?.star ? "★" : "☆");
    const remove = el("button", "×");
    star.title = T("Вибрані та власні звіти");
    star.setAttribute("aria-pressed", String(!!data?.star));
    remove.title = T("Вилучити");
    open.onclick = async () => {
      try {
        if (data?.source === "account") await openBuilder(data);
        else if (data?.source === "register") await openRegisters(data);
        else invalidPreset();
      } catch { invalidPreset(); }
    };
    const update = async value => {
      if (!box.isConnected) return;
      if (await load("report_presets", { change: [name, raw, value] })) await renderPresets(box);
    };
    star.onclick = () => data && update(JSON.stringify({ ...data, star: !data.star }));
    remove.onclick = async () => {
      if (await ask(T("Вилучити варіант «{}»?", name))) await update(null);
    };
    line.append(star, open, remove);
    box.append(line);
  }
}

async function savePreset(data, status) {
  const session = view.session;
  const answer = await ask(T("Назва"), "");
  if (!answer || session !== view.session) return;
  const name = typeof answer === "string" ? answer.trim() : "";
  if (!name || [...name].length > 100) {
    $("error").textContent = T("Вкажіть назву до 100 символів.");
    return;
  }
  const list = await load("report_presets", {});
  if (!list) return;
  const old = list.find(([label]) => label === name)?.[1] ?? null;
  if (old !== null) {
    if (!await ask(T("Замінити варіант «{}»?", name)) || session !== view.session) return;
    try { data.star = !!JSON.parse(old)?.star; } catch { data.star = false; }
  }
  if (!await load("report_presets", { change: [name, old, JSON.stringify(data)] })) return;
  $(status).textContent = T("Варіант збережено.");
  const box = $("report-presets");
  if (box) await renderPresets(box);
}

$("br-save").onclick = () => {
  const s = reportState;
  if (!s || $("br-run").disabled || !$("br-form").reportValidity()) return invalidPreset();
  savePreset({
    source: "account", from: $("br-from").value, to: $("br-to").value,
    account: $("br-account").value, extra: [...s.extra.keys()], kind: $("br-kind").value,
    pairs: $("br-pairs").checked, find: $("br-find").value, month: $("br-month").checked, sort: $("br-sort").value,
    direction: s.direction, columns: s.columns.filter((_,i) => $("br-cols").children[i].firstChild.checked).map(c => c[0])
  }, "br-status");
};

async function restoreAccount(data, s) {
  // Відсутній рахунок не можна непомітно замінити першим у списку.
  const picker = $("br-account");
  const choices = new Map([...picker.options].map(o => [o.value, o.text]));
  picker.value = "";
  if (!Array.isArray(data.extra) || !Array.isArray(data.columns) ||
      ![data.account, ...data.extra].every(id => choices.has(id))) return invalidPreset();
  picker.value = data.account;
  s.extra = new Map(data.extra.map(id => [id, choices.get(id)]));
  await reportKinds();
  if (s !== reportState || view.current !== "builder") return;
  $("br-kind").value = data.kind;
  $("br-sort").value = data.sort;
  if ($("br-kind").value !== data.kind || $("br-sort").value !== data.sort) return invalidPreset();
  $("br-find").value = data.find;
  $("br-month").checked = data.month;
  s.direction = data.direction === -1 ? -1 : 1;
  $("br-direction").textContent = s.direction > 0 ? "↑" : "↓";
  s.columns.forEach(([key], i) => { $("br-cols").children[i].firstChild.checked = data.columns.includes(key); });
  $("br-form").requestSubmit();
}

$("register-save").onclick = () => {
  if (view.menuKey !== "registers" || !view.schema) return;
  savePreset({
    source: "register", name: view.source.name, kind: view.source.kind, schema: view.schema,
    filter: view.filter, by: view.by, groupLabel: view.filter.group ? $("group-off").textContent : ""
  }, "register-saved");
};

async function restoreRegister(data, source) {
  selectTable(source, true);
  const filter = view.filter = { ...data.filter, journal: false };
  $("search").value = filter.search;
  $("data-from").value = filter.from;
  $("data-to").value = filter.to;
  $("group-off").hidden = !filter.group;
  $("group-off").textContent = data.groupLabel;
  await showRows(0);
  if (view.filter !== filter || !data.by) return;
  $("group").value = data.by;
  if ($("group").value !== data.by) return invalidPreset();
  view.by = data.by;
  await showGroups();
}
