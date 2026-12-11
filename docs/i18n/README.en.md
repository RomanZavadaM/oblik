# oblik

🇺🇦 [Українська](../../README.md) · 🇬🇧 [English](README.en.md) · 🇩🇪 [Deutsch](README.de.md) · 🇪🇸 [Español](README.es.md) · 🇫🇷 [Français](README.fr.md) · 🇰🇷 [한국어](README.ko.md) · 🇯🇵 [日本語](README.ja.md) · 🇨🇳 [简体中文](README.zh-CN.md)

> Translation; the Ukrainian text is authoritative.

Desktop accounting written in Rust for Windows and macOS. No server; each company is a separate file.

**[⬇ Download](https://github.com/RomanZavadaM/oblik/releases/latest)** — Windows: `*_windows-x64-portable.zip` — unpack and run `oblik.exe` (WebView2 required). macOS (Apple Silicon): `*_macos-arm64-portable.zip`. Builds are not signed.

## Features
- accounting areas in a left panel and a “Workflow” hint showing the order of documents in each area;
- import from 1C: a `.dt` export or the `1Cv8.1CD` file (8.2.14);
- trial balance, account and document cards, analytics, journals, search;
- bank, cash, manual operations, transfers, write-offs, receipts, sales of services (FIFO);
- main printed forms (cash vouchers, payment instruction, invoice, service statement, delivery notes, payroll sheet and others);
- payroll accrual (first version) and entry journal;
- salary payment sheets and payment from them by cash and bank;
- accounting policy: rates, company details and other variables with an “effective from” date;
- timesheet with work schedules; print of form P-5, compact view and summary;
- HR orders (hiring, transfer, leave, military service, dismissal) with texts and printing; logo;
- transfer of your own data into a freshly imported 1C database;
- entry journal: filter by account, document kind, company, counterparty and amount; multi-word search with `dr:361`, `cr:70`, `>500`; summaries, checks, CSV for Excel;
- surcharges for night, evening and overtime hours and summarised working-time accounting (optional);
- closed-period lock; interface in 8 languages.
- cash book (KO-4) and register of cash orders (KO-3);
- writing and posting entered documents straight into a copy of a 1C base (`1Cv8.1CD`), and unposting;

## Not yet available
VAT, vacation and sick pay, sales of goods, statutory reports, other printed forms; only copies of existing documents are written into a 1C base; transferring new payroll accruals and payment sheets is not tested yet. **Verify on a copy of your data.**

📘 [User guide](en/GUIDE.md)

## Build from source
`cargo test --workspace` · `cd app && cargo tauri build` (`tauri-cli` 2)

[Proprietary license](../../LICENSE.md) · © 2026 Roman Zavada
