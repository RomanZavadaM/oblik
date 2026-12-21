// «Військовий облік»: вікно лише показує перегляд і результат; розбір витягу,
// зіставлення з особами й запис профілю робить ядро.
const milView = { path: "", file: "", mode: "fill", preview: null, report: [], imports: [], profiles: [] };
const MIL_STATES = { match: "Знайдено", nobody: "Немає в базі", many: "Кілька збігів", conflict: "Суперечність", nokey: "Немає даних для зіставлення" };
const MIL_MODES = { fill: "Доповнити порожні поля", update: "Оновити з реєстру й доповнити" };

async function openMilitary() {
  tab("military");
  mark();
  Object.assign(milView, { path: "", file: "", preview: null, report: [] });
  await milRefresh();
}

async function milRefresh() {
  const imports = await load("military_imports", {});
  const profiles = await load("military_profiles", {});
  if (!imports || !profiles) return;
  milView.imports = imports;
  milView.profiles = profiles;
  renderMilitary();
}

async function milPick() {
  const path = await load("military_pick", { title: T("Витяг із Реєстру військовозобов’язаних"), filter: T("Книга Excel") });
  if (!path) return;
  milView.path = path;
  milView.file = path.split(/[\\/]/).pop();
  milView.report = [];
  milView.preview = await load("military_preview", { path });
  renderMilitary();
}

async function milApply() {
  const done = await load("military_import", { path: milView.path, mode: milView.mode });
  if (!done) return;
  milView.report = [T("Застосовано: рядків {}, знайдено {}, оновлено профілів {}, пропущено {}.", done.total, done.matched, done.updated, done.skipped.length),
    ...done.skipped.map(s => `${s.what} — ${TR(s.why)}`)];
  Object.assign(milView, { path: "", file: "", preview: null });
  await milRefresh();
}

// дати ядро тримає як РРРР-ММ-ДД, людині показуємо ДД.ММ.РРРР
function milValue(field, text) {
  return field.endsWith("_until") && text ? isoDay(text) : text;
}

// що витяг змінив би в профілі: нове значення або відмінне від наявного
function milChanges(row) {
  const lines = row.changes.filter(c => c.state !== "same").map(c => c.state === "add"
    ? `${TR(c.label)}: ${T("нове значення «{}»", milValue(c.field, c.new))}`
    : `${TR(c.label)}: ${T("було «{}», стане «{}»", milValue(c.field, c.old), milValue(c.field, c.new))}`);
  return lines.length ? lines.join("; ") : row.state === "match" ? T("Нічого не змінюється.") : "";
}

function milStamp(text) {
  return text ? isoDay(text.slice(0, 10)) + text.slice(10) : "";
}

function renderMilitary() {
  const mode = el("select");
  mode.setAttribute("aria-label", T("Режим"));
  mode.append(...Object.entries(MIL_MODES).map(([key, title]) => new Option(T(title), key)));
  mode.value = milView.mode;
  mode.onchange = () => { milView.mode = mode.value; };
  const apply = timeButton(T("Застосувати"), milApply, "primary");
  apply.disabled = !milView.preview || milView.preview.matched === 0;
  const bar = el("div", undefined, "bar");
  bar.append(timeButton(T("Вибрати файл витягу…"), milPick, "primary"), mode, apply);

  const body = [bar, el("p", T("Програма лише звіряє витяг із базою: нових осіб не створює, порожні значення нічого не стирають, паспортні дані й адреси не зберігаються. У режимі «Доповнити» відмінні значення лишаються без змін."), "hint")];
  body.push(...milView.report.map(line => el("p", line, "hint")));
  const preview = milView.preview;
  if (preview) {
    body.push(el("p", T("Файл: {}", milView.file), "hint"));
    body.push(el("p", T("Рядків: {}, знайдено в базі: {}, пропущено: {}.", preview.rows.length, preview.matched, preview.skipped), "hint"));
    body.push(grid([T("Рядок"), T("Ім’я"), T("РНОКПП"), T("Стан"), T("Зміни")], preview.rows.map(r => [
      String(r.row), r.name, r.rnokpp,
      T(MIL_STATES[r.state] ?? r.state) + (r.note ? `: ${TR(r.note)}` : ""), milChanges(r)])));
  }
  body.push(el("h3", T("Профілі")));
  body.push(milView.profiles.length
    ? grid([T("Особа"), T("Профіль"), T("Перевірено"), T("Джерело")], milView.profiles.map(p => [
      p.name, p.fields.map(f => `${TR(f.label)}: ${milValue(f.field, f.new)}`).join("; "), milStamp(p.checked), p.source.slice(p.source.indexOf(":") + 1)]))
    : el("p", T("Профілів ще немає."), "hint"));
  body.push(el("h3", T("Журнал імпортів")));
  body.push(milView.imports.length
    ? grid([T("Дата"), T("Файл"), T("Режим"), T("Рядків"), T("Знайдено"), T("Оновлено"), T("Пропущено"), T("Контрольна сума")], milView.imports.map(i => [
      milStamp(i.imported), i.file, T(MIL_MODES[i.mode] ?? i.mode), String(i.total), String(i.matched), String(i.updated), String(i.skipped), i.sha256.slice(0, 12)]))
    : el("p", T("Імпортів ще не було."), "hint"));
  $("military-body").replaceChildren(...body);
}
