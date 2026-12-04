# oblik

🇺🇦 [Українська](README.md) · 🇬🇧 [English](docs/i18n/README.en.md) · 🇩🇪 [Deutsch](docs/i18n/README.de.md) · 🇪🇸 [Español](docs/i18n/README.es.md) · 🇫🇷 [Français](docs/i18n/README.fr.md) · 🇰🇷 [한국어](docs/i18n/README.ko.md) · 🇯🇵 [日本語](docs/i18n/README.ja.md) · 🇨🇳 [简体中文](docs/i18n/README.zh-CN.md)

Настільна бухгалтерія на Rust для Windows і macOS. Без сервера, кожне підприємство — окремий файл.

**[⬇ Завантажити](https://github.com/RomanZavadaM/oblik/releases/latest)** — Windows: `*_windows-x64-portable.zip` — розпакуйте й запустіть `oblik.exe` (потрібен WebView2). macOS (Apple Silicon): `*_macos-arm64-portable.zip`. Збірки не підписані.

## Що вміє
- завантаження з 1С: вивантаження `.dt` або файл `1Cv8.1CD` (8.2.14);
- оборотна відомість, картки рахунків і документів, аналітика, журнали, пошук;
- банк, каса, ручні операції, переміщення, списання, надходження, реалізація послуг (ФІФО);
- основні друковані форми (касові ордери, платіжна інструкція, рахунок, акт, накладні, відомість та інші);
- заборона змін у закритому періоді; 8 мов інтерфейсу.

## Чого ще немає
ПДВ, зарплата, реалізація товарів, звіти, решта друкованих форм, вивантаження в 1С. **Перевіряйте на копії даних.**

📘 [Настанови користувача](docs/GUIDE.md)

## Збірка з коду
`cargo test --workspace` · `cd app && cargo tauri build` (`tauri-cli` 2)

[Пропрієтарна ліцензія](LICENSE.md) · © 2026 Roman Zavada
