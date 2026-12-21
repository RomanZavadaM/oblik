# Oblik

🇺🇦 [Українська](../../README.md) · 🇬🇧 [English](README.en.md) · 🇩🇪 [Deutsch](README.de.md) · 🇪🇸 [Español](README.es.md) · 🇫🇷 [Français](README.fr.md) · 🇰🇷 [한국어](README.ko.md) · 🇯🇵 [日本語](README.ja.md) · 🇨🇳 [简体中文](README.zh-CN.md)

> Translation; the Ukrainian text is authoritative.

Desktop accounting in Rust for Windows and macOS. Each database is an independent `.oblik` file. No server is required.

**[⬇ Download](https://github.com/RomanZavadaM/oblik/releases/latest)** — Windows: `*_windows-x64-portable.zip` — unpack and run `oblik.exe` (WebView2 required). macOS (Apple Silicon): `*_macos-arm64-portable.zip`. Builds are not signed.

## Stable release · 0.15.2

**Import creates a separate `.oblik` file. Changes there do not automatically update `1Cv8.1CD`. Close 1C and work on a separate copy. Never open the same database in both applications at once.**

Before upgrading, back up `.oblik` and keep the original 1CD separately. Import compares the file’s SHA-256 before and after reading it. This takes extra time for large databases. Oblik checks again before writing or reversing a posting and saves a new fingerprint after success.

Company selection in the trial balance carries into account cards and analytics. Choose currency, first sheet number and rows per sheet in the cash book and check voucher numbers for duplicates. A warning precedes a negative local-currency cash balance on payout.

The timesheet flags days for review. Export the timesheet, social contributions review and pre-close balances to Excel. These reports create no entries and do not file returns. Check forms and calculations separately.

Starting a blank document is separate from creating one based on an existing record. Export checks fields and file structure. Acceptance of new documents in 1C still needs verification.

[Change summary](../releases/v0.15.2.md)

## Features · v0.15.2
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
- Reports section: account analysis, universal builder, registers, balance or slice at a date, saved variants and report archive;
- ESV and PIT statements by person; fixed ESV sums in databases with six decimals;
- XML for M.E.Doc (draft): main form, appendix 1 and appendix 4DF;
- reconciliation statement with a counterparty from the books, with Excel;
- writing to 1C: fixed index key compression (chdbfl no longer reports inconsistency), document comments are written, test of a failure during writing;
- printable reconciliation statement, opening and closing balances in the account report, stock balances and movements with Excel;
- drafts of every document type from the 1C configuration; the 1C file is restored from the backup after a failed write;
- military registration: extracts of the Register of Persons Liable for Military Service (XLSX) with a preview, personal profiles and an import log;

## Not yet available · v0.15.2
Only selected document operations on a 1CD copy are supported. Full database export is unavailable. Review each document result and verify it in 1C. VAT, vacation and sick pay, sales of goods and statutory reporting remain incomplete.

📘 [User guide](en/GUIDE.md)

## Build from source
`cargo test --workspace` · `cd app && cargo tauri build` (`tauri-cli` 2)

[Proprietary license](../../LICENSE.md) · © 2026 Roman Zavada
