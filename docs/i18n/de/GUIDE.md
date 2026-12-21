# Benutzerhandbuch

**Oblik 0.15.2 · Stabile Version**

🇺🇦 [Українська](../../GUIDE.md) · 🇬🇧 [English](../en/GUIDE.md) · 🇩🇪 [Deutsch](../de/GUIDE.md) · 🇪🇸 [Español](../es/GUIDE.md) · 🇫🇷 [Français](../fr/GUIDE.md) · 🇰🇷 [한국어](../ko/GUIDE.md) · 🇯🇵 [日本語](../ja/GUIDE.md) · 🇨🇳 [简体中文](../zh-CN/GUIDE.md)

**0.15** — Neu: „Wehrerfassung“ im Personalbereich: Auszüge aus dem Wehrpflichtigenregister (XLSX) laden, mit Vorschau vor dem Anwenden, Personenprofilen und Importprotokoll; Übernahme in eine frisch geladene Datenbank.

**0.14** — Neu: Bereich „Alle Belege“: Entwurf eines Belegs jeder Art aus der 1C-Konfiguration mit Feldtypen und Auswahl aus den Verzeichnissen; Entwürfe gelangen weder in die Buchhaltung noch in die 1C-Datei; Schreiben nach 1C: Schlägt das Schreiben fehl, wird `1Cv8.1CD` aus der Sicherung auf den Stand davor zurückgesetzt.

**0.13** — Neu: „Druckformular“ in der Saldenabstimmung (dieselben Zeilen mit Unterschriftsfeldern) sowie Anfangs- und Endsaldo der gewählten Konten im Kontobericht und in der Kontenanalyse.

Neu: Berichte → Waren und Materialien → „Bestände und Bewegungen“: Anfangs-, Zugangs-, Abgangs- und Endmenge und -wert je Artikel und Lager (Konten 20, 22, 28), mit Excel. Nur Lesen; Mengen verschiedener Artikel werden nicht summiert.

Entfernen Sie nach dem Verschieben den alten Listeneintrag. Die Datei bleibt erhalten. Fügen Sie die vorhandene Datei am neuen Pfad hinzu. Jede Kopie kann einen eigenen Namen erhalten.

Berichte → Verrechnungen → Saldenabstimmung aus der Buchhaltung: Geschäftspartner und Zeitraum wählen, um Anfangssaldo, Belege mit Soll und Haben, Umsätze und Endsaldo der Konten 36, 37, 63 und 68 (verrechnet) zu sehen. Nur Lesen; keine unterzeichnete Abstimmung, vor dem Versand prüfen. Die Schaltfläche „Excel (.xlsx)“ speichert dieselbe Abstimmung als Arbeitsmappe.

ESV → XML für M.E.Doc (Entwurf): Unternehmens- und Unterzeichnerangaben (JSON) ausfüllen, XML erstellen wählen und einen Ordner angeben: Das Programm schreibt die Hauptform J0500111 und Anlage 1 J0510111 für den gewählten Monat (ab Juli 2026). Die Dateien in M.E.Doc importieren (Datei → Import → Berichte importieren); die Anlage zum Paket der Hauptform hinzufügen. Nur gewöhnliche Arbeitgeber: Krankengeld und Personen mit Behinderung benötigen die Freigabe verified_cases, weil M.E.Doc sie noch nicht bestätigt hat. Vor der Einreichung muss eine Person den Bericht prüfen und unterschreiben. Mit dem Kontrollkästchen „Einkommensteuer hinzufügen (Anlage 4DF)“ erstellt das Programm nun auch Anlage 4DF J0510411 (berechnet aus dem Steuerregister, gezahlt aus den Verrechnungen, Militärabgabe).

Korrektur: Die ESV-Prüfung und die ESV-Aufstellung nach Personen funktionieren jetzt auch, wenn das Betragsfeld des Registers sechs Nachkommastellen hat, wie in echten 1C-Datenbanken. Zuvor erschien dort ein Genauigkeitsfehler. Beträge werden voll genau summiert und je Gruppe einmal auf Cent gerundet.

Berichte → Standardberichte der Buchhaltung → Kontenanalyse. Konto und Zeitraum wählen und Bericht erstellen. Gegenkonto für Buchungen aufklappen. Excel-Übersicht exportiert Gruppensummen, Excel (.xlsx) die Details. Beide berücksichtigen die Suche.

Im Kontobericht oder in der Kontenanalyse Archivieren wählen. Die Berichtszeilen werden in dieser Datenbank als eigene Kopie mit Datum gespeichert. Unter Berichte → Archiv erstellter Berichte öffnen: Summen ändern sich bei späteren Buchungsänderungen nicht, und Excel (.xlsx) verwendet die gespeicherten Zeilen ohne Neuberechnung. Nach Bestätigung lässt sich eine Kopie entfernen; Buchungen bleiben unberührt. Das ist ein gespeichertes Ergebnis, keine Einreichung des Berichts. Das Archiv wird zusammen mit den übrigen eigenen Daten der Datenbank übertragen.

Das Archiv gilt auch für Register: Unter Berichte → Register nach Anzeigen Archivieren wählen. Die aktuelle Auswahl wird gespeichert (bis 10.000 Zeilen und 500.000 Zellen), wie bei Excel. Ansicht, Excel und Entfernen funktionieren wie beim Kontobericht.

Bereich ESV → Aufstellung nach Personen: zeigt für den Monat je Person Steuernummer, Einträge, berechneten Betrag, Bemessungsgrundlage, Beitrag und Aufstockung aus dem ESV-Register samt Summe; Excel nach Personen speichert sie in eine Arbeitsmappe. Das sind Kontrolldaten des Registers, keine Steuermeldung und keine Datei für M.E.Doc: Formularcode und XSD-Schema für 2026 sind noch nicht bestätigt.

ESV → PIT-Aufstellung nach Personen: zeigt für den Monat je Person und Einkommensart das berechnete Einkommen und die berechnete Einkommensteuer aus dem Register samt Summe; PIT-Excel nach Personen speichert sie in eine Arbeitsmappe. Auszahlung und Abführung werden hier nicht berechnet. Das sind Kontrolldaten, keine Anlage 4DF und keine Datei zur Einreichung.

Der Import merkt sich jetzt, welche Registerspalten Dimensionen und Ressourcen sind (Datenbank erneut importieren: ältere Dateien enthalten das nicht). Unter Berichte → Register das Datum „bis“ setzen und Saldo oder Stand zum Datum wählen: Bei einem Sammelregister mit Bewegungsart erscheint der Saldo je Dimensionen (Zugänge minus Abgänge, Gruppen mit Saldo null ausgeblendet), bei einem Informationsregister der letzte Eintrag je Dimensionskombination. Archivieren speichert das Ergebnis.

Im Konto- oder Registerbericht Variante speichern wählen und einen Namen eingeben. Unter Berichte erneut mit aktuellen Daten dieser Datenbank öffnen. Der Stern setzt die Variante nach oben. × entfernt nach Bestätigung nur die Einstellungen. Ergebnisse werden nicht archiviert.

Berichte → Berichtsdesigner → Register. Importiertes Informations- oder Sammelregister wählen und filtern. Bei datierten Einträgen ist ein Zeitraum möglich. Gruppe für Details öffnen. Excel erfasst in der Detailansicht alle gefilterten Einträge bis 10.000 Zeilen und 500.000 Zellen. Keine Berechnung von Salden oder letzten Werten zum Stichtag.

Erstes Konto wählen, ＋ drücken und das nächste wählen. Der Bericht umfasst angeheftete Konten und die aktuelle Auswahl. × löst die Markierung. Unterkonten werden nicht doppelt gezählt.

Berichte → Berichtsdesigner → Kontobericht. In der geöffneten Firmendatenbank Zeitraum, Konto und ggf. Analysedimension auswählen. Bericht erstellen, Spalten wählen, suchen, sortieren, nach Monat gruppieren und Belege öffnen. Excel enthält alle gefilterten Zeilen und die Gesamtsumme ohne Zwischensummen. Bei mehr als 50.000 Zeilen Zeitraum verkürzen. Klicken Sie auf eine Zwischensumme, um Buchungen ein- oder auszublenden. Excel enthält auch ausgeblendete Zeilen.

Eine Datenbank je Unternehmen. Umbuchungen zwischen Unterkonten erscheinen getrennt im Soll und Haben. Öffnen Sie eine Belegzeile und kehren Sie mit Zurück zurück. Nach Änderungen neu erstellen.

## Quelldatei prüfen und aktualisieren

Windows x64 bietet ein `.exe`-Installationsprogramm und ein portables ZIP, Apple Silicon ein `.dmg` und ein ZIP. Die Pakete sind nicht signiert. Vergleichen Sie SHA-256 mit `SHA256SUMS.txt`.

**Der Import legt eine eigene Datei `.oblik` an. Änderungen darin aktualisieren `1Cv8.1CD` nicht automatisch. Schließen Sie 1C und arbeiten Sie mit einer separaten Kopie. Öffnen Sie die Datenbank nie gleichzeitig in beiden Programmen.**

Sichern Sie vor dem Update die Datei `.oblik` und verwahren Sie die ursprüngliche 1CD getrennt. Der Import vergleicht die SHA-256-Prüfsumme vor und nach dem Lesen. Bei großen Dateien dauert das länger. Vor dem Schreiben oder Aufheben einer Buchung prüft Oblik die Datei erneut und speichert nach Erfolg die neue Prüfsumme.

Bei geänderter Datenbank halten Sie an. Bewahren Sie beide Dateien auf, importieren Sie eine aktuelle 1CD-Kopie unter neuem Namen und vergleichen Sie Belege und Salden. Alte Datenbanken ohne Prüfsumme und `.dt`-Importe bleiben lesbar. Schreiben in 1CD ist dann gesperrt. Prüfen Sie vor der Übernahme eigener Daten auf Duplikate.

Nach einem Abbruch nicht sofort erneut schreiben. Bewahren Sie den Bericht, beide Dateien und die Sicherung `.before-oblik-…` auf. Prüfen Sie das Ergebnis an einer weiteren Kopie. Automatische Wiederherstellung und der vollständige Wechsel zwischen 1C und Oblik sind noch nicht bestätigt.

[Änderungsübersicht](../../releases/v0.15.2.md)

## Sprache
Wählen Sie die Sprache oben rechts in der Datenbankliste. Die Wahl wird gespeichert. Übersetzt wird nur die Anzeige des Programms: Namen von Konten, Belegen und Feldern aus der 1C-Konfiguration sowie Stammdaten bleiben wie in der Datenbank.

**Arbeitszeitraum** (oben) begrenzt Beleglisten und Buchungsjournal: Monat, Quartal, Jahr, seit dem Vorjahr oder alle Jahre, gerechnet ab dem letzten Datum der Datenbank. Die Daten einer Liste bleiben änderbar. **Stammdaten** sind in tägliche, Buchhaltungseinstellungen, Klassifikatoren und sonstige geteilt.

## Import aus 1C
1. 1C schließen und die Datei `1Cv8.1CD` kopieren (oder im Konfigurator eine `.dt` exportieren).
2. „Aus 1C importieren…“, Unternehmensnamen eingeben, die Kopie und den Speicherort der neuen Datenbank (`.oblik`) wählen.
3. Auf die Meldung mit der Anzahl der Tabellen, Zeilen und Buchungen warten.
4. Die Saldenliste für mehrere Zeiträume mit 1C vergleichen.

## Ansicht
Ein Klick auf die Spaltenüberschrift sortiert, das Feld darunter filtert (Enter); bei Zahlen auch `>100` oder `100..200`. Die Bereiche links gruppieren Journale nach Funktionen; über dem Journal zeigt „Ablauf“ die Reihenfolge der Belege und öffnet den angeklickten; „Alle Daten“ zeigt jede importierte Tabelle. „Saldenliste“ → Konto → Kontenblatt → Beleg. Im Kontenblatt lässt sich eine Analytik wählen.

## Verknüpfungen
Jeder gepunktet unterstrichene Wert öffnet die Karte seines Objekts. „Verwendung“ unten zeigt alle Stammdaten, Belege, Register und Buchungen mit diesem Objekt; von dort geht es weiter. „Zurück“ läuft die Kette rückwärts.

## Druckformulare
Schaltflächen „Drucken: …“ in der Belegkarte öffnen das ausgefüllte Formular; „Drucken“ ruft den Systemdialog auf, dort lässt sich ein PDF speichern. Vorhanden: Kassenbelege KO-1/KO-2, Zahlungsauftrag, Rechnung, Leistungsnachweis, Lieferschein, Buchungsbeleg, Verrechnung, Saldenabstimmung, Lohnliste, Einkommensbescheinigung. Formulare sind ukrainisch und noch nicht mit den geltenden amtlichen Mustern abgeglichen.

Eigene Vorlage: HTML-Datei in den Ordner `forms` neben der Datenbankdatei legen: `ko1.html` oder `ko1@2027-01-01.html` (gültig nach Belegdatum). Namen: `ko1`, `ko2`, `payment`, `bill`, `act`, `waybill`, `note`, `offset`, `reconciliation`, `payroll`, `income`. Feldnamen `{{…}}` siehe `crates/core/forms`.

Außerdem: Reisekostenabrechnung, Steuerrechnung, Lohnformulare, Personalanordnungen, Vollmacht, Frachtbrief, M-4, M-11, Inventur, Anlagenformulare, Bescheinigungen. Vorlagennamen: `advance`, `taxinvoice`, `payslip`, `pdfo`, `timesheet`, `registry`, `registry_tax`, `benefit`, `p1`, `p4`, `person`, `proxy`, `proxy_blank`, `ttn`, `m11`, `m4`, `bill_in`, `prices`, `inventory`, `inventory_diff`, `os_inventory`, `os_diff`, `os_order`, `oz1`, `oz6`, `na1`, `na2`, `income_subsidy`, `income_social`, `income_pension`. Eigene Vorlagen können jedes Attribut über seinen internen Namen nutzen: `{{doc.Name}}`, `{{#part.Name}}…{{/part.Name}}`, `{{sum.Part.Name}}`.

**Formular bearbeiten.** „Bearbeiten“ erlaubt, Text direkt im Formular zu korrigieren; gedruckt wird, was angezeigt wird. „Änderungen speichern“ (oder Verlassen) speichert die Änderung zum Beleg in der Datenbank; „Abbrechen“ verwirft Ungespeichertes; „Aus Daten wiederherstellen“ (zweimal klicken) entfernt die Änderung. Buchhaltungsdaten bleiben unverändert. Ändert sich der Beleg danach, erscheint eine Warnung.
**Kassenbelege.** Gebuchte KO-1, KO-2 und Barauszahlungslisten zeigen die Buchungsdaten. Mit „Meine Änderungen anzeigen“ sehen Sie ältere Änderungen, mit „Aktuelle Daten anzeigen“ kehren Sie zum Druck zurück. Nach der Buchung lassen sich Änderungen weder bearbeiten noch löschen. Bei anderen Formularen ist der Vergleich möglich, wenn sich Daten oder Vorlage seit der Bearbeitung geändert haben.

Prüfen Sie Währung und Kontensummen. Klären Sie Warnungen vor der Ausgabe. Ergänzen Sie eigene Belegvorlagen um `{{#cash_mismatch}}…{{/cash_mismatch}}`. Verwenden Sie keine Steuer-ID als Personalnummer. Bargeldlisten enthalten bis zu 12 Personen pro Gruppe. Prüfen Sie leere Felder, Summen, Unterschriften und PDF-Seitenumbrüche. Die Bankliste behält getrennte Spalten für Steuer-ID und Konto.

## Belege erfassen
Im Journal „+ Neu“ drücken. „Buchungen anzeigen“ speichert nichts; „Speichern und buchen“ speichert. Ändern und löschen lassen sich nur in diesem Programm erfasste Belege; kopieren kann man auch importierte Belege dieser Arten.

## Alle Belege (Entwürfe)
Im Bereich „Alle Belege“ können Sie einen Beleg jeder Art aus der 1C-Konfiguration erfassen: Kopf und Tabellenteile richten sich nach den Feldtypen, Verweise werden aus den Listen der Verzeichnisse gewählt. Das sind Entwürfe: Sie werden in der Datenbank gespeichert, gelangen aber weder in die Buchhaltung noch in die 1C-Datei, solange es für die Art keine Buchungsregeln gibt. Die Liste der Arten wird beim „Laden aus 1C“ gespeichert; früher geladene Datenbanken müssen daher erneut geladen werden.

## Buchungsjournal
Alle Buchungen eines Zeitraums nach Datum. Filter nach Soll- und Habenkonto (Nummer, Unterkonten inklusive), nach Text in Buchungstext, Beleg oder Analytik oder nach genauem Betrag. Eine Zeile öffnet den Beleg.

## Personalanordnungen
Reiter „Anordnungen“: unbezahlter Urlaub, Jahresurlaub, Wehrdienst, Entlassung. Art wählen, „+ Anordnung“, Mitarbeiter und Zeiträume erfassen, speichern. Zeiterfassung und Lohnabrechnung übernehmen Abwesenheiten und Entlassungen direkt aus den Anordnungen. „Um einen Monat verlängern“ bereitet eine neue Anordnung für unbezahlte Urlaube vor, die im gewählten Monat enden. „Drucken“ zeigt einen ukrainischen Standardtext (Namen im Nominativ), der vor dem Druck geändert und gespeichert werden kann. Einstellungsanordnung: Person aus dem Katalog wählen oder neu erfassen (Name, Steuernummer, Geburtsdatum), dazu Position, Abteilung, Gehalt und ersten Arbeitstag. Nach dem Speichern erscheint der Mitarbeiter in Zeiterfassung und Lohnabrechnung. Die Einstellung lässt sich nicht entfernen, solange Einträge, Anordnungen oder Abrechnungen zu ihm bestehen. Die Einstellungsmeldung an das Finanzamt erstellt das Programm nicht. Versetzungsanordnung: Mitarbeiter, Datum „Von“ und nur das Geänderte — Position, Abteilung oder Gehalt. Ab diesem Datum verwenden Zeiterfassung, P-5 und Lohnabrechnung die neuen Bedingungen; bei Versetzung im Monat entstehen zwei Zeilen. Frühere Monate bleiben. Die Personaldaten aus 1C werden nicht überschrieben. Der Abteilungsfilter der Auszahlungsliste berücksichtigt Versetzungen noch nicht. Texte vor der ersten Nutzung prüfen.

Das Logo für Druckformulare wird in der „Bilanzierungsrichtlinie“ bei den Unternehmensdaten hinterlegt.

Anordnungen, Zeiterfassung und andere Daten, die 1C nicht hat, liegen in der Datenbank des Programms. Ein erneuter Import aus 1C legt eine neue Datenbank an. Zum Übertragen die neue Datenbank in der Liste wählen, „Meine Daten übertragen…“ drücken und die alte Datei angeben — direkt nach dem Import, bevor etwas erfasst wird. Das Programm listet auf, was nicht übertragen wurde (Mitarbeiter fehlt, ähnlicher Beleg schon in 1C usw.); bitte manuell prüfen. Die Daten der alten Datenbank bleiben unverändert, eine Kopie der neuen von vor der Übertragung bleibt daneben. Änderungen an 1C-Registern über die Bilanzierungsrichtlinie aus früheren Versionen wurden nicht protokolliert — erneut erfassen.

„Aus Tabelle laden…“ übernimmt außerhalb des Programms erlassene Anordnungen aus einer CSV-Datei (UTF-8, Trennzeichen „;“). Erste Zeile: `вид;номер;дата;працівник;з;по;підстава`; Art: `unpaid`, `annual`, `military` oder `dismiss`; voller Name wie in der Datenbank. Vorhandene Anordnungen werden nicht wiederholt, unbrauchbare Zeilen aufgelistet.

## Zeiterfassung
Der Reiter „Zeiterfassung“ zeigt den Monat nach Mitarbeitern und Tagen. Eintrag wählen (Codes des Formulars P-5), ggf. Stunden, Nacht-, Abend- oder Überstunden, und Tage anklicken. „Aus Plan füllen“ überträgt den Plan in leere Arbeitstage; diese Einträge sind kursiv, vorhandene bleiben.

Klick auf den Namen legt das Arbeitszeitmodell mit „Gültig ab“ fest: nach Wochentagen oder als Schichtzyklus (z. B. 2/2). Ohne Eintrag gilt die Fünftagewoche mit 8 Stunden.

Eine längere Abwesenheit (z. B. unbezahlter Urlaub im Kriegsrecht) wird dort einmal erfasst: „Von“, „Bis“, Art und Grundlage. Leeres „Bis“ bedeutet unbefristet; bei Rückkehr das Enddatum eintragen. Die Zeiterfassung markiert diese Tage selbst; ein von Hand gesetzter Eintrag eines Tages hat Vorrang. Wer den ganzen Monat nicht gearbeitet hat und keine bezahlte Abwesenheit hat, erscheint nicht in der Lohnabrechnung; bei Teilmonaten werden die Tage außerhalb der Abwesenheit bezahlt.

Sind alle Plantage erfasst, übernimmt die Lohnabrechnung Tage und Stunden aus der Zeiterfassung. Urlaub, Krankheit, Dienstreisen, Arbeit an freien Tagen und Nachtstunden manuell abrechnen — das Programm weist darauf hin. Druck: „Druck: Formular P-5“ ist das ukrainische Standardformular mit Codes und Summen; „Druck: kompakte Zeiterfassung“ hat eine Zeile je Person; „Druck: Übersicht“ zeigt Soll, Ist und Abwesenheiten des Monats. A4 quer verwenden. Grundlage sind die Einträge, füllen Sie daher zuerst die Zeiterfassung.

## Lohnabrechnung
„Ausfüllen“ übernimmt Mitarbeiter und Tarife aus der Datenbank und berechnet Bezüge, Einkommensteuer, Militärabgabe und Sozialbeitrag. Hinweise prüfen, Zeilen korrigieren, „Neu berechnen“ und speichern. Eine „Abschlagszahlung“ bucht nichts. Noch nicht automatisch: Urlaubs- und Krankengeld, Indexierung, Aufstockung auf den Mindestlohn (nur Hinweis); die Steuervergünstigung wählen Sie selbst.

## Lohnauszahlung
In der Auszahlungsliste (Kasse oder Bank) Monat und Art wählen (reguläre Auszahlung, Abschlag, Überweisung der Beiträge) und „Ausfüllen“ drücken. Das Programm übernimmt die Schulden zum Listendatum, rundet, trägt die restlichen Kopeken in den Folgemonat vor und zeigt die Steuern. Überflüssige Zeilen entfernen, „Neu berechnen“ drücken und speichern. Die Liste selbst erzeugt keine Buchungen. Zur Zahlung einen Kassenausgabebeleg (Kassenliste) oder eine Bankbelastung (Bankliste) mit der Lohnzahlung als Vorgang anlegen und die Liste hinzufügen: Daraus entstehen die Buchungen. Beitragsbeträge vor der Überweisung prüfen; sie sind änderbar.

## Wehrerfassung
Die Registerkarte „Wehrerfassung“ (Bereich „Lohn und Personal“) übernimmt Angaben aus einem Auszug des Wehrpflichtigenregisters, der in der App Diia als XLSX-Datei bezogen wurde, in die Datenbank. Gelesen werden zwei Formulare: «Відомості персонального обліку» und «Інформація про працівників». Andere Dateien werden mit Begründung abgelehnt.

1. Klicken Sie auf „Auszugsdatei wählen …“. Es erscheint eine Vorschau; in die Datenbank wird noch nichts geschrieben.
2. Prüfen Sie die Spalte „Status“. Gesucht wird nach der Steuernummer (RNOKPP), andernfalls nach vollem Namen und Geburtsdatum. Mögliche Werte: „Gefunden“, „Nicht in der Datenbank“, „Mehrere Treffer“, „Widerspruch“, „Keine Daten zum Abgleich“. Angewendet werden nur Zeilen mit „Gefunden“; die übrigen werden mit Begründung übersprungen und sind von Hand zu prüfen.
3. Wählen Sie den Modus. „Leere Felder ergänzen“ schreibt nur, was im Profil noch fehlt. „Aus dem Register aktualisieren und ergänzen“ ersetzt zusätzlich abweichende Werte.
4. Klicken Sie auf „Anwenden“.

Weiter unten stehen „Profile“ und „Importprotokoll“: Datum, Datei, Modus, Zeilenzahlen und der Anfang der Prüfsumme der Datei. Das Programm legt keine neuen Personen an, ein leerer Wert im Auszug löscht nichts, Passdaten, Adressen und die Datei selbst werden nicht gespeichert. „Meine Daten übertragen…“ übernimmt Profile und Protokoll in eine frisch geladene Datenbank.

Es gibt noch keine manuelle Zuordnung, keine Bearbeitung der Profile, kein Aktionsprotokoll mit Fristen und keine Meldung an die Einberufungsstelle. Auszug und Datenbank enthalten personenbezogene Daten: Bewahren Sie sie für Unbefugte unzugänglich auf.

## Bilanzierungsrichtlinie
Der Reiter „Bilanzierungsrichtlinie“ enthält alles, was sich im Lauf der Zeit ändert: Unternehmensdaten, Registercodes, Verantwortliche, Besteuerung und USt, Vorratsbewertung, Sätze, Beitragsgrenzen, Mindestlohn, Existenzminimum, Kriegsrecht.

Jeder Eintrag hat „Gültig ab“. Eine Änderung ist ein neuer Eintrag; frühere bleiben in der Historie. Für einen Beleg gilt, was an seinem Datum in Kraft ist; ein späterer Satz berührt ältere Belege nicht. Im geschlossenen Zeitraum kann nichts hinzugefügt oder geändert werden. Bei der Lohnabrechnung zeigt der Block „Gültig am …“ die Sätze mit ihrem Gültigkeitszeitraum.

Die Standard-USt-Sätze (20, 7, 14) stammen aus dem Steuergesetzbuch — bitte prüfen.

## Buchungsjournal
Der Reiter „Buchungsjournal“ steht links unter „Operationen“. Oben stehen der Zeitraum, die Soll- und Haben-Konten (Unterkonten inbegriffen) und das Suchfeld. In der Suche können mehrere Wörter stehen (alle müssen im Buchungstext, im Belegnamen oder in der Analytik vorkommen), Konten `soll:361` und `haben:70` (auch `dr:`/`cr:`) sowie Betragsgrenzen `>500`, `<1000`, `100..900`. Unter „Weitere Filter“ gibt es Belegart, Unternehmen (wenn es mehrere gibt), Geschäftspartner, Vertrag oder Mitarbeiter, Betragsgrenzen und die Prüfung auffälliger Buchungen (Nullbeträge, Soll = Haben, ohne Beleg, Storno); die Schaltflächen mit Zählern über der Tabelle wählen sie mit einem Klick aus.

Ein Klick auf eine Spaltenüberschrift sortiert die Buchungen. „Ansicht“ ersetzt die Liste durch eine Zusammenfassung nach Belegen, Soll- oder Haben-Konten, Monaten, Belegarten oder Unternehmen; ein Klick auf eine Zeile der Zusammenfassung schränkt den Filter ein. „Kontenkorrespondenz“ zeigt Soll/Haben-Paare mit Beträgen, „In Tabelle (CSV)…“ speichert die Auswahl für Excel, „Filter zurücksetzen“ löscht alles.

## Zuschläge und summierte Erfassung
Beide Verfahren sind optional. Standardmäßig hat ein Mitarbeiter nur einen Satz; Nacht-, Abend- und Überstunden und ihre Zuschläge werden aktiv, sobald sie im Zeiterfassungsbogen vorkommen. Die Zuschlagssätze sind ein Abschnitt der Bilanzierungsrichtlinie mit Gültigkeitsdatum: standardmäßig 20 % für Nacht, 0 % für Abend, 200 % für Überstunden (nie unter dem Minimum des Arbeitsgesetzbuchs). Die summierte Erfassung wird durch einen Abrechnungszeitraum im Arbeitsregime festgelegt (1, 2, 3, 4, 6 oder 12 Monate); Überstunden werden je Zeitraum gezählt.

## Gesperrter Zeitraum
Die Schaltfläche oben rechts legt das Datum fest, bis zu dem (einschließlich) Änderungen gesperrt sind. Ein leeres Feld hebt die Sperre auf.

## Schreiben und Buchen in der 1C-Basis

Schließen Sie 1C und wählen Sie zum Buchen oder Stornieren nur eine separate Kopie von 1Cv8.1CD. Daneben wird eine vollständige Sicherung angelegt. Die beiden neuesten bleiben erhalten. „Aus Beleg erstellen“ übernimmt Felder des gewählten Belegs. Die Übertragung neuer Belege ohne Vorlage und neuer Lohnbelege ist in 1C noch zu prüfen. Prüfen Sie jedes Ergebnis.

Bei der Belegauswahl für 1C erscheint das Unternehmen oder bei fehlendem Namen seine ID. Vor dem Schreiben muss jede angegebene Unternehmens-ID in der 1C-Kopie genau einen aktiven Treffer haben. Sonst stoppt der gesamte Vorgang. Der Bericht unterscheidet neue und bereits vorhandene Belege in der 1C-Kopie und zeigt das Buchungsergebnis separat.

Einzelne Belegvorgänge in einer 1CD-Kopie sind möglich. Ein vollständiger Export fehlt. Prüfen Sie jeden Beleg im Bericht und in 1C. Umsatzsteuer, Urlaubs- und Krankengeld, Warenverkauf und gesetzliche Meldungen sind noch unvollständig.

Wählen Sie einen oder mehrere Belege aus. Es gibt keine Vorauswahl. Prüfen Sie die Liste vor der Bestätigung, auch beim Storno. Personalverfügungen, Stundenzettel und Einstellungen bleiben in Oblik. Vorhandene Belege werden nicht überschrieben. Bei Abweichungen in unterstützten Kopffeldern entfällt die Buchung. Bericht, Beträge und Positionen in der Testkopie prüfen.

## Kassenbuch

Unter Bank und Kasse wählen Sie Währung und Zeitraum für KO-4 oder KO-3. Für Fremdwährungen gelten die Fremdwährungsbeträge der Konten 302. Legen Sie die erste Blattnummer des Jahres und das Zeilenlimit für KO-4 fest. Null bedeutet ein Blatt pro Tag. Der Saldo wird übertragen. Nach einer Warnung vor negativem Bestand können Sie weiterdrucken. Prüfen Sie die aktuelle Formularvorlage.

Vor dem Speichern eines Auszahlungsbelegs prüft Oblik den Bestand des Unternehmens in Landeswährung zum Belegzeitpunkt. Bei negativem Bestand können Sie abbrechen oder den angezeigten Saldo bestätigen.

## Sicherungen
„Sicherung…“ in der Datenbankliste speichert eine eigene Datenbankdatei. „Aus Liste entfernen“ löscht die Datei nicht.

## Prüfung der Sozialbeiträge

Öffnen Sie unter Lohn und Personal die Beitragsprüfung, wählen Sie einen Monat und erstellen Sie die Tabelle. Aktive Einträge sind nach Unternehmen, Position und Abrechnungsart gruppiert. Basis und Beitrag erscheinen mit und ohne Zuschlag. Korrekturen bleiben getrennt. Es wird keine XML-Datei erstellt und nichts an M.E.Doc gesendet.

## Excel

Im Stundenzettel oder in der Beitragsprüfung Monat wählen und Excel (.xlsx) anklicken. Die Arbeitsmappe zum Stundenzettel enthält Übersicht, Tageswerte mit Quelle und Zeichenerklärung. Sie zeigt die beim Export gespeicherten Daten. P-5 separat drucken. Änderungen in Excel ändern die Datenbank nicht. Personaldaten geschützt speichern.

Im Monatsblatt stehen unter den Codes die Stunden und rechts die Summen. Der Excel-Export vor dem Abschluss enthält Salden, Bewegungen und die Auswahl für 91. Die Arbeitsmappen sind getrennt.

## Unternehmen und Kasse

Bei mehreren Unternehmen vor dem Kassenbuchdruck das Unternehmen wählen. Buchungen ohne Unternehmen sind separat. Lagerabgänge und Zahlungszuordnung gelten nur für das gewählte Unternehmen. Der Steuerzweck der Charge muss ebenfalls übereinstimmen.

Im Kassenbuch Startdatum wählen und Nummern prüfen. Das gesamte Startjahr umfasst alle Kassen, getrennt nach Unternehmen und Richtung. 001 und 1 sind gleich. Mögliche Lücken werden von 1 bis zur höchsten Zahl geprüft. Belege über Nummer oder Datum öffnen. Keine Umnummerierung.

## Prüfung vor Abschluss

Unter Vorgänge die Ansicht vor dem Monatsabschluss öffnen. Monat wählen und bei Bedarf 91 einbeziehen. Anfangsbestände, Bewegungen und Endbestände je Unternehmen vergleichen. 79 und 443 dienen der Kontrolle. Das Ergebniskonto ist ein Hinweis. Keine Buchungen.

## Saldenliste nach Unternehmen

In der Saldenliste ein Unternehmen, alle oder nicht zugeordnete Buchungen wählen. Anfangssaldo, Bewegungen, Endsaldo, das aus der Zeile geöffnete Kontoblatt und dessen Analyse verwenden dieselbe Auswahl. Das Journal hat eigene Filter.

## Zeiterfassung prüfen

Vor der Abrechnung ⚠ im Stundenzettel öffnen. Fehlende Einträge, widersprüchliche Abwesenheiten, Planänderungen und Stundenabweichungen mit Belegen prüfen. Das Excel-Tagesblatt zeigt Hinweise ohne Korrektur.

## Ergebnisse verstehen

### Warum erscheint eine Nummer zweimal?

Unter Bank und Kasse das Kassenbuch öffnen, Startdatum wählen und Nummern prüfen. Auch bei einer Auswahl für März gilt das ganze Jahr je Unternehmen und Belegart. 001, 1 und 4 ergeben zweimal 1 und eine mögliche Lücke 2–3. Nummer oder Datum anklicken und mit dem Papierbeleg vergleichen. Die Nummern bleiben unverändert.

### Was bedeutet ⚠ im Stundenzettel?

Für Montag wurden sechs Stunden erfasst, später kam Urlaub für denselben Tag hinzu. Die Liste über der Tabelle zeigt Namen, Grund und Tage. Vor der Abrechnung den Eintrag mit dem Urlaubsbeleg vergleichen. Nichts wird gelöscht. Das Tagesblatt in Excel zeigt die Quelle der Stunden.

### Was bedeutet der Saldo vor Abschluss?

Unter Vorgänge den Monatsabschluss prüfen. Ein Anfangsbestand von 100 bleibt ohne Bewegung am Monatsende 100. Er stammt aus einer früheren Periode. Die Ansicht liest nur und bucht keine neuen Einnahmen.
