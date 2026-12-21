# Oblik

🇺🇦 [Українська](../../README.md) · 🇬🇧 [English](README.en.md) · 🇩🇪 [Deutsch](README.de.md) · 🇪🇸 [Español](README.es.md) · 🇫🇷 [Français](README.fr.md) · 🇰🇷 [한국어](README.ko.md) · 🇯🇵 [日本語](README.ja.md) · 🇨🇳 [简体中文](README.zh-CN.md)

> Übersetzung; maßgeblich ist der ukrainische Text.

Desktop-Buchhaltung in Rust für Windows und macOS. Jede Datenbank ist eine eigenständige `.oblik`-Datei. Kein Server erforderlich.

**[⬇ Herunterladen](https://github.com/RomanZavadaM/oblik/releases/latest)** — Windows: `*_windows-x64-portable.zip` entpacken und `oblik.exe` starten (WebView2 nötig). macOS (Apple Silicon): `*_macos-arm64-portable.zip`. Die Builds sind nicht signiert.

## Stabile Version · 0.15.2

**Der Import legt eine eigene Datei `.oblik` an. Änderungen darin aktualisieren `1Cv8.1CD` nicht automatisch. Schließen Sie 1C und arbeiten Sie mit einer separaten Kopie. Öffnen Sie die Datenbank nie gleichzeitig in beiden Programmen.**

Sichern Sie vor dem Update die Datei `.oblik` und verwahren Sie die ursprüngliche 1CD getrennt. Der Import vergleicht die SHA-256-Prüfsumme vor und nach dem Lesen. Bei großen Dateien dauert das länger. Vor dem Schreiben oder Aufheben einer Buchung prüft Oblik die Datei erneut und speichert nach Erfolg die neue Prüfsumme.

Die Unternehmensauswahl der Saldenliste gilt auch für Kontoblatt und Analyse. Im Kassenbuch lassen sich Währung, erste Blattnummer und Zeilenzahl wählen sowie doppelte Belegnummern finden. Bei negativem Kassenbestand in Landeswährung erscheint vor der Auszahlung ein Hinweis.

Der Stundenzettel markiert zu prüfende Tage. Zeiterfassung, Beitragsprüfung und Salden vor dem Monatsabschluss lassen sich nach Excel exportieren. Keine Buchung oder Meldung erfolgt dadurch. Formulare und Berechnungen separat prüfen.

Leere Belege und Belege auf Grundlage vorhandener Daten werden getrennt erstellt. Beim Export werden Felder und Dateistruktur geprüft. Die Übernahme neuer Belege in 1C ist noch zu prüfen.

[Änderungsübersicht](../releases/v0.15.2.md)

## Funktionen · v0.15.2
- Buchhaltungsbereiche in der linken Leiste und der Hinweis „Ablauf“ mit der Reihenfolge der Belege je Bereich;
- Import aus 1C: `.dt`-Export oder Datei `1Cv8.1CD` (8.2.14);
- Saldenliste, Kontenblätter und Belegansicht, Analytik, Journale, Suche;
- Bank, Kasse, manuelle Vorgänge, Umlagerung, Abschreibung, Wareneingang, Leistungsverkauf (FIFO);
- wichtigste Druckformulare (Kassenbelege, Zahlungsauftrag, Rechnung, Leistungsnachweis, Lieferscheine, Lohnliste u. a.);
- Lohnabrechnung (erste Version) und Buchungsjournal;
- Auszahlungslisten und Lohnzahlung danach über Kasse und Bank;
- Rechnungslegungsrichtlinie: Sätze, Firmendaten und andere Größen mit Datum „gültig ab“;
- Zeiterfassung mit Arbeitsplänen; Druck des Formulars P-5, Kompaktansicht und Übersicht;
- Personalanordnungen (Einstellung, Versetzung, Urlaub, Militärdienst, Entlassung) mit Texten und Druck; Logo;
- Übernahme eigener Daten in eine neu aus 1C importierte Datenbank;
- Buchungsjournal: Filter nach Konto, Belegart, Unternehmen, Geschäftspartner und Betrag; Mehrwortsuche mit `soll:361`, `haben:70`, `>500`; Zusammenfassungen, Prüfungen, CSV für Excel;
- Zuschläge für Nacht-, Abend- und Überstunden und summierte Arbeitszeiterfassung (optional);
- Sperre abgeschlossener Zeiträume; Oberfläche in 8 Sprachen.
- Kassenbuch (KO-4) und Journal der Kassenbelege (KO-3);
- erfasste Belege direkt in eine Kopie der 1C-Basis (`1Cv8.1CD`) schreiben, buchen und Buchung aufheben;
- Bereich Berichte: Kontenanalyse, universeller Konstruktor, Register, Saldo oder Stand zum Datum, gespeicherte Varianten und Berichtsarchiv;
- ESV- und Einkommensteueraufstellungen je Person; ESV-Summen in Datenbanken mit sechs Nachkommastellen korrigiert;
- XML für M.E.Doc (Entwurf): Hauptform, Anlage 1 und Anlage 4DF;
- Saldenabstimmung mit Geschäftspartner aus der Buchhaltung mit Excel;
- Schreiben nach 1C: Komprimierung der Indexschlüssel korrigiert (chdbfl meldet keine Inkonsistenz mehr), Belegkommentare werden geschrieben, Test eines Fehlers beim Schreiben;
- Druckformular der Saldenabstimmung, Anfangs- und Endsaldo im Kontenbericht, Bestände und Bewegungen mit Excel;
- Entwürfe für alle Belegarten aus der 1C-Konfiguration; Wiederherstellung der 1C-Datei aus der Sicherung nach fehlgeschlagenem Schreiben;
- Wehrerfassung: Auszüge aus dem Wehrpflichtigenregister (XLSX) mit Vorschau, Personenprofile und Importprotokoll;

## Noch nicht vorhanden · v0.15.2
Einzelne Belegvorgänge in einer 1CD-Kopie sind möglich. Ein vollständiger Export fehlt. Prüfen Sie jeden Beleg im Bericht und in 1C. Umsatzsteuer, Urlaubs- und Krankengeld, Warenverkauf und gesetzliche Meldungen sind noch unvollständig.

📘 [Benutzerhandbuch](de/GUIDE.md)

## Aus dem Quellcode bauen
`cargo test --workspace` · `cd app && cargo tauri build` (`tauri-cli` 2)

[Proprietäre Lizenz](../../LICENSE.md) · © 2026 Roman Zavada
