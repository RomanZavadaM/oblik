# User guide

**Oblik 0.15.2 · Stable release**

🇺🇦 [Українська](../../GUIDE.md) · 🇬🇧 [English](../en/GUIDE.md) · 🇩🇪 [Deutsch](../de/GUIDE.md) · 🇪🇸 [Español](../es/GUIDE.md) · 🇫🇷 [Français](../fr/GUIDE.md) · 🇰🇷 [한국어](../ko/GUIDE.md) · 🇯🇵 [日本語](../ja/GUIDE.md) · 🇨🇳 [简体中文](../zh-CN/GUIDE.md)

**0.15** — New: “Military registration” in HR: loading extracts of the Register of Persons Liable for Military Service (XLSX) with a preview before applying, personal profiles and an import log; they move into a freshly loaded database.

**0.14** — New: “All documents” section: a draft of any document type from the 1C configuration, with typed fields and references picked from catalogues; drafts do not enter the accounts or the 1C file; writing to 1C: if a write fails, `1Cv8.1CD` is restored from the backup to its state before the write.

**0.13** — New: “Printable form” in the reconciliation statement (the same rows plus signature lines), and opening and closing balances of the selected accounts in the account report and account analysis.

New: Reports → Goods and materials → “Stock balances and movements”: opening, incoming, outgoing and closing quantity and amount by item and warehouse (accounts 20, 22, 28), with Excel. Read-only; quantities of different items are not totalled.

After moving a file, remove the old entry from the list. This leaves the file intact. Choose Add existing and select the new path. You can register each copy under a separate name.

Reports → Settlements → Reconciliation statement from the books: choose a counterparty and period to see the opening balance, documents with debit and credit, turnover and closing balance on accounts 36, 37, 63 and 68 (netted). Read-only; it is not a signed statement, check it before sending. The “Excel (.xlsx)” button saves the same statement to a workbook.

ESV → XML for M.E.Doc (draft): fill in the company and signatory details (JSON), choose Create XML and pick a folder: the program writes the main form J0500111 and appendix 1 J0510111 for the selected month (July 2026 onward). Import the files in M.E.Doc (File → Import → Import reports); add the appendix to the package with the main form. Ordinary employers only: sick leave and persons with disability need the verified_cases permission because M.E.Doc checks have not confirmed them yet. A person must check and sign the report before filing. With the “Add PIT (appendix 4DF)” checkbox the program now also writes appendix 4DF J0510411 (accrued from the PIT register, paid from settlements, military levy).

Fix: the ESV check and the ESV statement by person now work when the register Amount field has six decimals, as in real 1C databases. Previously they showed a precision error on such databases. Amounts are summed in full precision and rounded to cents once per group.

Reports → Standard accounting reports → Account analysis. Select the account and period, then generate. Expand each offsetting account to see its entries. Excel summary exports group totals and Excel (.xlsx) exports details. Both respect the search.

In an account report or account analysis choose To archive. The report rows are stored in this database as a separate dated copy. Open it under Reports → Generated reports archive: totals do not change when entries change, and Excel (.xlsx) uses the stored rows without recalculation. After confirmation a copy can be removed; entries are not affected. This is a stored result, not a report submission. The archive moves together with the other own data of the database.

The archive also works for registers: in Reports → Registers, after Show, choose To archive. The current selection is stored (up to 10,000 rows and 500,000 cells), as in Excel. Viewing, Excel and removal work as for an account report.

ESV section → Statement by person: for the month it shows each person's tax ID, records, accrued amount, base, contribution and top-up from the ESV register, with a total; Excel by person saves it to a workbook. These are register control data, not a tax report and not a file for M.E.Doc: the 2026 form code and XSD schema are not yet confirmed.

ESV → PIT statement by person: for the month shows income and personal income tax accrued for each person and income type from the register, with a total; PIT Excel by person saves it to a workbook. Payment and remittance are not calculated here. These are control data, not Appendix 4DF and not a file for submission.

Import now remembers which register columns are dimensions and resources (re-import the database: older files do not have this). In Reports → Registers set the To date and choose Balance or slice as of date: for an accumulation register with a movement type it shows the balance by dimensions (receipts minus expenses, zero-balance groups hidden); for an information register, the latest record of each set of dimensions. To archive stores the result.

In an account or register report choose Save preset and enter a name. Open the preset in Reports to rerun it on current data in this database. Star a preset to move it to the top. After confirmation × removes only the settings. Results are not archived.

Reports → Report builder → Registers. Select an imported information or accumulation register and apply filters. Dated records support a period. Open a group to see its rows. In detail view Excel exports all filtered records up to 10,000 rows and 500,000 cells. Balances and latest values as of a date are not calculated.

Select the first account, press ＋ and select the next. The report includes pinned accounts and the current selection. Use × to unpin. Selecting a parent and its subaccount does not double turnover.

Reports → Report builder → Account report. Open the company database, select dates and an account, optionally select a dimension such as counterparty, then generate. Choose columns, search, sort, group by month and open linked documents. Excel includes all filtered rows and the grand total without subtotals. Shorten the period above 50,000 rows. Click a subtotal to collapse or expand its entries. Excel includes collapsed rows.

One database represents one company. Transfers between subaccounts appear separately on the debit and credit sides. Open a linked row and use Back to return. Regenerate after changes.

## Source verification and upgrades

For Windows x64 choose the `.exe` installer or portable ZIP. For Apple Silicon Macs choose `.dmg` or ZIP. Builds are unsigned. Compare the download’s SHA-256 with `SHA256SUMS.txt`.

**Import creates a separate `.oblik` file. Changes there do not automatically update `1Cv8.1CD`. Close 1C and work on a separate copy. Never open the same database in both applications at once.**

Before upgrading, back up `.oblik` and keep the original 1CD separately. Import compares the file’s SHA-256 before and after reading it. This takes extra time for large databases. Oblik checks again before writing or reversing a posting and saves a new fingerprint after success.

If the database changed, stop. Keep both files, import a current copy of the 1CD under a new name and compare documents and balances. Older databases without a fingerprint and `.dt` imports remain readable, but writing to 1CD is blocked. Check for duplicates before transferring local data.

After an interruption, do not retry immediately. Keep the report, both files and the `.before-oblik-…` backup. Check the result on another copy. Automatic crash recovery and a full round trip between 1C and Oblik have not been verified.

[Change summary](../../releases/v0.15.2.md)

## Language
Choose the language at the top right of the database list. The choice is remembered. Only what the program displays is translated: account, document and field names from the 1C configuration and catalog data stay as they are in the database.

**Working period** (at the top) limits document lists and the entry journal: month, quarter, year, since last year or all years, counted from the latest date in the database. Dates in a list can still be changed. **Directories** are split into daily, accounting setup, classifiers and other.

## Importing from 1C
1. Close 1C and make a copy of the `1Cv8.1CD` file (or a `.dt` export from the Designer).
2. “Import from 1C…”, enter the company name, choose the copy and where to save the new database (`.oblik`).
3. Wait for the message with the number of tables, rows and entries.
4. Compare the trial balance for several periods with 1C.

## Browsing
Click a column header to sort; type in the field below it to filter (Enter); numbers accept `>100` or `100..200`. The sections on the left group journals by function; above a section’s journal, “Workflow” shows the order of documents and opens the one you click; “All data” shows every imported table. “Trial balance” → account → account card → document. In the card you can choose an analytics dimension.

## Links
Every value with a dotted underline opens the card of its object. “Where used” at the bottom of a card lists all catalogs, documents, registers and entries with that object; you can go on from there. “Back” retraces the chain.

## Printed forms
“Print: …” buttons on a document card open the filled form; “Print” opens the system dialog, where you can save a PDF. Available: cash vouchers KO-1 and KO-2, payment instruction, invoice, service statement, delivery note, accounting memo, netting, reconciliation, payroll sheet, income certificate. Forms are in Ukrainian and not yet checked against current official samples.

Own template: put an HTML file into a `forms` folder next to the database file: `ko1.html` or `ko1@2027-01-01.html` (effective by document date). Names: `ko1`, `ko2`, `payment`, `bill`, `act`, `waybill`, `note`, `offset`, `reconciliation`, `payroll`, `income`. Take the `{{field}}` names from the built-in templates in `crates/core/forms`.

Also available: expense report, tax invoice, payroll forms, HR orders, power of attorney, consignment note, M-4, M-11, stock count, fixed and intangible asset forms, certificates. Template names: `advance`, `taxinvoice`, `payslip`, `pdfo`, `timesheet`, `registry`, `registry_tax`, `benefit`, `p1`, `p4`, `person`, `proxy`, `proxy_blank`, `ttn`, `m11`, `m4`, `bill_in`, `prices`, `inventory`, `inventory_diff`, `os_inventory`, `os_diff`, `os_order`, `oz1`, `oz6`, `na1`, `na2`, `income_subsidy`, `income_social`, `income_pension`. Your own template can use any attribute by its internal name: `{{doc.Name}}`, `{{#part.Name}}…{{/part.Name}}`, `{{sum.Part.Name}}`.

**Editing a form.** “Edit” lets you correct text directly on the form; what you see is printed. “Save changes” (or leaving the form) stores the edit in the database for this document; “Cancel” discards unsaved text; “Restore from data” (click twice) removes the edit. Accounting data is not changed. If the document changes afterwards, you are warned.
**Cash documents.** Posted KO-1, KO-2 and cash payroll statements open from the accounting records. Select “Show my edits” to inspect earlier changes, then “Show current data” to return to printing. Earlier edits cannot be changed or cleared after posting. For other forms, comparison is available if the data or template changed after editing.

Check the currency and account totals. Resolve warnings on standard forms before issuing a document. Include `{{#cash_mismatch}}…{{/cash_mismatch}}` in custom order templates. Never substitute a tax ID for a staff number. Cash lists are grouped in sets of up to 12 people. Check blank fields, totals, signatures and PDF page breaks. Bank lists retain separate tax ID and account columns.

## Entering documents
In a journal press “+ New”. “Show entries” saves nothing; “Save and post” saves. Only documents entered in this program can be edited or deleted; imported documents of the supported types can be copied too.

## All documents (drafts)
The “All documents” section lets you enter a document of any type from the 1C configuration: the header and table parts follow the field types, and references are picked from the catalogue lists. These are drafts: they are stored in the database but do not enter the accounts or the 1C file until posting rules exist for the type. The list of types is saved during “Load from 1C”, so databases loaded earlier need to be loaded again.

## Entry journal
All entries of a period in date order. Filter by debit and credit account (code, sub-accounts included) and by text in the note, document or analytics, or by an exact amount. A row opens the document.

## HR orders
The “Orders” tab: unpaid leave, annual leave, military service, dismissal. Choose the type, press “+ Order”, add employees and periods, save. The timesheet and payroll accrual take absences and dismissals directly from orders. “Extend to next month” prepares a new order for unpaid leave ending in the chosen month. “Print” shows a standard Ukrainian text (names in the nominative case) that you can edit and save before printing. Hiring order: pick a person from the catalog or enter a new one (full name, tax number, date of birth), position, department, salary and first working day. Once saved, the employee appears in the timesheet and payroll accrual. The hiring cannot be removed while there are marks, orders or accruals for the employee. The program does not produce the hiring notice for the tax office. Transfer order: employee, “From” date and only what changes — position, department or salary. From that date the timesheet, P-5 and payroll accrual use the new terms; a mid-month transfer gives two rows, old and new terms. Earlier months are unchanged. The order does not overwrite HR data from 1C. The department filter of the payment sheet does not yet take transfers into account. Check the order texts before first use.

The logo for printed forms is set in “Accounting policy”, company details section.

Orders, the timesheet and other data that 1C does not have are kept in the program base. Importing from 1C again creates a new base. To move your data there, select the new base in the list, press “Move my data…” and choose the old file. Do it right after the import, before entering anything. The program lists what was not moved (no such employee, a similar document already in 1C, and so on) — check it manually. Data in the old base is not changed, and a copy of the new base before the transfer is kept next to it. Changes to 1C registers made in the accounting policy by earlier versions were not tracked — enter them again.

“Load from a table…” enters orders issued outside the program from a CSV file (UTF-8, “;” separator). First line: `вид;номер;дата;працівник;з;по;підстава`; type is `unpaid`, `annual`, `military` or `dismiss`; the full name as in the base. Orders already saved are not repeated; lines that cannot be used are listed.

## Timesheet
The “Timesheet” tab shows the month by employee and day. Pick a mark (codes of form P-5), optionally hours, night, evening or overtime, and click days. “Fill from schedule” copies the schedule into empty working days; such marks are shown in italics and earlier entries are kept.

Click a name to set the work regime with an “Effective from” date: by weekdays or a shift cycle (for example 2/2). Without an entry a five-day week of 8 hours applies.

A long absence (for example unpaid leave under martial law) is entered once in the same place: “From”, “To”, type and basis. An empty “To” means open-ended; enter the end date when the person returns. The timesheet marks these days itself, and a mark entered by hand on a particular day takes precedence. Anyone who did not work the whole month and has no paid absence is left out of payroll accrual; for a partial month the days outside the absence are paid.

When every scheduled working day is marked, payroll accrual takes worked days and hours from the timesheet. Accrue leave, sick pay, business trips, days-off work and night hours manually — the program warns you. Printing: “Print: form P-5” is the standard Ukrainian form with codes and totals; “Print: compact timesheet” has one line per person; “Print: summary” shows norm, worked time and absences for the month. Use A4 landscape. Worked time and absences come from the marks, so fill the timesheet first.

## Payroll accrual
“Fill in” takes employees and rates from the database and calculates accruals, personal income tax, military levy and social contribution. Check the warnings, correct lines, press “Recalculate” and save. An “Advance payment” posts nothing. Not calculated automatically yet: vacation pay, sick pay, indexation, top-up to the minimum wage (warning only); you choose the tax benefit.

## Salary payment
In a payment sheet (cash or bank) choose the month and type (regular payment, advance, contribution transfer) and press “Fill”. The program takes the debts as of the sheet date, rounds the amounts, carries the remaining kopecks to the next month and shows the taxes. Remove extra lines, press “Recalculate” and save. The sheet itself makes no entries. To pay, create a cash payment order (cash sheet) or a bank debit (bank sheet) with the salary payment operation and add the sheet: entries are made from it. Check contribution amounts before transferring; they can be edited.

## Military registration
The “Military registration” tab (section “Payroll and HR”) brings into the database the data from an extract of the Register of Persons Liable for Military Service, received in the Diia app as an XLSX file. Two forms are read: «Відомості персонального обліку» and «Інформація про працівників». Any other file is rejected with an explanation.

1. Click “Choose extract file…”. A preview appears; nothing is written to the database yet.
2. Check the “Status” column. A person is looked up by tax number (RNOKPP) and, failing that, by full name and date of birth. Possible states: “Found”, “Not in the database”, “Several matches”, “Conflict”, “No data to match”. Only “Found” rows are applied; the others are skipped with a reason, so check them by hand.
3. Choose a mode. “Fill empty fields” writes only what the profile does not have yet. “Update from the register and fill” also replaces differing values.
4. Click “Apply”.

Further down are “Profiles” and “Import log”: date, file, mode, row counts and the beginning of the file checksum. The program creates no new people, an empty value in the extract erases nothing, and passport data, addresses and the file itself are not stored. “Move my data…” carries profiles and the log into a freshly loaded database.

Manual matching, profile editing, the action log with deadlines and the statement for the enlistment office are not available yet. The extract and the database contain personal data: keep them where outsiders cannot see them.

## Accounting policy
The “Accounting policy” tab holds everything that changes over time: company details, registration codes, responsible persons, taxation system and VAT, inventory valuation, rates, social contribution limits, minimum wage, subsistence minimum, martial law.

Every entry has an “Effective from” date. A change is a new entry; earlier ones stay in the history. A document uses what is in force on its date, so a later rate does not affect older documents. Entries in a closed period cannot be added or changed. In payroll accrual the “In force on …” block shows the applicable rates and the period of each.

The default VAT rates (20, 7, 14) come from the Tax Code — verify them.

## Entry journal
The “Entry journal” tab is in the left panel under “Operations”. At the top are the period, the Dr and Cr accounts (sub-accounts are included) and the search box. You can type several words (all must be found in the narrative, the document name or the analytics), accounts `dr:361` and `cr:70`, and amount limits `>500`, `<1000`, `100..900`. “More filters” has the document kind, company (when there are several), counterparty, contract or employee, amount limits and a check for suspicious entries (zero amounts, Dr = Cr, no document, reversals); the buttons with counters above the table select them in one click.

Clicking a column header sorts the entries. “View” replaces the list with a summary by documents, Dr or Cr accounts, months, document kinds or companies; clicking a summary row narrows the filter. “Account correspondence” shows Dr/Cr pairs with amounts, “To a table (CSV)…” saves the selection for Excel, “Clear filter” resets everything.

## Surcharges and summarised accounting
Both mechanisms are optional. By default an employee has only a rate; night, evening and overtime hours and their surcharges are switched on when they appear in the timesheet. The surcharge rates are an accounting-policy section with an effective date: by default 20 % for night, 0 % for evening, 200 % for overtime (never below the Labour Code minimum). Summarised accounting is set by an accounting period in the work regime (1, 2, 3, 4, 6 or 12 months); overtime is counted per period.

## Closed period
The button at the top right sets the date through which (inclusive) changes are forbidden. An empty field removes the lock.

## Writing and posting in the 1C base

Close 1C and select only a separate copy of 1Cv8.1CD before posting or reversing entries. A full backup is created alongside it. The two latest backups are retained. “Create from document” carries over fields from the selected document. Transfers of new documents without a source and new payroll documents still need verification in 1C. Review each result.

The 1C document picker shows the company or its ID if the name is missing. Before writing, each explicitly selected company ID must match exactly one active company in the 1C copy. Otherwise the entire batch stops. Each report line distinguishes newly added documents from those already in the 1C copy and shows the posting result separately.

Only selected document operations on a 1CD copy are supported. Full database export is unavailable. Review each document result and verify it in 1C. VAT, vacation and sick pay, sales of goods and statutory reporting remain incomplete.

Select one or more documents. Nothing is selected initially. Review the list before confirming. The same selection rules apply to unposting. Oblik personnel orders, timesheets and settings stay local. Existing documents are not overwritten. Posting is skipped if supported header fields differ. Check the report, amounts and line items in the test copy.

## Cash book

In Bank and cash, select the currency and period for KO-4 or KO-3. Foreign cash uses currency amounts on 302 accounts. Set the first sheet number for the year and the KO-4 row limit. Zero keeps one sheet per day. Balances carry forward between sheets. You can continue printing after a negative balance warning. Check the layout against the current form.

Before saving a payment voucher, Oblik checks the company’s domestic cash account at the voucher time. If the balance would be negative, cancel or confirm the displayed balance.

## Backups
“Backup…” in the database list saves a separate database file. “Remove from list” does not delete the file.

## Social contribution review

Under Payroll and HR, open Social contribution review, select a month and generate the table. Active entries are grouped by company, item and accrual type. Base and contribution amounts appear both before and after top-ups. Corrections remain separate. This view does not generate XML or send anything to M.E.Doc.

## Excel

Select a month in the timesheet or contribution review and click Excel (.xlsx). The timesheet includes a summary, daily entries with their source and a code list. The workbook reflects saved data at export time. Use the separate P-5 button for printing. Editing the workbook does not change the database. Store employee files securely.

On the monthly sheet each row of codes has an hours row beneath it and totals on the right. The pre-close Excel file contains balances, activity and the current choice for 91. These are separate workbooks for analysis.

## Companies and cash

Choose the company before printing a cash book if several companies have entries. Unassigned entries are separate. Stock issues and debt allocation use only the selected company. The tax purpose of the batch must also match.

In the cash book choose a start date and check numbers. The full start year covers all cash desks, grouped by company and direction. 001 and 1 are equal. Possible gaps run from 1 to the largest numeric value. Open a voucher by its number or date. No renumbering occurs.

## Review before closing

In Operations open Before month-end close. Choose the month and optionally include 91. Compare opening balances, movements and closing balances by company. Accounts 79 and 443 are shown for review. The result account is indicative. No postings are made.

## Trial balance by company

In the trial balance select a company, all companies or unassigned entries. The opening, activity and closing balances, the account card opened from a row and its analytics share that selection. The journal has separate filters.

## Timesheet review

Before payroll expand ⚠ in the timesheet to see missing marks, conflicting absences, schedule changes and hour differences. Check source records. The daily Excel sheet lists these issues without correcting entries.

## Reading the results

### Why are two voucher numbers identical?

Open Bank and cash → Cash book, select a start date and check numbers. Even for March alone this covers the full year, separately by company and voucher type. With 001, 1 and 4 you see two vouchers numbered 1 and a possible gap of 2–3. Click the number or date and compare the voucher with the paper copy. Numbers are never changed automatically.

### Why is there a ⚠ in the timesheet?

Suppose six hours were entered on Monday and leave was later recorded for that day. Expand the list above the timesheet to see the employee, reason and dates. Compare the leave order with the mark before payroll. Nothing is cleared. The daily Excel sheet also shows the source of the hours.

### What does the balance before closing mean?

In Operations open Before month-end close. An opening balance of 100 with no activity remains 100 at month-end. It came from a previous period. The preview only reads entries and does not record new income.
