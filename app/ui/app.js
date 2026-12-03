const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
const $ = id => document.getElementById(id);
let bases = [], selected = null, busy = false;

function say(text, isError) {
  $("message").textContent = text;
  $("message").className = isError ? "error" : "";
}

function render() {
  $("list").replaceChildren(...bases.map(b => {
    const li = document.createElement("li");
    li.textContent = b.name;
    li.setAttribute("role", "option");
    li.setAttribute("aria-selected", b.name === selected);
    li.onclick = () => { selected = b.name; render(); };
    li.ondblclick = () => { selected = b.name; $("open").click(); };
    return li;
  }));
  if (!bases.length) {
    const li = document.createElement("li");
    li.className = "empty";
    li.textContent = "Список порожній. Створіть базу або додайте наявну.";
    $("list").append(li);
  }
  const current = bases.find(b => b.name === selected);
  $("path").textContent = current ? current.path : "";
  for (const id of ["open", "rename", "backup", "remove"]) $(id).disabled = !current;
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
    catch (e) { say(String(e), true); }
    finally { busy = false; }
  };
}

async function withNewName(command) {
  const name = await ask("Назва бази", "");
  if (typeof name !== "string") return;
  if (await invoke(command, { name })) selected = name.trim();
}

action("create", () => withNewName("create_base"));
action("add", () => withNewName("add_existing"));
action("rename", async () => {
  const name = await ask("Нова назва", selected);
  if (typeof name !== "string") return;
  await invoke("rename_base", { old: selected, new: name });
  selected = name.trim();
});
action("remove", async () => {
  if (await ask(`Прибрати «${selected}» зі списку? Файл бази залишиться на диску.`))
    await invoke("remove_base", { name: selected });
});
action("backup", async () => {
  if (await invoke("backup_base", { name: selected })) say("Копію збережено.");
});
action("open", async () => {
  await invoke("open_base", { name: selected });
  $("title").textContent = selected;
  $("launcher").hidden = true;
  $("work").hidden = false;
});
$("close").onclick = () => { $("work").hidden = true; $("launcher").hidden = false; };

$("list").onkeydown = e => {
  const i = bases.findIndex(b => b.name === selected);
  const step = { ArrowUp: -1, ArrowDown: 1 }[e.key];
  if (step && bases[i + step]) { e.preventDefault(); selected = bases[i + step].name; render(); }
  if (e.key === "Enter" && selected) $("open").click();
};

refresh().catch(e => say(String(e), true));
