# oblik

🇺🇦 [Українська](../../README.md) · 🇬🇧 [English](README.en.md) · 🇩🇪 [Deutsch](README.de.md) · 🇪🇸 [Español](README.es.md) · 🇫🇷 [Français](README.fr.md) · 🇰🇷 [한국어](README.ko.md) · 🇯🇵 [日本語](README.ja.md) · 🇨🇳 [简体中文](README.zh-CN.md)

> Übersetzung; maßgeblich ist der ukrainische Text.

Desktop-Buchhaltung in Rust für Windows und macOS. Ohne Server; jedes Unternehmen ist eine eigene Datei.

**[⬇ Herunterladen](https://github.com/RomanZavadaM/oblik/releases/latest)** — Windows: `*_windows-x64-portable.zip` entpacken und `oblik.exe` starten (WebView2 nötig). macOS (Apple Silicon): `*_macos-arm64-portable.zip`. Die Builds sind nicht signiert.

## Im Testzweig · `step1-import`

**Teständerungen seit v0.8.1. Nur mit einer separaten Datenkopie arbeiten.**

Die Unternehmensauswahl der Saldenliste gilt auch für Kontoblatt und Analyse. Im Kassenbuch lassen sich Währung, erste Blattnummer und Zeilenzahl wählen sowie doppelte Belegnummern finden. Bei negativem Kassenbestand in Landeswährung erscheint vor der Auszahlung ein Hinweis.

Der Stundenzettel markiert zu prüfende Tage. Zeiterfassung, Beitragsprüfung und Salden vor dem Monatsabschluss lassen sich nach Excel exportieren. Keine Buchung oder Meldung erfolgt dadurch. Formulare und Berechnungen separat prüfen.

Leere Belege und Belege auf Grundlage vorhandener Daten werden getrennt erstellt. Beim Export werden Felder und Dateistruktur geprüft. Die Übernahme neuer Belege in 1C ist noch zu prüfen.

[Änderungsübersicht](../releases/test-step1.md)

## Funktionen · v0.8.1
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

## Noch nicht vorhanden · v0.8.1
MwSt., Urlaubs- und Krankengeld, Warenverkauf, gesetzliche Berichte, weitere Formulare; in die 1C-Basis gelangen nur Kopien vorhandener Belege; die Übertragung neuer Lohnbelege ist noch nicht geprüft. **An einer Datenkopie prüfen.**

📘 [Benutzerhandbuch](de/GUIDE.md)

## Aus dem Quellcode bauen
`cargo test --workspace` · `cd app && cargo tauri build` (`tauri-cli` 2)

[Proprietäre Lizenz](../../LICENSE.md) · © 2026 Roman Zavada
