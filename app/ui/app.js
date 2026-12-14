const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
const $ = id => document.getElementById(id);
let bases = [], selected = null, busy = false;

function say(text, isError) {
  $("report").hidden = true;
  $("message").textContent = text;
  $("message").className = isError ? "error" : "";
}

function render() {
  $("list").replaceChildren(...bases.map(b => {
    const li = document.createElement("li");
    li.textContent = b.name;
    li.setAttribute("role", "option");
    li.setAttribute("aria-selected", b.name === selected);
    li.onclick = () => { if (busy) return; selected = b.name; render(); };
    li.ondblclick = () => { if (busy) return; selected = b.name; $("open").click(); };
    return li;
  }));
  if (!bases.length) {
    const li = document.createElement("li");
    li.className = "empty";
    li.textContent = T("Список порожній. Створіть базу або додайте наявну.");
    $("list").append(li);
  }
  const current = bases.find(b => b.name === selected);
  $("path").textContent = current ? current.path : "";
  for (const id of ["open", "rename", "backup", "transfer", "post1c", "unpost1c", "remove"]) $(id).disabled = !current;
}

async function refresh() {
  bases = await invoke("list");
  if (!bases.some(b => b.name === selected)) selected = bases[0]?.name ?? null;
  render();
}

function ask(question, value = null) {
  const d = $("ask"), input = $("answer");
  $("question").textContent = question;
  input.hidden = value === null;
  input.value = value ?? "";
  d.returnValue = "";
  d.showModal();
  return new Promise(done => d.addEventListener("close",
    () => done(d.returnValue === "ok" ? input.value || true : null), { once: true }));
}

// одна дія за раз; помилки показуються в нижньому рядку
function action(id, run) {
  $(id).onclick = async () => {
    if (busy) return;
    busy = true;
    say("");
    try { await run(); await refresh(); }
    catch (e) { say(TR(String(e)), true); }
    finally { busy = false; }
  };
}

async function withNewName(command, title) {
  const name = await ask(T("Назва бази"), "");
  if (typeof name !== "string") return;
  if (await invoke(command, { name, title, filter: T("База обліку") })) selected = name.trim();
}

action("create", () => withNewName("create_base", T("Де зберегти нову базу")));
action("add", () => withNewName("add_existing", T("Виберіть файл бази")));
action("import", async () => {
  const name = await ask(T("Назва нової бази (підприємство)"), "");
  if (typeof name !== "string") return;
  const stop = await window.__TAURI__.event.listen("import", ({ payload: p }) => {
    const of = p.total ? T(" — таблиця {} з {}", p.done, p.total) : "";
    say(T("{}{}, рядків {}", TR(p.stage), of, p.rows.toLocaleString(lang)));
  });
  document.body.classList.add("busy");
  try {
    say(T("Виберіть файл вивантаження…"));
    const done = await invoke("import_base", {
      name,
      sourceTitle: T("Дані 1С: вивантаження .dt або файл бази 1Cv8.1CD"),
      sourceFilter: T("Дані 1С"),
      targetTitle: T("Де зберегти нову базу"),
      filter: T("База обліку"),
    });
    say(done ? T("Завантажено: таблиць {}, рядків {}, проводок {}.", done.tables, done.rows.toLocaleString(lang), done.entries.toLocaleString(lang)) : "");
    if (done) selected = name.trim();
  } finally {
    stop();
    document.body.classList.remove("busy");
  }
});
action("rename", async () => {
  const name = await ask(T("Нова назва"), selected);
  if (typeof name !== "string") return;
  await invoke("rename_base", { old: selected, new: name });
  selected = name.trim();
});
action("remove", async () => {
  if (await ask(T("Прибрати «{}» зі списку? Файл бази залишиться на диску.", selected)))
    await invoke("remove_base", { name: selected });
});
// у щойно завантажену з 1С базу — власні накази, табель, документи й налаштування старої
action("transfer", async () => {
  if (!await ask(T("Перенести в базу «{}» власні дані з іншої бази цього підприємства? Виберіть її файл.", selected))) return;
  document.body.classList.add("busy");
  try {
    say(T("Переношу дані…"));
    const done = await invoke("transfer_own", { name: selected, title: T("Стара база з вашими даними"), filter: T("База обліку") });
    if (!done) return say("");
    const moved = done.done.map(([what, n]) => `${TR(what)}: ${n}`).join(", ");
    say(moved ? T("Перенесено — {}.", moved) : T("Власних даних у тій базі немає."));
    const lines = done.skipped.map(s => `${s.what} — ${TR(s.why)}`);
    lines.unshift(...(lines.length ? [T("Не перенесено, перевірте:")] : []));
    lines.push(T("Копія бази до перенесення: {}", done.backup));
    $("report").replaceChildren(...lines.map(line => el("li", line)));
    $("report").hidden = false;
  } finally {
    document.body.classList.remove("busy");
  }
});
// введені тут документи — у КОПІЮ файлової бази 1С: записати й провести або скасувати
function selectFor1c(rows) {
  const dialog = $("export-documents");
  const choices = rows.map(([id, name]) => {
    const label = document.createElement("label");
    const box = document.createElement("input");
    box.type = "checkbox";
    box.value = id;
    label.append(box, " ", name);
    return { box, label };
  });
  const list = $("export-list");
  list.replaceChildren(...choices.map(row => row.label));
  const update = () => {
    const count = choices.filter(row => row.box.checked).length;
    $("export-count").textContent = count + " / " + rows.length;
    $("export-ok").disabled = !count;
  };
  list.onchange = () => {
    $("export-all").checked = choices.every(row => row.box.checked);
    update();
  };
  $("export-all").onchange = e => {
    for (const { box } of choices) box.checked = e.target.checked;
    update();
  };
  $("export-all").checked = false;
  dialog.returnValue = "";
  update();
  dialog.showModal();
  return new Promise(resolve => dialog.addEventListener("close", () => {
    const ids = choices.filter(row => row.box.checked).map(row => row.box.value);
    list.replaceChildren();
    list.onchange = $("export-all").onchange = null;
    resolve(dialog.returnValue === "ok" ? ids : []);
  }, { once: true }));
}

function exportSummary(undo, completed, total) {
  const skipped = total - completed;
  const message = undo
    ? T("Скасовано проведень: {}. Пропущено: {}.", completed, skipped)
    : T("Проведено: {}. Пропущено: {}.", completed, skipped);
  return [message, skipped > 0];
}

async function toOneC(undo) {
  const rows = await invoke("one_c_choices", { name: selected });
  if (!rows.length) return say(T("Немає сумісних документів для 1С."));
  const ids = await selectFor1c(rows);
  if (!ids.length) return;
  const question = undo
    ? T("Скасувати в копії бази 1С проведення документів, введених у базі «{}»? 1С має бути закрита.", selected)
    : T("Записати й провести в копії бази 1С документи, введені в базі «{}»? Вибирайте лише копію, 1С має бути закрита.", selected);
  const notice = T("Перед зміною поруч із файлом буде створено повну резервну копію. Зберігаються дві останні копії.");
  const chosen = new Set(ids);
  const names = rows.filter(([id]) => chosen.has(id)).slice(0, 5).map(([, label]) => label);
  if (ids.length > names.length) names.push("…");
  const summary = T("Лише вибрані документи") + " (" + ids.length + " / " + rows.length + ")";
  if (!await ask([question, summary, ...names, "", notice].join("\n"))) return;
  document.body.classList.add("busy");
  try {
    say(T("Записую в базу 1С…"));
    const done = await invoke("to_1c", { name: selected, title: T("Виберіть копію файла 1Cv8.1CD"), filter: T("Файл бази 1С"), undo, ids });
    if (!done) return say("");
    const [backup, lines, completed] = done;
    if (!backup) return say(T("У цій базі немає введених тут документів."));
    say(...exportSummary(undo, completed, ids.length));
    const shown = lines.map(([what, result]) => `${what} — ${TR(result)}`);
    shown.push(T("Копія файла 1С до запису: {}", backup));
    $("report").replaceChildren(...shown.map(line => el("li", line)));
    $("report").hidden = false;
    $("report").scrollIntoView({ block: "end" });
  } finally {
    document.body.classList.remove("busy");
  }
}
action("post1c", () => toOneC(false));
action("unpost1c", () => toOneC(true));
action("backup", async () => {
  const args = { name: selected, title: T("Куди зберегти копію"), file: T("{} копія", selected) };
  if (await invoke("backup_base", args)) say(T("Копію збережено."));
});
action("open", async () => {
  await invoke("open_base", { name: selected });
  await openWork(selected);
});

$("list").onkeydown = e => {
  const i = bases.findIndex(b => b.name === selected);
  const step = { ArrowUp: -1, ArrowDown: 1 }[e.key];
  if (step && bases[i + step]) { e.preventDefault(); selected = bases[i + step].name; render(); }
  if (e.key === "Enter" && selected) $("open").click();
};

$("language").append(...LANGS.map(([code, own]) => new Option(own, code)));
$("language").value = lang;
$("language").onchange = () => {
  setLanguage($("language").value);
  showLanguage();
  say("");
  render();
};

function showLanguage() {
  translatePage();
  invoke("set_title", { title: T("Запуск обліку") }).catch(() => {});
}

showLanguage();
refresh().catch(e => say(TR(String(e)), true));
