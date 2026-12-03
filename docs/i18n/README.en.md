# oblik

🇺🇦 [Українська](../../README.md) · 🇬🇧 [English](README.en.md) · 🇩🇪 [Deutsch](README.de.md) · 🇪🇸 [Español](README.es.md) · 🇫🇷 [Français](README.fr.md) · 🇰🇷 [한국어](README.ko.md) · 🇯🇵 [日本語](README.ja.md) · 🇨🇳 [简体中文](README.zh-CN.md)

> This is a translation; the Ukrainian text is authoritative.

An accounting system written in Rust for Windows and macOS. The project is at an early stage. Available:
- database list (create, add, rename, back up, remove);
- import from 1C into a new database: a `.dt` export or the `1Cv8.1CD` database file itself (format 8.2.14; 1C must be closed while the file is copied): catalogs, documents, registers, entries;
- sections by function (bank and cash, purchases, sales, warehouse, payroll, operations and more) and document journals;
- entry of cash receipts and payments, bank receipts and payments, and manual operations: entries, analytics, payment offset against the oldest debt, income book; copy, edit and delete;
- goods transfers and write-offs with FIFO batches (separately per tax purpose), receipts of goods and services with advance offset, sales of services;
- locking of closed periods (button at the top right);
- trial balance (net balances) and account card;
- account analytics with gross balances and drill-down to entries;
- document card: details, tabular sections, entries, register movements;
- browsing, search, date filter and grouping with totals in any imported table;
- interface in eight languages; Ukrainian is the primary language of the project.

**Trial build: verify on a copy of your data.** Documents imported from 1C are not modified. VAT, HR and payroll registers are not filled during entry yet; sales of goods and strict-accounting forms cannot be entered; backdated documents do not repost later ones; there is no export to 1C. The supplier advance offset only considers payments made in the last 62 days. There are no stable releases. 1C users, passwords and certificates are not transferred. The database is not encrypted.

📘 [User guide](en/GUIDE.md)

## Layout
| Folder | Contents |
|---|---|
| `app` | windows (Tauri); no accounting logic |
| `crates/core` | accounting core: accounts, entries, balance, browsing |
| `crates/storage` | database files and their list |
| `crates/import-1c` | import from 1C |

## Building
`cargo test --workspace`; the application: `cd app && cargo tauri build` (`tauri-cli` 2 required). `python3 tools/i18n_check.py` checks that translations are complete. GitHub Actions checks and builds for Windows and macOS; every build is published in Releases as a test (pre-release) build. They are not signed.

To try without installing, use `*-portable.zip`. The archive holds a folder named after the version (`Oblik-0.1.0-test.N`). On Windows, unpack it and run `oblik.exe` from there (WebView2 required, included in Windows 11); the database list and window data (`webview`) stay next to the program, so removing the folder removes it all. The folder must be writable. On macOS it contains `Oblik.app`; the database list is kept in the usual settings folder.

License: proprietary, [LICENSE.md](../../LICENSE.md). Copyright © 2026 Roman Zavada.

Rules and entry point (in Ukrainian): [START_HERE.md](../../START_HERE.md).
