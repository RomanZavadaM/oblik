// Мови інтерфейсу. Локалізація змінює лише показ: у базу й ядро йде український оригінал.
// Назви з конфігурації 1С і дані довідників показуються такими, як у базі.
const LANGS = [["uk", "Українська"], ["en", "English"], ["de", "Deutsch"], ["es", "Español"],
  ["fr", "Français"], ["ko", "한국어"], ["ja", "日本語"], ["zh-CN", "简体中文"]];
let lang = "uk";
try {
  const saved = localStorage.getItem("lang");
  if (LANGS.some(([code]) => code === saved)) lang = saved;
} catch { /* без сховища лишається українська */ }

const dictionary = new Map(STRINGS.map(row => [row[0], row]));

function setLanguage(code) {
  lang = code;
  try { localStorage.setItem("lang", code); } catch { /* вибір діє до закриття */ }
}

const translated = key => dictionary.get(key)?.[LANGS.findIndex(([code]) => code === lang)] ?? key;

// місця для значень: `{}` по черзі або `{0}`, `{1}`, якщо мова вимагає іншого порядку
function fill(text, args) {
  let next = 0;
  return text.replace(/\{(\d*)\}/g, (_, n) => String(args[n === "" ? next++ : Number(n)] ?? ""));
}

// рядок самого інтерфейсу
const T = (key, ...args) => fill(translated(key), args);

// шаблони для готових повідомлень ядра; довші (точніші) перевіряються першими
const literal = key => key.replace(/\{\}/g, "").length;
const templates = STRINGS.map(row => row[0])
  .filter(key => key.includes("{}") && literal(key) > 0)
  .sort((a, b) => literal(b) - literal(a))
  .map(key => [key, new RegExp(`^${key.split("{}")
    .map(part => part.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("(.*?)")}$`, "s")]);

// повідомлення чи заголовок від ядра: перекладається цілим або за шаблоном
function TR(message) {
  if (lang === "uk") return message;
  if (dictionary.has(message)) return translated(message);
  for (const [key, pattern] of templates) {
    const found = message.match(pattern);
    if (found) return fill(translated(key), found.slice(1).map(TR));
  }
  return message;
}

// незмінні написи сторінки; оригінали запам'ятовуються до першої заміни
let fixed = null;

function translatePage() {
  if (!fixed) {
    fixed = [];
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const key = node.nodeValue.trim();
      if (dictionary.has(key)) {
        const [before, after] = node.nodeValue.split(key);
        fixed.push(() => node.nodeValue = before + translated(key) + after);
      }
    }
    for (const attribute of ["placeholder", "aria-label"]) {
      for (const element of document.querySelectorAll(`[${attribute}]`)) {
        const key = element.getAttribute(attribute);
        if (dictionary.has(key)) fixed.push(() => element.setAttribute(attribute, translated(key)));
      }
    }
  }
  fixed.forEach(apply => apply());
  document.documentElement.lang = lang;
}
