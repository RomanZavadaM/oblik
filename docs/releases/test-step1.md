## 🇺🇦 Українська

- 0.13 — Нове: Звіти → Товари та матеріали → «Залишки й рух запасів»: кількість і сума на початок, прихід, витрата та на кінець за номенклатурою й складами (рахунки 20, 22, 28), з Excel. Лише читання; кількості різних запасів не підсумовуються.

- 0.13 — Нове: «Друкована форма» в акті звірки (ті самі рядки та місця для підписів) і сальдо вибраних рахунків на початок та кінець періоду у звіті за рахунком і аналізі рахунку.

- 0.12-r7 — Виправлення: під час запису в 1CD ключі індексів тепер стискаються так само, як це робить 1С. Раніше після запису перевірка chdbfl знаходила неузгодженість даних та індексів.

- 0.12-r6 — Виправлення: коментар та інші тексти без обмеження довжини документа, введеного в Oblik, тепер переносяться в копію 1С. Відмову «База змінилася» показано без зайвого тексту на початку.

- 0.12-r4 — Кнопка «Excel (.xlsx)» зберігає той самий акт у книгу.

- 0.12-r3 — Звіти → Взаєморозрахунки → «Акт звірки за даними обліку»: виберіть контрагента й період — сальдо на початок, документи з дебетом і кредитом, обороти й сальдо на кінець за рахунками 36, 37, 63 і 68 (згорнуто). Лише читання; це не підписаний акт, перевірте перед надсиланням.

- 0.11-r10 — Тепер за прапорцем «Додати ПДФО (додаток 4ДФ)» програма складає й додаток 4ДФ J0510411 (нараховане з регістру ПДФО, виплачене з взаєморозрахунків, військовий збір). Файл ще не перевірено в M.E.Doc; перед поданням перевіряє людина.

- 0.11-r9 — ЄСВ → «XML для M.E.Doc (чернетка)»: заповніть реквізити підприємства й підписанта (JSON), натисніть «Скласти XML» і виберіть теку: програма запише головну форму J0500111 і додаток 1 J0510111 за вибраний місяць (липень 2026 і пізніше). Файли імпортуються в M.E.Doc (Файл → Імпорт → Імпорт звітів); додаток додається в пачку з головною формою. Лише звичайний роботодавець: лікарняні й особи з інвалідністю потребують дозволу verified_cases, бо ще не підтверджені перевіркою M.E.Doc. ПДФО (додаток 4ДФ) програма поки не складає. Перед поданням звіт перевіряє й підписує людина.

- 0.11-r8 — Виправлення: звірка ЄСВ і відомість ЄСВ по особах працюють і тоді, коли поле «Сума» регістру має шість знаків після коми, як у справжніх базах 1С. Раніше на таких базах вони показували помилку про точність. Суми рахуються з усіма знаками й округлюються до копійок один раз на групу.

- 0.11-r7 — Імпорт тепер запам'ятовує, які колонки регістру є вимірами й ресурсами (потрібно імпортувати базу знову: у старих файлах цього складу немає). У «Звіти» → «Регістри» вкажіть дату «по» і натисніть «Залишок або зріз на дату»: для регістру накопичення з видом руху показується залишок за вимірами (прихід мінус витрата, групи з нульовим залишком приховано), для регістру відомостей — останній запис кожного набору вимірів. «У архів» зберігає результат.

- 0.11-r6 — ЄСВ → «Відомість ПДФО по особах»: за місяць по кожній особі й виду доходу показує нараховані дохід і ПДФО з регістру, з підсумком; «Excel ПДФО по особах» зберігає її в книгу. Виплата й перерахування тут не обчислюються. Це контрольні дані, не додаток 4ДФ і не файл для подання.

- 0.11-r5 — Розділ ЄСВ → «Відомість по особах»: за місяць показує по кожній особі ІПН, записи, нараховано, базу, внесок і доплату з регістру ЄСВ, з підсумком; «Excel по особах» зберігає її в книгу. Це контрольні дані регістру, не звіт до ДПС і не файл для M.E.Doc: коди форми й схему XSD на 2026 рік ще не підтверджено.

- 0.11-r4 — Архів працює й для регістрів: у «Звіти» → «Регістри» після «Показати» натисніть «У архів». Зберігається поточний відбір (до 10 000 рядків і 500 000 клітинок), як у Excel. Перегляд, Excel і вилучення — так само, як для звіту за рахунком.

- 0.11-r3 — У звіті за рахунком або в аналізі рахунку натисніть «У архів». Рядки звіту зберігаються у цій базі як окремий примірник із датою. Відкрийте його в розділі «Звіти» → «Архів сформованих звітів»: суми не змінюються після змін у проводках, а «Excel (.xlsx)» бере збережені рядки без перерахунку. Примірник можна вилучити після підтвердження; проводки це не чіпає. Це збережений результат, а не подання звітності. Архів переноситься разом з іншими власними даними бази.

- 0.11-r2 — Звіти → Стандартні бухгалтерські → Аналіз рахунку. Виберіть рахунок і період, натисніть «Сформувати». Кожний рядок показує обороти з одним кореспондуючим рахунком. Натисніть підсумок для перегляду проводок. «Зведення Excel» зберігає суми груп, а «Excel (.xlsx)» — детальні рядки. Обидва файли враховують пошук.

- 0.11-r1 — У звіті за рахунком або регістром натисніть «Зберегти варіант» і вкажіть назву. У розділі «Звіти» відкрийте збережений варіант, щоб повторити відбір за актуальними даними тієї самої бази. Зірочка піднімає варіант на початок списку. «×» вилучає лише налаштування після підтвердження. Це не архів результатів.

- 0.10-r10 — Звіти → Універсальний конструктор → Регістри. Виберіть імпортований регістр відомостей або накопичення. Задайте відбір і натисніть «Показати». Для датованих записів доступний період. Натисніть групу, щоб побачити її рядки. У режимі рядків Excel зберігає весь відбір до 10 000 рядків і 500 000 клітинок. Це записи без розрахунку залишків чи останнього значення на дату.

- 0.10-r9 — Щоб включити кілька рахунків однієї бази, виберіть перший, натисніть «＋» і виберіть наступний. Звіт охоплює закріплені рахунки та поточний. «×» знімає закріплення. Рахунок і його субрахунок не подвоюють обороти.

- 0.10-r8 — Натисніть підсумок групи, щоб згорнути або розгорнути проводки. Excel включає й згорнуті рядки.

- 0.10-r7 — Звіти → Універсальний конструктор → Звіт за рахунком. Відкрийте базу потрібного підприємства, задайте період і рахунок. Для групування виберіть аналітику, наприклад контрагента, якщо вона доступна. Натисніть «Сформувати». Можна змінювати колонки, шукати текст, сортувати, групувати за місяцем та відкривати документи з рядків. Excel містить усі відібрані рядки й загальний підсумок без проміжних сум. Понад 50 000 рядків — звузьте період.

- 0.10-r6 — У меню «Звіти» зібрано наявні форми у 12 групах. У відомості виберіть рахунок для перегляду картки. Порожні групи позначено окремо.

- 0.10-r5 — Список баз відхиляє повторний шлях після його уточнення. Якщо зберегти список не вдалося, попередні записи залишаються. Переміщений файл підключайте вручну.

**[0.10.3](v0.10.3.md) · Стабільна версія**

Імпорт створює окремий файл `.oblik`. Зміни в ньому не оновлюють `1Cv8.1CD` автоматично. Закрийте 1С і працюйте з окремою копією. Не відкривайте одну базу одночасно в обох програмах.

- 0.10-r3 — Перед оновленням зробіть копію `.oblik` і збережіть вихідну 1CD окремо. Імпорт звіряє SHA-256 файла до й після читання. Для великої бази це потребує додаткового часу. Перед записом або скасуванням проведення Oblik повторно перевіряє файл. Після успішної операції зберігається новий відбиток.
  Якщо база змінилася, зупиніться. Збережіть обидва файли, імпортуйте актуальну копію 1CD під новою назвою й звірте документи та залишки. У старій базі без відбитка або після імпорту `.dt` перегляд залишається доступним, а запис у 1CD заблоковано. Перед перенесенням власних даних перевірте дублікати.
- 0.9-r9 — Для проведених КО-1 і КО-2 друкуються облікові дані. Попередні ручні правки можна переглянути окремо. Звірте суму з проводками у валюті документа. У КО-1 перевірте вносителя в ордері й квитанції. Програма не заповнює порожнє поле назвою контрагента. У касовій відомості перевірте табельні номери.

- На штучному файлі 1CD перевіряємо, що підприємство з позначкою видалення зупиняє передачу та скасування проведення до створення резерву.

- Після переведення годинника назад програма зберігає щойно створений резерв 1С і ще один попередній.

- Під час вибору документів для 1С видно підприємство. Якщо в довіднику немає назви, показуємо його ідентифікатор.

- Перед записом звіряємо ідентифікатор кожного явно вказаного підприємства. Якщо в копії 1С немає рівно одного активного збігу, зупиняємо весь пакет.

- Для кожного документа звіт показує, чи його щойно додано в копію 1С, чи він уже там був. Окремо вказано результат проведення.

- Підсумок обміну з 1С показує кількість успішних проведень або скасувань і кількість пропущених документів. Якщо запис перервався після резервування, повідомлення вказує шлях до копії.

- Якщо вибраний документ змінився або його видалено до підтвердження, Oblik зупиняє всю передачу до відкриття файла 1С. Відкрийте список і виберіть документи знову.

- Нумерація тестових версій переходить на 0.9-r1 … 0.9-r10, потім 0.10-r1. Номер запуску GitHub залишається у журналі збірок.

- Якщо документ не вдалося перенести у копію 1С, Oblik показує причину один раз і не намагається його провести. Уже наявні документи проходять перевірку перед проведенням.

- Перед проведенням у копії 1С звіряються підтримувані поля заголовка й рядків та їх кількість. Документи з розбіжностями пропускаються. Наявні документи не перезаписуються.

- Перед записом у копію 1С або скасуванням проведення позначте потрібні документи. За замовчуванням нічого не вибрано. Внутрішні модулі Oblik залишаються в Oblik. Перевірте результат на копії.

- У касовій відомості замість податкового номера показано табельний, якщо він є у рядку. Перевірте та заповніть порожні реквізити перед оформленням. Банківський список збережено окремо.

- Проведені КО-1 та КО-2 відкриваються з облікових даних. Збережені раніше правки можна переглянути окремо. Редагування й скидання правок заблоковані.

- Якщо дані або бланк змінилися після ручної правки, у вікні друку натисніть «Показати поточні дані». Кнопка «Показати мої правки» повертає збережений варіант. Для проведених касових ордерів друк доступний лише з облікових даних.

- КО-1 і КО-2 звіряють суми за рахунками у валюті документа. КО-1 зберігає порожнє «Прийнято від». Утиліти 1CD для Windows завантажуються окремо з релізу.

**Тестові зміни після v0.8.1. Працюйте тільки з окремою копією даних.**

- Порожній документ і створення на підставі розділено. Перед перенесенням перевіряються реквізити й структура файла. Прийняття нових документів у 1С ще належить перевірити.
- У відомості вибір підприємства діє також у картці й аналітиці. У касовій книзі можна вибрати валюту, початковий номер і розмір аркуша, знайти повтори номерів ордерів. Перед видачею готівки програма попереджає про від’ємний залишок гривневої каси.
- Табель показує дні для звірки. До Excel можна зберегти табель, звірку ЄСВ і залишки перед закриттям місяця. Ці звіти не створюють проводок і не подаються автоматично. Форму й розрахунки перевірте окремо.

**Чому в списку два однакові номери?** Відкрийте «Банк і каса» → «Касова книга». Вкажіть початкову дату потрібного року й натисніть «Звірити номери». Навіть якщо вибрано лише березень, перевірка охопить увесь рік, окремо для кожного підприємства та виду ордера. Наприклад, серед номерів 001, 1 і 4 ви побачите два ордери з номером 1 і можливий пропуск 2–3. Натисніть номер або дату, щоб відкрити документ. Спочатку звірте його з паперовим примірником. Програма сама номерів не змінює.

## 🇬🇧 English

- 0.13 — New: Reports → Goods and materials → “Stock balances and movements”: opening, incoming, outgoing and closing quantity and amount by item and warehouse (accounts 20, 22, 28), with Excel. Read-only; quantities of different items are not totalled.

- 0.13 — New: “Printable form” in the reconciliation statement (the same rows plus signature lines), and opening and closing balances of the selected accounts in the account report and account analysis.

- 0.12-r7 — Fix: when writing into 1CD, index keys are now compressed the way 1C does it. Previously chdbfl reported a data/index inconsistency after writing.

- 0.12-r6 — Fix: the comment and other unlimited-length texts of a document entered in Oblik are now written into the 1C copy. The “base has changed” refusal no longer has a stray prefix.

- 0.12-r4 — The “Excel (.xlsx)” button saves the same statement to a workbook.

- 0.12-r3 — Reports → Settlements → Reconciliation statement from the books: choose a counterparty and period to see the opening balance, documents with debit and credit, turnover and closing balance on accounts 36, 37, 63 and 68 (netted). Read-only; it is not a signed statement, check it before sending.

- 0.11-r10 — With the “Add PIT (appendix 4DF)” checkbox the program now also writes appendix 4DF J0510411 (accrued from the PIT register, paid from settlements, military levy). The file has not yet been checked in M.E.Doc; a person must check it before filing.

- 0.11-r9 — ESV → XML for M.E.Doc (draft): fill in the company and signatory details (JSON), choose Create XML and pick a folder: the program writes the main form J0500111 and appendix 1 J0510111 for the selected month (July 2026 onward). Import the files in M.E.Doc (File → Import → Import reports); add the appendix to the package with the main form. Ordinary employers only: sick leave and persons with disability need the verified_cases permission because M.E.Doc checks have not confirmed them yet. PIT (appendix 4DF) is not produced yet. A person must check and sign the report before filing.

- 0.11-r8 — Fix: the ESV check and the ESV statement by person now work when the register Amount field has six decimals, as in real 1C databases. Previously they showed a precision error on such databases. Amounts are summed in full precision and rounded to cents once per group.

- 0.11-r7 — Import now remembers which register columns are dimensions and resources (re-import the database: older files do not have this). In Reports → Registers set the To date and choose Balance or slice as of date: for an accumulation register with a movement type it shows the balance by dimensions (receipts minus expenses, zero-balance groups hidden); for an information register, the latest record of each set of dimensions. To archive stores the result.

- 0.11-r6 — ESV → PIT statement by person: for the month shows income and personal income tax accrued for each person and income type from the register, with a total; PIT Excel by person saves it to a workbook. Payment and remittance are not calculated here. These are control data, not Appendix 4DF and not a file for submission.

- 0.11-r5 — ESV section → Statement by person: for the month it shows each person's tax ID, records, accrued amount, base, contribution and top-up from the ESV register, with a total; Excel by person saves it to a workbook. These are register control data, not a tax report and not a file for M.E.Doc: the 2026 form code and XSD schema are not yet confirmed.

- 0.11-r4 — The archive also works for registers: in Reports → Registers, after Show, choose To archive. The current selection is stored (up to 10,000 rows and 500,000 cells), as in Excel. Viewing, Excel and removal work as for an account report.

- 0.11-r3 — In an account report or account analysis choose To archive. The report rows are stored in this database as a separate dated copy. Open it under Reports → Generated reports archive: totals do not change when entries change, and Excel (.xlsx) uses the stored rows without recalculation. After confirmation a copy can be removed; entries are not affected. This is a stored result, not a report submission. The archive moves together with the other own data of the database.

- 0.11-r2 — Reports → Standard accounting reports → Account analysis. Select the account and period, then generate. Expand each offsetting account to see its entries. Excel summary exports group totals and Excel (.xlsx) exports details. Both respect the search.

- 0.11-r1 — In an account or register report choose Save preset and enter a name. Open the preset in Reports to rerun it on current data in this database. Star a preset to move it to the top. After confirmation × removes only the settings. Results are not archived.

- 0.10-r10 — Reports → Report builder → Registers. Select an imported information or accumulation register and apply filters. Dated records support a period. Open a group to see its rows. In detail view Excel exports all filtered records up to 10,000 rows and 500,000 cells. Balances and latest values as of a date are not calculated.

- 0.10-r9 — Select the first account, press ＋ and select the next. The report includes pinned accounts and the current selection. Use × to unpin. Selecting a parent and its subaccount does not double turnover.

- 0.10-r8 — Click a subtotal to collapse or expand its entries. Excel includes collapsed rows.

- 0.10-r7 — Reports → Report builder → Account report. Open the company database, select dates and an account, optionally select a dimension such as counterparty, then generate. Choose columns, search, sort, group by month and open linked documents. Excel includes all filtered rows and the grand total without subtotals. Shorten the period above 50,000 rows.

- 0.10-r6 — Reports groups existing forms into 12 categories. Select an account in the trial balance to open its ledger. Empty categories are marked.

- 0.10-r5 — The list rejects duplicate resolved paths. Failed saves keep the previous list. Reconnect moved files manually.

**[0.10.3](v0.10.3.md) · Stable release**

Import creates a separate `.oblik` file. Changes there do not automatically update `1Cv8.1CD`. Close 1C and work on a separate copy. Never open the same database in both applications at once.

- 0.10-r3 — Before upgrading, back up `.oblik` and keep the original 1CD separately. Import compares the file’s SHA-256 before and after reading it. This takes extra time for large databases. Oblik checks again before writing or reversing a posting and saves a new fingerprint after success.
  If the database changed, stop. Keep both files, import a current copy of the 1CD under a new name and compare documents and balances. Older databases without a fingerprint and `.dt` imports remain readable, but writing to 1CD is blocked. Check for duplicates before transferring local data.
- 0.9-r9 — Posted KO-1 and KO-2 forms print from accounting records. You can view earlier manual edits separately. Compare the amount with postings in the document currency. Check the payer on both the KO-1 voucher and the receipt. An empty payer stays blank even if a counterparty exists. Check employee numbers on cash payroll sheets.

- A synthetic 1CD test verifies that a deletion mark on the company blocks transfer and unposting before backup.

- If the clock moves backwards, Oblik keeps the new 1C backup and one earlier backup.

- The 1C document picker shows the company or its ID if the name is missing.

- Before writing, each explicitly selected company ID must match exactly one active company in the 1C copy. Otherwise the entire batch stops.

- Each report line distinguishes newly added documents from those already in the 1C copy and shows the posting result separately.

- The 1C summary counts successful postings or reversals and skipped documents. If writing fails after backup, the error shows the backup path.

- If a selected document changes or is deleted before confirmation, Oblik stops the batch before opening the 1C file. Reopen the list and select again.

- Test versions run from 0.9-r1 through 0.9-r10, then 0.10-r1. GitHub run numbers remain in the build log.

- If a transfer to a 1C copy fails, Oblik reports the reason once and skips posting that document. Existing documents are checked before posting.

- Before posting to a 1C copy, supported header and line fields and row counts are compared. Mismatches are skipped. Existing documents are not overwritten.

- Select documents before posting or reversing in a 1C copy. Nothing is preselected. Oblik-only modules stay in Oblik. Verify the copy.

- Cash payroll uses the staff number when available. Complete blank fields before issue. The bank list remains separate.

- Posted KO-1 and KO-2 forms open from accounting data. Earlier edits remain available for review only. Editing and resetting are disabled.

- If data or the template changed after editing, select Show current data in print preview. Show my edits restores the saved view. Posted cash orders print from accounting data only.

- KO-1 and KO-2 check amounts in the document currency. KO-1 preserves an empty payer field. Windows 1CD tools are a separate release download.

**Test changes since v0.8.1. Use a separate copy of your data.**

- Starting a blank document is separate from creating one based on an existing record. Export checks fields and file structure. Acceptance of new documents in 1C still needs verification.
- Company selection in the trial balance carries into account cards and analytics. Choose currency, first sheet number and rows per sheet in the cash book and check voucher numbers for duplicates. A warning precedes a negative local-currency cash balance on payout.
- The timesheet flags days for review. Export the timesheet, social contributions review and pre-close balances to Excel. These reports create no entries and do not file returns. Check forms and calculations separately.

**Why are two voucher numbers identical?** Open Bank and cash → Cash book, select a start date and check numbers. Even for March alone this covers the full year, separately by company and voucher type. With 001, 1 and 4 you see two vouchers numbered 1 and a possible gap of 2–3. Click the number or date and compare the voucher with the paper copy. Numbers are never changed automatically.

## 🇩🇪 Deutsch

- 0.13 — Neu: Berichte → Waren und Materialien → „Bestände und Bewegungen“: Anfangs-, Zugangs-, Abgangs- und Endmenge und -wert je Artikel und Lager (Konten 20, 22, 28), mit Excel. Nur Lesen; Mengen verschiedener Artikel werden nicht summiert.

- 0.13 — Neu: „Druckformular“ in der Saldenabstimmung (dieselben Zeilen mit Unterschriftsfeldern) sowie Anfangs- und Endsaldo der gewählten Konten im Kontobericht und in der Kontenanalyse.

- 0.12-r7 — Korrektur: Beim Schreiben in 1CD werden Indexschlüssel jetzt so komprimiert wie von 1C. Zuvor meldete chdbfl nach dem Schreiben eine Inkonsistenz zwischen Daten und Indizes.

- 0.12-r6 — Korrektur: Kommentar und andere Texte unbegrenzter Länge eines in Oblik erfassten Belegs werden jetzt in die 1C-Kopie geschrieben. Die Ablehnung „Datenbank geändert“ hat keinen überflüssigen Vorspann mehr.

- 0.12-r4 — Die Schaltfläche „Excel (.xlsx)“ speichert dieselbe Abstimmung als Arbeitsmappe.

- 0.12-r3 — Berichte → Verrechnungen → Saldenabstimmung aus der Buchhaltung: Geschäftspartner und Zeitraum wählen, um Anfangssaldo, Belege mit Soll und Haben, Umsätze und Endsaldo der Konten 36, 37, 63 und 68 (verrechnet) zu sehen. Nur Lesen; keine unterzeichnete Abstimmung, vor dem Versand prüfen.

- 0.11-r10 — Mit dem Kontrollkästchen „Einkommensteuer hinzufügen (Anlage 4DF)“ erstellt das Programm nun auch Anlage 4DF J0510411 (berechnet aus dem Steuerregister, gezahlt aus den Verrechnungen, Militärabgabe). Die Datei ist in M.E.Doc noch nicht geprüft; vor der Einreichung muss eine Person sie prüfen.

- 0.11-r9 — ESV → XML für M.E.Doc (Entwurf): Unternehmens- und Unterzeichnerangaben (JSON) ausfüllen, XML erstellen wählen und einen Ordner angeben: Das Programm schreibt die Hauptform J0500111 und Anlage 1 J0510111 für den gewählten Monat (ab Juli 2026). Die Dateien in M.E.Doc importieren (Datei → Import → Berichte importieren); die Anlage zum Paket der Hauptform hinzufügen. Nur gewöhnliche Arbeitgeber: Krankengeld und Personen mit Behinderung benötigen die Freigabe verified_cases, weil M.E.Doc sie noch nicht bestätigt hat. Einkommensteuer (Anlage 4DF) erstellt das Programm noch nicht. Vor der Einreichung muss eine Person den Bericht prüfen und unterschreiben.

- 0.11-r8 — Korrektur: Die ESV-Prüfung und die ESV-Aufstellung nach Personen funktionieren jetzt auch, wenn das Betragsfeld des Registers sechs Nachkommastellen hat, wie in echten 1C-Datenbanken. Zuvor erschien dort ein Genauigkeitsfehler. Beträge werden voll genau summiert und je Gruppe einmal auf Cent gerundet.

- 0.11-r7 — Der Import merkt sich jetzt, welche Registerspalten Dimensionen und Ressourcen sind (Datenbank erneut importieren: ältere Dateien enthalten das nicht). Unter Berichte → Register das Datum „bis“ setzen und Saldo oder Stand zum Datum wählen: Bei einem Sammelregister mit Bewegungsart erscheint der Saldo je Dimensionen (Zugänge minus Abgänge, Gruppen mit Saldo null ausgeblendet), bei einem Informationsregister der letzte Eintrag je Dimensionskombination. Archivieren speichert das Ergebnis.

- 0.11-r6 — ESV → PIT-Aufstellung nach Personen: zeigt für den Monat je Person und Einkommensart das berechnete Einkommen und die berechnete Einkommensteuer aus dem Register samt Summe; PIT-Excel nach Personen speichert sie in eine Arbeitsmappe. Auszahlung und Abführung werden hier nicht berechnet. Das sind Kontrolldaten, keine Anlage 4DF und keine Datei zur Einreichung.

- 0.11-r5 — Bereich ESV → Aufstellung nach Personen: zeigt für den Monat je Person Steuernummer, Einträge, berechneten Betrag, Bemessungsgrundlage, Beitrag und Aufstockung aus dem ESV-Register samt Summe; Excel nach Personen speichert sie in eine Arbeitsmappe. Das sind Kontrolldaten des Registers, keine Steuermeldung und keine Datei für M.E.Doc: Formularcode und XSD-Schema für 2026 sind noch nicht bestätigt.

- 0.11-r4 — Das Archiv gilt auch für Register: Unter Berichte → Register nach Anzeigen Archivieren wählen. Die aktuelle Auswahl wird gespeichert (bis 10.000 Zeilen und 500.000 Zellen), wie bei Excel. Ansicht, Excel und Entfernen funktionieren wie beim Kontobericht.

- 0.11-r3 — Im Kontobericht oder in der Kontenanalyse Archivieren wählen. Die Berichtszeilen werden in dieser Datenbank als eigene Kopie mit Datum gespeichert. Unter Berichte → Archiv erstellter Berichte öffnen: Summen ändern sich bei späteren Buchungsänderungen nicht, und Excel (.xlsx) verwendet die gespeicherten Zeilen ohne Neuberechnung. Nach Bestätigung lässt sich eine Kopie entfernen; Buchungen bleiben unberührt. Das ist ein gespeichertes Ergebnis, keine Einreichung des Berichts. Das Archiv wird zusammen mit den übrigen eigenen Daten der Datenbank übertragen.

- 0.11-r2 — Berichte → Standardberichte der Buchhaltung → Kontenanalyse. Konto und Zeitraum wählen und Bericht erstellen. Gegenkonto für Buchungen aufklappen. Excel-Übersicht exportiert Gruppensummen, Excel (.xlsx) die Details. Beide berücksichtigen die Suche.

- 0.11-r1 — Im Konto- oder Registerbericht Variante speichern wählen und einen Namen eingeben. Unter Berichte erneut mit aktuellen Daten dieser Datenbank öffnen. Der Stern setzt die Variante nach oben. × entfernt nach Bestätigung nur die Einstellungen. Ergebnisse werden nicht archiviert.

- 0.10-r10 — Berichte → Berichtsdesigner → Register. Importiertes Informations- oder Sammelregister wählen und filtern. Bei datierten Einträgen ist ein Zeitraum möglich. Gruppe für Details öffnen. Excel erfasst in der Detailansicht alle gefilterten Einträge bis 10.000 Zeilen und 500.000 Zellen. Keine Berechnung von Salden oder letzten Werten zum Stichtag.

- 0.10-r9 — Erstes Konto wählen, ＋ drücken und das nächste wählen. Der Bericht umfasst angeheftete Konten und die aktuelle Auswahl. × löst die Markierung. Unterkonten werden nicht doppelt gezählt.

- 0.10-r8 — Klicken Sie auf eine Zwischensumme, um Buchungen ein- oder auszublenden. Excel enthält auch ausgeblendete Zeilen.

- 0.10-r7 — Berichte → Berichtsdesigner → Kontobericht. In der geöffneten Firmendatenbank Zeitraum, Konto und ggf. Analysedimension auswählen. Bericht erstellen, Spalten wählen, suchen, sortieren, nach Monat gruppieren und Belege öffnen. Excel enthält alle gefilterten Zeilen und die Gesamtsumme ohne Zwischensummen. Bei mehr als 50.000 Zeilen Zeitraum verkürzen.

- 0.10-r6 — Berichte bündelt vorhandene Formulare in 12 Gruppen. Wählen Sie ein Konto in der Saldenliste für das Kontoblatt. Leere Gruppen sind gekennzeichnet.

- 0.10-r5 — Doppelte aufgelöste Pfade werden abgelehnt. Bei Speicherfehlern bleibt die bisherige Liste erhalten. Verschobene Dateien manuell neu einbinden.

**[0.10.3](v0.10.3.md) · Stabile Version**

Der Import legt eine eigene Datei `.oblik` an. Änderungen darin aktualisieren `1Cv8.1CD` nicht automatisch. Schließen Sie 1C und arbeiten Sie mit einer separaten Kopie. Öffnen Sie die Datenbank nie gleichzeitig in beiden Programmen.

- 0.10-r3 — Sichern Sie vor dem Update die Datei `.oblik` und verwahren Sie die ursprüngliche 1CD getrennt. Der Import vergleicht die SHA-256-Prüfsumme vor und nach dem Lesen. Bei großen Dateien dauert das länger. Vor dem Schreiben oder Aufheben einer Buchung prüft Oblik die Datei erneut und speichert nach Erfolg die neue Prüfsumme.
  Bei geänderter Datenbank halten Sie an. Bewahren Sie beide Dateien auf, importieren Sie eine aktuelle 1CD-Kopie unter neuem Namen und vergleichen Sie Belege und Salden. Alte Datenbanken ohne Prüfsumme und `.dt`-Importe bleiben lesbar. Schreiben in 1CD ist dann gesperrt. Prüfen Sie vor der Übernahme eigener Daten auf Duplikate.
- 0.9-r9 — Gebuchte KO-1 und KO-2 werden aus den Buchungsdaten gedruckt. Frühere manuelle Änderungen lassen sich separat ansehen. Vergleichen Sie die Beträge in Belegwährung. Prüfen Sie den Einzahler auf KO-1 und Quittung. Ein leeres Feld wird nicht durch den Geschäftspartner ersetzt. Prüfen Sie die Personalnummern auf der Barauszahlungsliste.

- Ein Test mit einer künstlichen 1CD-Datei prüft, dass eine Löschmarkierung beim Unternehmen die Übertragung und die Aufhebung der Buchung vor der Sicherung stoppt.

- Auch nach dem Zurückstellen der Uhr bleiben die neue 1C-Sicherung und eine frühere Sicherung erhalten.

- Bei der Belegauswahl für 1C erscheint das Unternehmen oder bei fehlendem Namen seine ID.

- Vor dem Schreiben muss jede angegebene Unternehmens-ID in der 1C-Kopie genau einen aktiven Treffer haben. Sonst stoppt der gesamte Vorgang.

- Der Bericht unterscheidet neue und bereits vorhandene Belege in der 1C-Kopie und zeigt das Buchungsergebnis separat.

- Die 1C-Übersicht zählt Buchungen oder Stornos und übersprungene Belege. Bei Schreibfehlern nach der Sicherung erscheint der Sicherungspfad.

- Wird ein ausgewählter Beleg vor der Bestätigung geändert oder gelöscht, stoppt Oblik vor dem Öffnen der 1C-Datei. Öffnen Sie die Liste und wählen Sie erneut.

- Testversionen laufen von 0.9-r1 bis 0.9-r10, danach folgt 0.10-r1. GitHub-Laufnummern bleiben im Buildprotokoll.

- Bei Übertragungsfehlern meldet Oblik den Grund einmal und bucht den betroffenen Beleg nicht. Bereits vorhandene Belege werden vor der Buchung geprüft.

- Vor der Buchung in der 1C-Kopie werden unterstützte Kopf- und Positionsfelder sowie die Zeilenzahl verglichen. Abweichende Belege werden übersprungen. Kein Überschreiben.

- Vor Buchung oder Storno in einer 1C-Kopie Belege auswählen. Keine Vorauswahl. Interne Oblik-Module bleiben in Oblik. Kopie prüfen.

- Die Barauszahlungsliste zeigt die Personalnummer, sofern vorhanden. Leere Felder vor der Ausgabe ergänzen. Die Bankliste bleibt separat.

- Gebuchte KO-1- und KO-2-Belege öffnen sich mit den Buchungsdaten. Frühere Änderungen bleiben einsehbar. Bearbeiten und Zurücksetzen sind gesperrt.

- Bei Änderungen an Daten oder Vorlage wählen Sie in der Druckansicht „Aktuelle Daten anzeigen“. „Meine Änderungen anzeigen“ zeigt die gespeicherte Fassung. Gebuchte Kassenbelege werden nur aus Buchungsdaten gedruckt.

- KO-1 und KO-2 prüfen Beträge in der Belegwährung. Bei KO-1 bleibt ein leeres Einzahlerfeld leer. Die Windows-Tools für 1CD sind separat im Release verfügbar.

**Teständerungen seit v0.8.1. Nur mit einer separaten Datenkopie arbeiten.**

- Leere Belege und Belege auf Grundlage vorhandener Daten werden getrennt erstellt. Beim Export werden Felder und Dateistruktur geprüft. Die Übernahme neuer Belege in 1C ist noch zu prüfen.
- Die Unternehmensauswahl der Saldenliste gilt auch für Kontoblatt und Analyse. Im Kassenbuch lassen sich Währung, erste Blattnummer und Zeilenzahl wählen sowie doppelte Belegnummern finden. Bei negativem Kassenbestand in Landeswährung erscheint vor der Auszahlung ein Hinweis.
- Der Stundenzettel markiert zu prüfende Tage. Zeiterfassung, Beitragsprüfung und Salden vor dem Monatsabschluss lassen sich nach Excel exportieren. Keine Buchung oder Meldung erfolgt dadurch. Formulare und Berechnungen separat prüfen.

**Warum erscheint eine Nummer zweimal?** Unter Bank und Kasse das Kassenbuch öffnen, Startdatum wählen und Nummern prüfen. Auch bei einer Auswahl für März gilt das ganze Jahr je Unternehmen und Belegart. 001, 1 und 4 ergeben zweimal 1 und eine mögliche Lücke 2–3. Nummer oder Datum anklicken und mit dem Papierbeleg vergleichen. Die Nummern bleiben unverändert.

## 🇪🇸 Español

- 0.13 — Nuevo: Informes → Mercancías y materiales → «Existencias y movimientos»: cantidad e importe inicial, entradas, salidas y final por artículo y almacén (cuentas 20, 22, 28), con Excel. Solo lectura; no se suman cantidades de artículos distintos.

- 0.13 — Nuevo: «Formulario para imprimir» en la conciliación (las mismas líneas y espacios para firmas) y saldos inicial y final de las cuentas elegidas en el informe y el análisis de cuenta.

- 0.12-r7 — Corrección: al escribir en 1CD, las claves de índice se comprimen ahora como lo hace 1C. Antes, chdbfl señalaba una incoherencia entre datos e índices tras la escritura.

- 0.12-r6 — Corrección: el comentario y otros textos sin límite de longitud de un documento introducido en Oblik ahora se escriben en la copia de 1C. El rechazo «la base ha cambiado» ya no lleva un prefijo sobrante.

- 0.12-r4 — El botón «Excel (.xlsx)» guarda la misma conciliación en un libro.

- 0.12-r3 — Informes → Liquidaciones → Conciliación según la contabilidad: elija contraparte y período para ver el saldo inicial, los documentos con debe y haber, los movimientos y el saldo final de las cuentas 36, 37, 63 y 68 (neto). Solo lectura; no es un acta firmada, revísela antes de enviarla.

- 0.11-r10 — Con la casilla «Añadir IRPF (anexo 4DF)» el programa genera también el anexo 4DF J0510411 (devengado del registro del impuesto, pagado de las liquidaciones, contribución militar). El archivo aún no se ha comprobado en M.E.Doc; una persona debe revisarlo antes de presentarlo.

- 0.11-r9 — ESV → XML para M.E.Doc (borrador): rellene los datos de la empresa y del firmante (JSON), elija Crear XML y una carpeta: el programa escribe el formulario principal J0500111 y el anexo 1 J0510111 del mes elegido (julio de 2026 en adelante). Importe los archivos en M.E.Doc (Archivo → Importar → Importar informes); añada el anexo al paquete del formulario principal. Solo empleadores ordinarios: las bajas por enfermedad y las personas con discapacidad requieren el permiso verified_cases porque M.E.Doc aún no los ha confirmado. El IRPF (anexo 4DF) aún no se genera. Una persona debe revisar y firmar el informe antes de presentarlo.

- 0.11-r8 — Corrección: la verificación de ESV y el estado de ESV por persona ahora funcionan cuando el campo Importe del registro tiene seis decimales, como en las bases 1C reales. Antes mostraban un error de precisión. Los importes se suman con toda la precisión y se redondean a céntimos una vez por grupo.

- 0.11-r7 — La importación ahora recuerda qué columnas del registro son dimensiones y recursos (importe de nuevo la base: los archivos antiguos no lo contienen). En Informes → Registros indique la fecha «hasta» y elija Saldo o corte a la fecha: en un registro de acumulación con tipo de movimiento muestra el saldo por dimensiones (entradas menos salidas, sin grupos con saldo cero); en un registro de información, el último registro de cada combinación de dimensiones. Al archivo guarda el resultado.

- 0.11-r6 — ESV → Estado de IRPF por persona: muestra para el mes el ingreso y el IRPF devengados por persona y tipo de ingreso según el registro, con total; Excel de IRPF por persona lo guarda en un libro. Aquí no se calculan pagos ni transferencias. Son datos de control, no el anexo 4DF ni un archivo para presentar.

- 0.11-r5 — Sección ESV → Estado por persona: muestra para el mes el NIF, los registros, lo devengado, la base, la cuota y el complemento de cada persona según el registro ESV, con total; Excel por persona lo guarda en un libro. Son datos de control del registro, no una declaración fiscal ni un archivo para M.E.Doc: el código de formulario y el esquema XSD de 2026 aún no están confirmados.

- 0.11-r4 — El archivo también sirve para registros: en Informes → Registros, tras Mostrar, elija Al archivo. Se guarda la selección actual (hasta 10 000 filas y 500 000 celdas), como en Excel. Consulta, Excel y eliminación funcionan igual que en el informe de cuenta.

- 0.11-r3 — En un informe de cuenta o en el análisis de cuenta elija Al archivo. Las filas del informe se guardan en esta base como una copia independiente con fecha. Ábrala en Informes → Archivo de informes generados: los totales no cambian si se modifican los asientos y Excel (.xlsx) usa las filas guardadas sin recalcular. Tras confirmar se puede eliminar una copia; los asientos no se tocan. Es un resultado guardado, no una presentación del informe. El archivo se traslada junto con los demás datos propios de la base.

- 0.11-r2 — Informes → Informes contables estándar → Análisis de cuenta. Elija cuenta y período y genere el informe. Despliegue la contrapartida para ver los asientos. Resumen de Excel exporta totales de grupo y Excel (.xlsx) los detalles. Ambos respetan la búsqueda.

- 0.11-r1 — En un informe de cuenta o registro elija Guardar variante y escriba un nombre. Ábrala en Informes para consultar los datos actuales de esta base. La estrella la coloca arriba. Tras confirmar, × elimina solo los ajustes. Los resultados no se archivan.

- 0.10-r10 — Informes → Generador de informes → Registros. Elija un registro importado de información o acumulación y aplique filtros. Puede elegir un período si hay fechas. Abra un grupo para ver sus filas. Excel exporta el detalle filtrado hasta 10 000 filas y 500 000 celdas. No se calculan saldos ni últimos valores a una fecha.

- 0.10-r9 — Elija la primera cuenta, pulse ＋ y elija la siguiente. Se incluyen las cuentas fijadas y la actual. Use × para desfijar. Las subcuentas no se cuentan dos veces.

- 0.10-r8 — Pulse el subtotal para plegar o desplegar los asientos. Excel incluye las filas plegadas.

- 0.10-r7 — Informes → Generador de informes → Informe de cuenta. En la base de la empresa elija período, cuenta y dimensión opcional. Genere el informe, elija columnas, busque, ordene, agrupe por mes y abra documentos vinculados. Excel incluye todas las filas filtradas y el total sin subtotales. Reduzca el período si supera las 50 000 filas.

- 0.10-r6 — Informes reúne los formularios en 12 grupos. Seleccione una cuenta en el balance para abrir su ficha. Se indican los grupos vacíos.

- 0.10-r5 — Se rechazan las rutas duplicadas tras resolverlas. Si falla el guardado, se conserva la lista anterior. Vuelva a conectar manualmente los archivos movidos.

**[0.10.3](v0.10.3.md) · Versión estable**

La importación crea un archivo `.oblik` independiente. Los cambios no actualizan automáticamente `1Cv8.1CD`. Cierre 1C y trabaje con una copia separada. Nunca abra la misma base en ambas aplicaciones a la vez.

- 0.10-r3 — Antes de actualizar, haga una copia de `.oblik` y conserve aparte el 1CD original. La importación compara el SHA-256 antes y después de leer el archivo. En bases grandes lleva más tiempo. Oblik vuelve a comprobarlo antes de escribir o anular una contabilización y guarda la nueva huella si la operación termina correctamente.
  Si la base cambió, deténgase. Conserve ambos archivos, importe una copia actual de 1CD con otro nombre y coteje documentos y saldos. Las bases antiguas sin huella y las importaciones `.dt` se pueden consultar, pero se bloquea la escritura en 1CD. Compruebe posibles duplicados antes de transferir datos propios.
- 0.9-r9 — Los formularios KO-1 y KO-2 contabilizados se imprimen con los datos contables. Las ediciones anteriores se consultan aparte. Compare los importes en la moneda del documento. Compruebe el pagador tanto en el KO-1 como en el recibo. Si está vacío, no se sustituye por la contraparte. Revise los números de empleado en la nómina en efectivo.

- Una prueba con un archivo 1CD simulado verifica que una empresa marcada para eliminar bloquea el envío y la anulación del registro antes de crear la copia de seguridad.

- Si se atrasa el reloj, se conserva la nueva copia de seguridad de 1C y una anterior.

- El selector de documentos para 1C muestra la empresa o su ID si falta el nombre.

- Antes de guardar, cada ID de empresa indicado debe tener una única coincidencia activa en la copia de 1C. De lo contrario, se detiene todo el lote.

- El informe distingue los documentos nuevos de los existentes en la copia de 1C y muestra aparte el resultado de contabilización.

- El resumen de 1C indica las contabilizaciones o anulaciones realizadas y los documentos omitidos. Si falla la escritura tras crear la copia, se muestra su ruta.

- Si cambia o se elimina un documento seleccionado antes de confirmar, Oblik detiene el lote antes de abrir el archivo 1C. Vuelva a elegir los documentos.

- Las versiones de prueba van de 0.9-r1 a 0.9-r10 y siguen con 0.10-r1. Los números de ejecución de GitHub quedan en el registro.

- Si falla la transferencia a una copia de 1C, Oblik indica el motivo una vez y no contabiliza ese documento. Los documentos existentes se revisan antes de contabilizarlos.

- Antes de contabilizar en la copia de 1C se comparan los campos admitidos de cabecera y detalle y el número de líneas. Se omiten los documentos con diferencias sin sobrescribirlos.

- Seleccione documentos antes de contabilizar o anular en una copia de 1C. Sin selección inicial. Los módulos internos quedan en Oblik. Verifique la copia.

- La nómina en efectivo usa el número de empleado si consta. Complete los campos vacíos antes de emitirla. La lista bancaria se mantiene aparte.

- Los comprobantes KO-1 y KO-2 contabilizados muestran los datos contables. Los cambios anteriores se pueden consultar, pero no editar ni borrar.

- Si cambiaron los datos o la plantilla, pulse «Mostrar datos actuales» en la vista de impresión. «Mostrar mis cambios» recupera la vista guardada. Los comprobantes de caja contabilizados solo se imprimen con datos contables.

- KO-1 y KO-2 verifican los importes en la moneda del documento. KO-1 conserva vacío el campo del pagador si no se indicó. Las herramientas 1CD para Windows se descargan por separado.

**Cambios de prueba desde v0.8.1. Utilice una copia independiente de los datos.**

- Crear un documento vacío y basarlo en otro son acciones distintas. Se comprueban los campos y la estructura del archivo antes de exportar. Falta confirmar la aceptación de documentos nuevos en 1C.
- La empresa del balance se mantiene en la ficha y el análisis. El libro de caja permite elegir moneda, número inicial y filas por hoja y detectar números repetidos. El programa avisa si un pago deja saldo negativo en moneda nacional.
- El parte señala días para revisar. Exporte a Excel el parte, la revisión de cotizaciones y los saldos antes del cierre. No se generan asientos ni se envían declaraciones. Revise formularios y cálculos por separado.

**¿Por qué se repite un número?** En Banco y caja abra el libro de caja, elija la fecha inicial y revise los números. Aunque elija marzo se comprueba todo el año por empresa y tipo. Con 001, 1 y 4 aparecen dos números 1 y un posible salto 2–3. Pulse el número o la fecha y compare con el papel. No se renumera.

## 🇫🇷 Français

- 0.13 — Nouveau : Rapports → Marchandises et matériaux → « Stocks et mouvements » : quantité et montant d’ouverture, entrées, sorties et clôture par article et entrepôt (comptes 20, 22, 28), avec Excel. Lecture seule ; les quantités d’articles différents ne sont pas additionnées.

- 0.13 — Nouveau : « Formulaire imprimable » dans le rapprochement (mêmes lignes et zones de signature) et soldes d’ouverture et de clôture des comptes choisis dans le rapport et l’analyse de compte.

- 0.12-r7 — Correction : lors de l’écriture dans 1CD, les clés d’index sont désormais compressées comme le fait 1C. Auparavant, chdbfl signalait une incohérence entre données et index après l’écriture.

- 0.12-r6 — Correction : le commentaire et les autres textes sans limite de longueur d’une pièce saisie dans Oblik sont désormais écrits dans la copie 1C. Le refus « la base a changé » n’a plus de préfixe superflu.

- 0.12-r4 — Le bouton « Excel (.xlsx) » enregistre le même rapprochement dans un classeur.

- 0.12-r3 — Rapports → Règlements → Rapprochement d’après la comptabilité : choisissez un tiers et une période pour voir le solde d’ouverture, les pièces au débit et au crédit, les mouvements et le solde de clôture des comptes 36, 37, 63 et 68 (compensé). Lecture seule ; ce n’est pas un document signé, vérifiez avant envoi.

- 0.11-r10 — Avec la case « Ajouter l’impôt sur le revenu (annexe 4DF) », le programme produit aussi l’annexe 4DF J0510411 (calculé d’après le registre de l’impôt, payé d’après les règlements, prélèvement militaire). Le fichier n’est pas encore vérifié dans M.E.Doc ; une personne doit le contrôler avant le dépôt.

- 0.11-r9 — ESV → XML pour M.E.Doc (brouillon) : renseignez les coordonnées de l’entreprise et du signataire (JSON), choisissez Créer le XML et un dossier : le programme écrit le formulaire principal J0500111 et l’annexe 1 J0510111 du mois choisi (à partir de juillet 2026). Importez les fichiers dans M.E.Doc (Fichier → Importer → Importer des rapports) ; ajoutez l’annexe au paquet du formulaire principal. Employeurs ordinaires uniquement : les arrêts maladie et les personnes en situation de handicap exigent l’autorisation verified_cases, car M.E.Doc ne les a pas encore confirmés. L’impôt sur le revenu (annexe 4DF) n’est pas encore produit. Une personne doit vérifier et signer le rapport avant le dépôt.

- 0.11-r8 — Correction : le contrôle ESV et l’état ESV par personne fonctionnent désormais quand le champ Montant du registre a six décimales, comme dans les vraies bases 1C. Auparavant, une erreur de précision s’affichait. Les montants sont additionnés en pleine précision et arrondis au centime une fois par groupe.

- 0.11-r7 — L’import mémorise désormais quelles colonnes d’un registre sont des dimensions et des ressources (réimportez la base : les anciens fichiers ne l’ont pas). Dans Rapports → Registres, indiquez la date « au » et choisissez Solde ou coupe à la date : pour un registre de cumul avec type de mouvement, le solde par dimensions (entrées moins sorties, groupes à solde nul masqués) ; pour un registre d’informations, le dernier enregistrement de chaque combinaison de dimensions. Archiver conserve le résultat.

- 0.11-r6 — ESV → État de l’impôt sur le revenu par personne : affiche pour le mois le revenu et l’impôt calculés par personne et type de revenu d’après le registre, avec un total ; Excel de l’impôt par personne l’enregistre dans un classeur. Paiement et reversement ne sont pas calculés ici. Ce sont des données de contrôle, pas l’annexe 4DF ni un fichier à déposer.

- 0.11-r5 — Section ESV → État par personne : affiche pour le mois, par personne, le numéro fiscal, les écritures, le montant calculé, la base, la cotisation et le complément du registre ESV, avec un total ; Excel par personne l’enregistre dans un classeur. Ce sont des données de contrôle du registre, pas une déclaration fiscale ni un fichier pour M.E.Doc : le code de formulaire et le schéma XSD de 2026 ne sont pas encore confirmés.

- 0.11-r4 — Les archives fonctionnent aussi pour les registres : dans Rapports → Registres, après Afficher, choisissez Archiver. La sélection actuelle est enregistrée (jusqu’à 10 000 lignes et 500 000 cellules), comme pour Excel. Consultation, Excel et retrait fonctionnent comme pour un rapport par compte.

- 0.11-r3 — Dans un rapport par compte ou l’analyse de compte, choisissez Archiver. Les lignes du rapport sont enregistrées dans cette base comme un exemplaire distinct et daté. Ouvrez-le dans Rapports → Archives des rapports générés : les totaux ne changent pas si les écritures sont modifiées, et Excel (.xlsx) utilise les lignes enregistrées sans recalcul. Après confirmation, un exemplaire peut être retiré ; les écritures ne sont pas touchées. C’est un résultat conservé, pas un dépôt de déclaration. Les archives sont transférées avec les autres données propres de la base.

- 0.11-r2 — Rapports → Rapports comptables standard → Analyse de compte. Choisissez le compte et la période puis générez le rapport. Dépliez chaque compte de contrepartie pour voir les écritures. Synthèse Excel exporte les totaux par groupe et Excel (.xlsx) le détail. Les deux tiennent compte de la recherche.

- 0.11-r1 — Dans un rapport par compte ou registre, choisissez Enregistrer la variante et donnez-lui un nom. Rouvrez-la dans Rapports pour consulter les données actuelles de cette base. L’étoile la place en tête. Après confirmation, × retire seulement les paramètres. Les résultats ne sont pas archivés.

- 0.10-r10 — Rapports → Créateur de rapports → Registres. Choisissez un registre importé d’informations ou de cumul et filtrez les lignes. La période est disponible pour les lignes datées. Ouvrez un groupe pour voir le détail. Excel exporte le détail filtré dans la limite de 10 000 lignes et 500 000 cellules. Les soldes et dernières valeurs à une date ne sont pas calculés.

- 0.10-r9 — Choisissez le premier compte, cliquez sur ＋ puis choisissez le suivant. Les comptes épinglés et le compte courant sont inclus. Cliquez sur × pour détacher un compte. Les sous-comptes ne sont pas comptés deux fois.

- 0.10-r8 — Cliquez sur le sous-total pour masquer ou afficher les écritures. Excel inclut les lignes masquées.

- 0.10-r7 — Rapports → Créateur de rapports → Rapport par compte. Dans la base de la société, choisissez la période, le compte et éventuellement un axe analytique. Générez le rapport, choisissez les colonnes, recherchez, triez, groupez par mois et ouvrez les pièces liées. Excel reprend les lignes filtrées et le total général sans sous-totaux. Réduisez la période au-delà de 50 000 lignes.

- 0.10-r6 — Rapports rassemble les formulaires en 12 groupes. Sélectionnez un compte dans la balance pour ouvrir sa fiche. Les groupes vides sont signalés.

- 0.10-r5 — Les chemins identiques après résolution sont refusés. En cas d’échec de l’enregistrement, la liste précédente est conservée. Reconnectez manuellement les fichiers déplacés.

**[0.10.3](v0.10.3.md) · Version stable**

L’import crée un fichier `.oblik` distinct. Les changements ne mettent pas automatiquement à jour `1Cv8.1CD`. Fermez 1C et travaillez sur une copie séparée. N’ouvrez jamais la même base dans les deux applications à la fois.

- 0.10-r3 — Avant la mise à jour, sauvegardez `.oblik` et conservez le fichier 1CD d’origine à part. L’import compare les empreintes SHA-256 avant et après lecture. Cette étape prend du temps sur les grandes bases. Oblik vérifie le fichier avant toute écriture ou annulation de validation et enregistre la nouvelle empreinte en cas de succès.
  Si la base a changé, arrêtez-vous. Conservez les deux fichiers, importez une copie récente du fichier 1CD sous un autre nom et comparez pièces et soldes. Les anciennes bases sans empreinte et les imports `.dt` restent consultables, mais l’écriture dans 1CD est bloquée. Recherchez les doublons avant de transférer vos données.
- 0.9-r9 — Les pièces KO-1 et KO-2 validées sont imprimées à partir des données comptables. Les modifications manuelles antérieures restent consultables séparément. Comparez les montants dans la devise de la pièce. Vérifiez le nom du déposant sur le KO-1 et le reçu. Le tiers ne remplace pas un déposant absent. Vérifiez les matricules sur la feuille de paie en espèces.

- Un test sur un fichier 1CD fictif vérifie qu’une entreprise marquée pour suppression bloque le transfert et la dévalidation avant la sauvegarde.

- Même si l’horloge est retardée, la nouvelle sauvegarde 1C et une sauvegarde précédente sont conservées.

- La sélection des documents pour 1C affiche l’entreprise ou son identifiant si le nom manque.

- Avant toute écriture, chaque identifiant d’entreprise renseigné doit correspondre à une seule entreprise active dans la copie 1C. Sinon, le lot entier est bloqué.

- Le rapport distingue les documents ajoutés de ceux déjà présents dans la copie 1C et indique séparément le résultat de la comptabilisation.

- Le bilan 1C indique les validations ou annulations réussies et les documents ignorés. En cas d’échec après sauvegarde, son chemin est affiché.

- Si un document sélectionné est modifié ou supprimé avant confirmation, Oblik arrête le lot avant d’ouvrir le fichier 1C. Rouvrez la liste et refaites la sélection.

- Les versions de test vont de 0.9-r1 à 0.9-r10, puis passent à 0.10-r1. Les numéros d’exécution GitHub restent dans le journal.

- En cas d’échec du transfert dans la copie 1C, Oblik indique le motif une seule fois et ne comptabilise pas le document concerné. Les documents existants sont vérifiés avant comptabilisation.

- Avant la comptabilisation dans la copie 1C, les champs pris en charge de l’en-tête et des lignes ainsi que le nombre de lignes sont comparés. Les documents divergents sont ignorés sans écrasement.

- Sélectionnez les documents avant validation ou annulation dans une copie 1C. Aucune présélection. Les modules internes restent dans Oblik. Vérifiez la copie.

- Le bordereau en espèces utilise le matricule si disponible. Remplissez les champs vides avant émission. La liste bancaire reste distincte.

- Les bons KO-1 et KO-2 comptabilisés affichent les données comptables. Les modifications antérieures restent consultables sans possibilité de les modifier ni de les supprimer.

- Si les données ou le modèle ont changé, choisissez « Afficher les données actuelles » dans l’aperçu. « Afficher mes modifications » rétablit la vue enregistrée. Seules les données comptables sont imprimées pour les bons de caisse comptabilisés.

- KO-1 et KO-2 vérifient les montants dans la devise du document. KO-1 conserve le champ du payeur vide si aucun nom n’est saisi. Les outils 1CD pour Windows sont disponibles séparément.

**Changements en test depuis v0.8.1. Travaillez sur une copie distincte des données.**

- Créer une pièce vierge et partir d’une pièce existante sont deux actions distinctes. Les champs et la structure du fichier sont contrôlés avant export. La prise en charge des nouvelles pièces dans 1C reste à vérifier.
- Le choix de l’entreprise dans la balance est repris dans la fiche et l’analyse. Le livre de caisse permet de choisir la devise, le premier numéro de feuille et le nombre de lignes et de repérer les numéros en double. Une alerte signale tout paiement entraînant un solde négatif en monnaie nationale.
- La feuille de temps signale les jours à vérifier. Exportez vers Excel les pointages, le contrôle des cotisations et les soldes avant clôture. Aucune écriture ni déclaration automatique. Vérifiez séparément les formulaires et calculs.

**Pourquoi un numéro apparaît-il deux fois ?** Dans Banque et caisse, ouvrez le livre de caisse, choisissez une date de début et vérifiez les numéros. Même pour mars, le contrôle porte sur l’année entière par entreprise et type de pièce. Avec 001, 1 et 4, le 1 apparaît deux fois et 2–3 pourraient manquer. Cliquez sur le numéro ou la date et comparez avec le papier. Aucune renumérotation.

## 🇰🇷 한국어

- 0.13 — 새 기능: 보고서 → 상품 및 자재 → ‘재고 잔액 및 이동’: 품목·창고별 기초, 입고, 출고, 기말 수량과 금액(계정 20, 22, 28), Excel 저장. 읽기 전용이며 서로 다른 품목의 수량은 합산하지 않습니다.

- 0.13 — 새 기능: 대사표의 ‘인쇄 양식’(같은 행과 서명란), 계정 보고서와 계정 분석에서 선택한 계정의 기초·기말 잔액.

- 0.12-r7 — 수정: 1CD에 기록할 때 인덱스 키를 이제 1C와 같은 방식으로 압축합니다. 이전에는 기록 후 chdbfl이 데이터와 인덱스의 불일치를 보고했습니다.

- 0.12-r6 — 수정: Oblik에서 입력한 문서의 설명 등 길이 제한 없는 텍스트가 이제 1C 복사본에 기록됩니다. ‘데이터베이스가 변경됨’ 거부 메시지의 불필요한 접두어를 없앴습니다.

- 0.12-r4 — ‘Excel (.xlsx)’ 버튼은 같은 대사표를 통합 문서로 저장합니다.

- 0.12-r3 — 보고서 → 정산 → 장부 기준 대사표: 거래처와 기간을 선택하면 계정 36, 37, 63, 68의 기초 잔액, 문서별 차변과 대변, 거래액, 기말 잔액(상계)을 봅니다. 읽기 전용이며 서명된 문서가 아니므로 보내기 전에 확인하세요.

- 0.11-r10 — “소득세 추가(부록 4DF)” 체크박스를 선택하면 부록 4DF J0510411(소득세 등록부의 발생액, 정산의 지급액, 군사 부담금)도 만듭니다. 이 파일은 아직 M.E.Doc에서 검증되지 않았으므로 제출 전에 사람이 확인해야 합니다.

- 0.11-r9 — ESV → M.E.Doc용 XML(초안): 회사와 서명자 정보를 JSON으로 입력하고 XML 만들기를 눌러 폴더를 선택하세요. 프로그램이 선택한 달(2026년 7월 이후)의 주 양식 J0500111과 부록 1 J0510111을 저장합니다. M.E.Doc에서 파일 → 가져오기 → 보고서 가져오기로 파일을 가져오고, 부록은 주 양식과 같은 묶음에 추가하세요. 일반 고용주만 지원합니다. 병가와 장애인은 아직 M.E.Doc에서 확인되지 않아 verified_cases 허용이 필요합니다. 소득세(부록 4DF)는 아직 만들지 않습니다. 제출 전에 사람이 보고서를 검토하고 서명해야 합니다.

- 0.11-r8 — 수정: 레지스터의 금액 필드가 실제 1C 데이터베이스처럼 소수점 여섯 자리여도 ESV 점검과 개인별 ESV 명세가 작동합니다. 이전에는 이런 데이터베이스에서 정밀도 오류가 표시되었습니다. 금액은 전체 정밀도로 합산하고 그룹마다 한 번 센트 단위로 반올림합니다.

- 0.11-r7 — 가져오기가 이제 레지스터 열 중 차원과 리소스를 기억합니다(데이터베이스를 다시 가져오세요. 이전 파일에는 없습니다). 보고서 → 레지스터에서 종료일을 지정하고 기준일 잔액 또는 시점 조회를 선택하세요. 이동 유형이 있는 누적 레지스터는 차원별 잔액(입고 빼기 출고, 잔액 0 그룹 제외)을, 정보 레지스터는 차원 조합별 최신 기록을 보여 줍니다. 보관함에 저장으로 결과를 보관합니다.

- 0.11-r6 — ESV → 개인별 소득세 명세: 해당 월의 레지스터에서 개인 및 소득 유형별 발생 소득과 소득세를 합계와 함께 표시하며, 개인별 소득세 Excel로 통합 문서에 저장합니다. 지급과 납부는 여기서 계산하지 않습니다. 점검용 데이터이며 부록 4DF나 제출 파일이 아닙니다.

- 0.11-r5 — ESV 메뉴 → 개인별 명세: 해당 월의 ESV 레지스터에서 개인별 납세자 번호, 기록 수, 발생액, 기준액, 분담금, 추가 납부액을 합계와 함께 표시하며, 개인별 Excel로 통합 문서에 저장합니다. 레지스터 점검용 데이터이며 세무 보고서나 M.E.Doc용 파일이 아닙니다. 2026년 양식 코드와 XSD 스키마는 아직 확인되지 않았습니다.

- 0.11-r4 — 보관함은 레지스터에도 사용할 수 있습니다. 보고서 → 레지스터에서 표시 후 보관함에 저장을 누르세요. 현재 선택 항목이 Excel과 같이 최대 10,000행 및 500,000셀까지 저장됩니다. 보기, Excel, 삭제는 계정 보고서와 같습니다.

- 0.11-r3 — 계정 보고서 또는 계정 분석에서 보관함에 저장을 누르세요. 보고서 행이 이 데이터베이스에 날짜가 있는 별도 사본으로 저장됩니다. 보고서 → 생성된 보고서 보관함에서 열면 분개가 바뀌어도 합계는 변하지 않고, Excel (.xlsx)은 저장된 행을 다시 계산하지 않고 사용합니다. 확인 후 사본을 삭제할 수 있으며 분개에는 영향이 없습니다. 이는 저장된 결과이며 보고서 제출이 아닙니다. 보관함은 데이터베이스의 다른 고유 데이터와 함께 이전됩니다.

- 0.11-r2 — 보고서 → 표준 회계 보고서 → 계정 분석. 계정과 기간을 선택하고 보고서를 생성하세요. 상대 계정을 펼치면 분개가 표시됩니다. Excel 요약은 그룹 합계를, Excel (.xlsx)은 상세 행을 내보냅니다. 둘 다 검색 조건을 적용합니다.

- 0.11-r1 — 계정 또는 레지스터 보고서에서 설정 저장을 누르고 이름을 입력하세요. 보고서 메뉴에서 다시 열면 해당 데이터베이스의 최신 데이터로 계산합니다. 별표를 누르면 위에 표시됩니다. ×는 확인 후 설정만 삭제합니다. 결과는 보관되지 않습니다.

- 0.10-r10 — 보고서 → 보고서 작성기 → 레지스터. 가져온 정보 또는 누적 레지스터에서 필터를 적용하세요. 날짜가 있으면 기간을 지정할 수 있습니다. 그룹을 열면 상세 행이 표시됩니다. 상세 보기에서 Excel로 최대 10,000행 및 500,000셀까지 내보냅니다. 기준일 잔액이나 최종 값은 계산하지 않습니다.

- 0.10-r9 — 첫 계정을 선택하고 ＋를 누른 뒤 다음 계정을 선택하세요. 고정한 계정과 현재 계정이 포함됩니다. ×로 고정을 해제합니다. 하위 계정은 중복 집계되지 않습니다.

- 0.10-r8 — 소계를 클릭하면 분개를 접거나 펼칠 수 있습니다. Excel에는 접힌 행도 포함됩니다.

- 0.10-r7 — 보고서 → 보고서 작성기 → 계정 보고서. 회사 데이터베이스에서 기간, 계정 및 필요한 분석 항목을 선택한 후 보고서를 생성하세요. 열 선택, 검색, 정렬, 월별 그룹화 및 연결 문서 열기를 지원합니다. Excel에는 소계 없이 필터링한 모든 행과 총계가 포함됩니다. 50,000행을 초과하면 기간을 줄이세요.

- 0.10-r6 — 보고서 메뉴에는 12개 그룹이 있습니다. 시산표에서 계정을 선택하면 원장이 열립니다. 빈 그룹은 별도로 표시됩니다.

- 0.10-r5 — 경로를 확인한 후 중복 경로를 거부합니다. 저장에 실패하면 기존 목록이 유지됩니다. 이동한 파일은 수동으로 다시 연결하세요.

**[0.10.3](v0.10.3.md) · 안정 버전**

가져오면 별도의 `.oblik` 파일이 생성됩니다. 여기서 수정해도 `1Cv8.1CD`가 자동으로 갱신되지는 않습니다. 1C를 종료하고 별도 사본으로 작업하세요. 두 프로그램에서 같은 데이터베이스를 동시에 열지 마세요.

- 0.10-r3 — 업데이트 전에 `.oblik`을 백업하고 원본 1CD를 따로 보관하세요. 가져오기 전후에 파일의 SHA-256을 비교하므로 큰 파일은 시간이 더 걸립니다. Oblik은 기록 또는 전기 취소 전에 다시 확인하고 성공하면 새 지문을 저장합니다.
  데이터베이스가 변경되었다면 작업을 중단하세요. 두 파일을 보관한 뒤 최신 1CD 사본을 새 이름으로 가져와 문서와 잔액을 대조하세요. 지문이 없는 이전 데이터베이스와 `.dt`로 가져온 자료는 조회할 수 있지만 1CD에 쓸 수 없습니다. 자체 데이터를 옮기기 전에 중복을 확인하세요.
- 0.9-r9 — 전기된 KO-1과 KO-2는 회계 데이터로 인쇄됩니다. 이전 수동 수정본은 따로 볼 수 있습니다. 문서 통화 기준으로 분개 금액과 대조하세요. KO-1과 영수증의 입금자를 모두 확인하세요. 입금자가 비어 있어도 거래처 이름으로 대체하지 않습니다. 현금 급여 지급 명세서의 사번도 확인하세요.

- 모의 1CD 파일로 삭제 표시된 회사의 전송과 전기 취소가 백업 전에 차단되는지 확인합니다.

- 시계를 뒤로 조정해도 새 1C 백업과 이전 백업 하나를 유지합니다.

- 1C 문서 선택 시 회사 이름이 없으면 회사 ID가 표시됩니다. 이름이 있으면 회사 이름이 표시됩니다.

- 기록 전에 지정한 각 회사 ID가 1C 사본의 활성 회사 하나와 일치해야 합니다. 그렇지 않으면 전체 작업이 중단됩니다.

- 보고서에서 1C 사본의 신규 문서와 기존 문서를 구분하고 전기 결과를 별도로 표시합니다.

- 1C 요약에는 성공한 전기 또는 취소 건수와 건너뛴 문서 수가 표시됩니다. 백업 후 기록 실패 시 백업 경로가 표시됩니다.

- 확인 전에 선택한 문서가 변경되거나 삭제되면 1C 파일을 열기 전에 전송을 중단합니다. 목록을 다시 열고 선택하세요.

- 테스트 버전은 0.9-r1부터 0.9-r10까지 진행한 후 0.10-r1로 이어집니다. GitHub 실행 번호는 빌드 로그에 남습니다.

- 1C 사본으로 전송하지 못하면 이유를 한 번 표시하고 해당 문서의 전기를 건너뜁니다. 기존 문서는 전기 전에 확인합니다.

- 1C 사본에 전기하기 전에 지원되는 헤더와 명세 필드 및 행 수를 비교합니다. 차이가 있는 문서는 건너뛰며 기존 문서를 덮어쓰지 않습니다.

- 1C 사본에서 전기 또는 취소하기 전에 문서를 선택하세요. 기본 선택은 없습니다. 내부 모듈은 Oblik에 남습니다. 사본을 확인하세요.

- 현금 지급 명세서에는 가능한 경우 사번이 표시됩니다. 발행 전에 빈 항목을 채우세요. 은행 목록은 별도입니다.

- 전기된 KO-1 및 KO-2는 회계 데이터로 열립니다. 이전 수정 사항은 조회만 가능하며 편집하거나 초기화할 수 없습니다.

- 데이터나 양식이 변경되면 인쇄 화면에서 ‘현재 데이터 보기’를 누르세요. ‘내 수정 사항 보기’로 저장된 화면으로 돌아갑니다. 전기된 현금 전표는 회계 데이터로만 인쇄됩니다.

- KO-1과 KO-2는 문서 통화로 금액을 확인합니다. KO-1은 입금자 빈칸을 유지합니다. Windows용 1CD 도구는 릴리스에서 별도로 다운로드할 수 있습니다.

**v0.8.1 이후 테스트 변경 사항입니다. 데이터의 별도 복사본만 사용하세요.**

- 빈 문서 작성과 기존 문서 기반 작성을 분리했습니다. 내보내기 전에 필드와 파일 구조를 확인합니다. 1C에서 새 문서를 정상적으로 처리하는지는 추가 확인이 필요합니다.
- 시산표의 회사 선택이 계정 카드와 분석에도 적용됩니다. 현금출납부에서 통화, 첫 장 번호, 장당 행 수를 선택하고 중복 전표 번호를 찾을 수 있습니다. 지급으로 자국 통화 잔액이 음수가 되면 경고합니다.
- 근태표에 확인할 날짜를 표시합니다. 근태표, 사회보험료 대조, 월 마감 전 잔액을 Excel로 내보낼 수 있습니다. 분개나 신고는 자동으로 수행되지 않습니다. 서식과 계산을 별도로 확인하세요.

**번호가 왜 두 번 나타나나요?** 은행 및 현금에서 현금출납부를 열고 시작일을 선택한 뒤 번호를 확인합니다. 3월만 선택해도 해당 연도 전체를 회사와 전표 유형별로 확인합니다. 001, 1, 4라면 1이 두 번이고 2~3은 누락 가능성이 있습니다. 번호나 날짜를 눌러 원본과 대조하세요. 자동으로 번호를 바꾸지 않습니다.

## 🇯🇵 日本語

- 0.13 — 新機能：レポート → 商品・材料 → 「在庫の残高と増減」：品目・倉庫ごとの期首・入庫・出庫・期末の数量と金額（勘定20・22・28）、Excel対応。読み取り専用で、異なる品目の数量は合計しません。

- 0.13 — 新機能：残高確認表の「印刷用様式」（同じ行と署名欄）、勘定科目レポートと分析に選択した勘定の期首・期末残高を表示。

- 0.12-r7 — 修正：1CDへの書き込み時にインデックスキーを1Cと同じ方式で圧縮するようになりました。以前は書き込み後にchdbflがデータとインデックスの不整合を報告していました。

- 0.12-r6 — 修正：Oblikで入力した書類のコメントなど長さ制限のないテキストが1Cのコピーに書き込まれるようになりました。「ベースが変更されました」の拒否表示から余分な前置きをなくしました。

- 0.12-r4 — 「Excel (.xlsx)」ボタンで同じ確認表をブックに保存できます。

- 0.12-r3 — レポート → 債権債務 → 帳簿データによる残高確認表：取引先と期間を選ぶと、勘定36・37・63・68の期首残高、書類ごとの借方と貸方、取引高、期末残高（相殺表示）を確認できます。読み取り専用で署名済みの書類ではないため、送付前に確認してください。

- 0.11-r10 — 「所得税を追加（付表4DF）」にチェックを入れると、付表4DF J0510411（所得税レジスターの計上額、精算からの支払額、軍事税）も作成します。このファイルはまだM.E.Docで確認されていないため、提出前に担当者が確認してください。

- 0.11-r9 — ESV → M.E.Doc用XML（下書き）：会社と署名者の情報（JSON）を入力し、「XMLを作成」でフォルダーを選ぶと、選択した月（2026年7月以降）の主様式J0500111と付表1 J0510111を書き出します。M.E.Docでファイル → インポート → レポートのインポートでファイルを取り込み、付表は主様式と同じパッケージに追加します。通常の雇用主のみ対象です。傷病休暇と障害のある人はM.E.Docでまだ確認されていないためverified_casesの許可が必要です。所得税（付表4DF）はまだ作成しません。提出前に担当者が確認して署名してください。

- 0.11-r8 — 修正：レジスターの金額フィールドが実際の1Cデータベースのように小数点以下6桁でも、ESV確認と個人別ESV一覧が動作します。以前はこのようなデータベースで精度エラーが表示されていました。金額は全桁で合計し、グループごとに1回だけセントに丸めます。

- 0.11-r7 — インポートはレジスターのどの列がディメンションとリソースかを記憶するようになりました（データベースを再インポートしてください。古いファイルにはありません）。レポート → レジスターで終了日を指定し「指定日の残高またはスライス」を選びます。動きの種類を持つ蓄積レジスターはディメンション別残高（受入マイナス払出、残高ゼロのグループは非表示）、情報レジスターはディメンションの組ごとの最新記録を表示します。「アーカイブへ」で結果を保存します。

- 0.11-r6 — ESV → 個人別所得税一覧：当月のレジスターから個人・所得の種類ごとの計上所得と所得税を合計付きで表示し、「個人別所得税Excel」でブックに保存します。支払と納付はここでは計算しません。確認用データであり、付表4DFでも提出用ファイルでもありません。

- 0.11-r5 — ESVメニュー → 個人別一覧：当月のESVレジスターから個人ごとの納税者番号、記録数、計上額、基準額、拠出額、追加額を合計付きで表示し、「個人別Excel」でブックに保存します。レジスターの確認用データであり、税務申告書でもM.E.Doc用ファイルでもありません。2026年の様式コードとXSDスキーマは未確認です。

- 0.11-r4 — アーカイブはレジスターにも使えます。レポート → レジスターで「表示」後に「アーカイブへ」を選びます。現在の抽出結果をExcelと同じく最大1万行・50万セルまで保存します。表示、Excel、削除は勘定科目レポートと同じです。

- 0.11-r3 — 勘定科目レポートまたは勘定科目分析で「アーカイブへ」を選びます。レポートの行がこのデータベースに日付付きの別コピーとして保存されます。レポート → 作成済みレポートのアーカイブで開くと、仕訳を変更しても合計は変わらず、Excel (.xlsx) は再計算せず保存した行を使います。確認後にコピーを削除できます。仕訳には影響しません。これは保存した結果であり、レポートの提出ではありません。アーカイブはデータベースの他の独自データと一緒に移行されます。

- 0.11-r2 — レポート → 標準会計レポート → 勘定科目分析。科目と期間を選び作成します。相手科目を展開すると仕訳が表示されます。Excel集計はグループ合計、Excel (.xlsx) は明細を出力します。検索条件は両方に適用されます。

- 0.11-r1 — 勘定科目またはレジスターのレポートで「設定を保存」を選び、名前を入力します。レポートから開くと同じデータベースの最新データで再計算されます。星印で上位に表示し、×で確認後に設定のみ削除します。結果は保存されません。

- 0.10-r10 — レポート → レポート作成ツール → レジスター。インポートした情報または累積レジスターを選択し、抽出条件を適用します。日付がある場合は期間も指定できます。グループを開くと明細が表示されます。Excelには抽出した明細を最大1万行かつ50万セルまで出力します。指定日時点の残高や最新値は計算しません。

- 0.10-r9 — 最初の科目を選び、＋を押して次の科目を選択します。固定した科目と現在の科目が対象です。×で固定を解除します。補助科目は二重計上されません。

- 0.10-r8 — 小計をクリックすると仕訳を折りたたんだり展開したりできます。Excelには折りたたんだ行も含まれます。

- 0.10-r7 — レポート → レポート作成ツール → 勘定科目別レポート。会社のデータベースで期間、勘定科目、必要に応じて分析項目を選んで作成します。列選択、検索、並べ替え、月別集計、関連伝票の表示ができます。Excelには抽出した全行と総合計を出力し、小計は含みません。5万行を超える場合は期間を短くしてください。

- 0.10-r6 — レポートを12グループに整理しました。試算表で勘定科目を選ぶと元帳が開きます。空のグループにはその旨を表示します。

- 0.10-r5 — 解決後のパスが重複する場合は登録できません。保存に失敗しても元の一覧が残ります。移動したファイルは手動で再接続してください。

**[0.10.3](v0.10.3.md) · 安定版**

インポートすると別の `.oblik` ファイルが作成されます。変更は `1Cv8.1CD` に自動反映されません。1C を終了し、別のコピーで作業してください。両方のアプリで同じデータベースを同時に開かないでください。

- 0.10-r3 — 更新前に `.oblik` をバックアップし、元の 1CD を別に保管します。インポート時に読み取り前後の SHA-256 を比較するため、大きなファイルでは時間がかかります。書き込みや転記取消の前にも照合し、成功後に新しい値を保存します。
  データベースが変更された場合は作業を止めます。両ファイルを残し、最新の 1CD のコピーを別名で取り込んで伝票と残高を照合します。照合値がない旧データベースや `.dt` からの取込結果は閲覧できますが、1CD には書き込めません。独自データの移行前に重複を確認してください。
- 0.9-r9 — 転記済みの KO-1 と KO-2 は会計データから印刷します。過去の手修正は別に表示できます。伝票通貨で仕訳額を照合し、KO-1 と受領証の入金者を確認します。空欄は取引先名で補いません。給与の現金支払明細では従業員番号を確認してください。

- テスト用 1CD ファイルで、会社に削除マークがある場合に転送と転記取消がバックアップ前に停止することを確認します。

- 時計を戻した場合でも、今回の 1C バックアップと以前の 1 件を保持します。

- 1C の伝票選択画面に会社名を表示します。名前がない場合は会社 ID を表示します。

- 書き込み前に、指定された各会社 ID に一致する有効な会社が 1C のコピーに 1 件だけあることを確認します。条件を満たさない場合は処理全体を停止します。

- 1C のコピーに新規追加した伝票と既存の伝票を区別し、転記結果を別に表示します。

- 1C の結果には転記または取消の成功件数とスキップ件数が表示されます。バックアップ後の書き込み失敗時は保存先を表示します。

- 確定前に選択した伝票が変更または削除された場合、1C ファイルを開く前に処理を中止します。一覧から選び直してください。

- テスト版は 0.9-r1 から 0.9-r10 まで進み、次は 0.10-r1 です。GitHub の実行番号はビルドログに残ります。

- 1C のコピーへの転送に失敗した場合は理由を一度表示し、その伝票の転記を見送ります。既存の伝票は転記前に確認します。

- 1C のコピーで転記前に対応するヘッダー・明細項目と行数を照合します。相違があれば転記を見送り、既存の伝票は上書きしません。

- 1C のコピーで転記または取消を行う前に伝票を選びます。初期選択はありません。内部機能は Oblik に残ります。コピーを確認してください。

- 現金支給明細には登録済みの社員番号を表示します。発行前に空欄を記入してください。銀行振込一覧は別です。

- 転記済みの KO-1 と KO-2 は会計データで開きます。以前の編集内容は閲覧のみ可能で、変更やリセットはできません。

- データや様式が変わった場合は印刷画面の「現在のデータを表示」を選びます。「自分の編集内容を表示」で保存版に戻ります。転記済みの現金伝票は会計データからのみ印刷できます。

- KO-1 と KO-2 は伝票通貨で金額を照合します。KO-1 は入金者欄が空なら空欄のままにします。Windows 用 1CD ツールはリリースから個別にダウンロードできます。

**v0.8.1以降のテスト変更です。データの別コピーを使用してください。**

- 空の伝票作成と既存伝票に基づく作成を分けました。転送前に項目とファイル構造を確認します。新規伝票が1Cで受け入れられるかは未確認です。
- 試算表の会社選択は勘定カードと分析にも反映されます。現金出納帳では通貨、開始ページ番号、行数を選び、伝票番号の重複を確認できます。出金で自国通貨の残高がマイナスになると警告します。
- 勤務表には確認が必要な日を表示します。勤務表、社会保険料の照合、決算前の残高をExcelに出力できます。自動仕訳や申告は行いません。帳票と計算は別途ご確認ください。

**同じ番号が二つあるのはなぜですか？** 銀行と現金から現金出納帳を開き、開始日を選んで番号を照合します。3月だけを選んでも会社・伝票種別ごとにその年全体を確認します。001、1、4なら1が二つ、2～3が欠番の候補です。番号か日付で開き原票と照合してください。番号は自動変更されません。

## 🇨🇳 简体中文

- 0.13 — 新增：报表 → 商品与材料 → “存货余额与变动”：按物料和仓库显示期初、入库、出库、期末的数量和金额（账户 20、22、28），支持 Excel。只读；不同物料的数量不合计。

- 0.13 — 新增：对账单的“打印表单”（相同行项目及签字栏）；科目报表和科目分析中显示所选账户的期初与期末余额。

- 0.12-r7 — 修复：写入 1CD 时，索引键现在按 1C 的方式压缩。此前写入后 chdbfl 会报告数据与索引不一致。

- 0.12-r6 — 修复：在 Oblik 中录入的单据的备注及其他不限长度的文本现在会写入 1C 副本。“数据库已更改”的拒绝提示不再带多余前缀。

- 0.12-r4 — “Excel (.xlsx)”按钮将同一对账单保存为工作簿。

- 0.12-r3 — 报表 → 往来结算 → 按账簿数据的对账单：选择往来单位和期间，查看账户 36、37、63、68 的期初余额、各单据借贷方、本期发生额和期末余额（抵销后）。只读；这不是签署文件，发送前请核对。

- 0.11-r10 — 勾选“添加个税（附件 4DF）”后，程序还会生成附件 4DF J0510411（个税登记簿的应计额、结算中的已付额、军事税）。该文件尚未在 M.E.Doc 中验证，提交前须由人工检查。

- 0.11-r9 — ESV → M.E.Doc 用 XML（草稿）：填写企业和签署人信息（JSON），点击“生成 XML”并选择文件夹，程序会写出所选月份（2026 年 7 月及以后）的主表 J0500111 和附件 1 J0510111。在 M.E.Doc 中通过 文件 → 导入 → 导入报表 导入文件，并把附件加入主表所在的包。仅支持普通雇主：病假和残疾人员尚未通过 M.E.Doc 验证，需要 verified_cases 许可。个税（附件 4DF）暂不生成。提交前必须由人工检查并签署。

- 0.11-r8 — 修复：当登记簿的金额字段像真实 1C 数据库一样有六位小数时，ESV 核对和按人员 ESV 明细表现在可以正常工作。此前在此类数据库中会显示精度错误。金额按完整精度求和，并按分组一次性四舍五入到分。

- 0.11-r7 — 导入现在会记住登记簿各列是维度还是资源（请重新导入数据库：旧文件没有这些信息）。在 报表 → 登记簿 中设置截止日期并选择“截至日期的余额或切片”：带收支类型的累积登记簿按维度显示余额（收入减支出，余额为零的分组不显示），信息登记簿显示每组维度的最新记录。“存入存档”保存结果。

- 0.11-r6 — ESV → 按人员个税明细表：显示当月登记簿中每人每种收入类型已计提的收入和个税并给出合计；“按人员个税导出 Excel”可保存为工作簿。此处不计算支付和缴纳。这是核对数据，不是附件 4DF，也不是申报文件。

- 0.11-r5 — ESV 菜单 → 按人员明细表：显示当月 ESV 登记簿中每人的税号、记录数、已计提金额、基数、缴费额和补缴额并给出合计；“按人员导出 Excel”可保存为工作簿。这是登记簿核对数据，不是税务申报表，也不是 M.E.Doc 文件：2026 年表格代码和 XSD 架构尚未确认。

- 0.11-r4 — 存档也适用于登记簿：在 报表 → 登记簿 中点击“显示”后选择“存入存档”。保存当前筛选结果，与 Excel 相同，上限为 10,000 行和 500,000 个单元格。查看、Excel 和删除方式与科目报表相同。

- 0.11-r3 — 在科目报表或科目分析中选择“存入存档”。报表行会作为带日期的独立副本保存在本数据库中。在 报表 → 已生成报表存档 中打开：分录变更后合计不会改变，Excel (.xlsx) 使用已保存的行而不重新计算。确认后可删除副本，分录不受影响。这是已保存的结果，不是报表提交。存档会与数据库的其他自有数据一起迁移。

- 0.11-r2 — 报表 → 标准会计报表 → 科目分析。选择科目和期间并生成报表。展开对方科目查看分录。Excel 汇总导出分组小计，Excel (.xlsx) 导出明细。两者都按搜索条件筛选。

- 0.11-r1 — 在科目或登记簿报表中选择“保存方案”并输入名称。在报表菜单中打开方案，将根据本数据库最新数据重新计算。星标可将方案置顶。点击×并确认后仅删除设置，不保存结果快照。

- 0.10-r10 — 报表 → 报表设计器 → 登记簿。选择导入的信息或累积登记簿并筛选。有日期的记录可按期间筛选。打开分组查看明细。明细视图可将筛选结果导出到 Excel，上限为 10,000 行和 500,000 个单元格。不计算指定日期的余额或最新值。

- 0.10-r9 — 选择第一个科目，按＋后选择下一个。报表包含已固定的科目和当前科目。按×取消固定。下级科目不会重复计算。

- 0.10-r8 — 点击小计可折叠或展开分录。Excel 也包含折叠的行。

- 0.10-r7 — 报表 → 报表设计器 → 科目报表。在企业数据库中选择期间、科目和可选的辅助核算项目并生成报表。支持选择列、搜索、排序、按月分组及打开关联单据。Excel 包含全部筛选明细和总计，不含小计。超过 50,000 行时请缩短期间。

- 0.10-r6 — 报表菜单包含12个分组。在科目余额表中选择科目可打开明细账。空分组已标明。

- 0.10-r5 — 列表会拒绝解析后重复的路径。保存失败时保留原列表。请手动重新连接已移动的文件。

**[0.10.3](v0.10.3.md) · 稳定版**

导入会创建独立的 `.oblik` 文件。所做的修改不会自动更新 `1Cv8.1CD`。请关闭 1C，使用单独的副本进行操作。不要在两个应用中同时打开同一数据库。

- 0.10-r3 — 升级前请备份 `.oblik`，并单独保留原始 1CD 文件。导入时会比较读取前后的 SHA-256，大型文件需要更多时间。Oblik 在写入或取消过账前再次校验，成功后保存新的指纹。
  如果数据库已更改，请停止操作。保留两个文件，以新名称导入最新的 1CD 副本，并核对单据和余额。没有指纹的旧数据库和从 `.dt` 导入的数据仍可查看，但无法写入 1CD。迁移自有数据前请检查重复记录。
- 0.9-r9 — 已过账的 KO-1 和 KO-2 使用会计数据打印。以前的手动修改可单独查看。请按单据币种核对分录金额，并检查 KO-1 和收据上的缴款人。缴款人为空时不会用往来单位名称填充。请核对现金工资发放表中的员工编号。

- 使用模拟 1CD 文件验证企业标记为删除时，传输和取消过账均在备份前停止。

- 即使系统时间被调早，也会保留本次 1C 备份和一份旧备份。

- 选择 1C 单据时显示企业名称。若无名称，则显示企业 ID。

- 写入前，每个明确指定的企业 ID 必须在 1C 副本中恰好匹配一家有效企业，否则停止整批操作。

- 报告区分新增单据和 1C 副本中已有的单据，并分别显示过账结果。

- 1C 汇总显示成功过账或撤销的数量以及跳过的单据数。备份后若写入失败，将显示备份路径。

- 确认前若所选单据被修改或删除，Oblik 会在打开 1C 文件前停止整批传输。请重新打开清单并选择。

- 测试版本从 0.9-r1 到 0.9-r10，之后为 0.10-r1。GitHub 运行编号保留在构建日志中。

- 向 1C 副本传输失败时，Oblik 只显示一次原因并跳过该单据的过账。现有单据在过账前会经过检查。

- 在 1C 副本中过账前核对支持的表头、明细字段及行数。跳过不一致的单据，不覆盖已有单据。

- 在 1C 副本中过账或撤销前请选择单据。默认不选。内部模块保留在 Oblik 中。请核对副本。

- 现金发放表显示已有的员工编号。签发前请补齐空白字段。银行转账清单保持独立。

- 已过账的 KO-1 和 KO-2 默认显示账务数据。以往的修改仅供查看，不能编辑或重置。

- 数据或模板更新后，在打印预览中选择“显示当前数据”。选择“显示我的修改”可返回保存的版本。已过账的现金凭证仅可按账务数据打印。

- KO-1 和 KO-2 按单据币种核对金额。KO-1 保留空白的付款人字段。Windows 版 1CD 工具可从发布页面单独下载。

**v0.8.1 之后的测试更改。请仅使用独立数据副本。**

- 新建空白单据与根据现有单据创建分开操作。导出前核对字段和文件结构。新单据能否在 1C 中正常处理仍待验证。
- 试算平衡表的企业筛选也用于科目卡片和分析。现金日记账可以选择币种、起始页号及每页行数，并检查凭证重号。付款后本币现金余额将为负时会出现警告。
- 考勤表会标记需要核对的日期。可将考勤表、社保缴费核对和月结前余额导出至 Excel。这些报表不会自动生成分录或提交申报。请另行核对表格和计算。

**为什么有两个相同编号？** 在银行与现金中打开现金日记账，选择开始日期并核对编号。即使仅选择三月，也会按企业和凭证类型核对全年。若有 001、1、4，则编号 1 重复，2–3 可能缺失。点击编号或日期，对照纸质原件。程序不会自动更改编号。
