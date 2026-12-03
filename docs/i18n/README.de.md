# oblik

🇺🇦 [Українська](../../README.md) · 🇬🇧 [English](README.en.md) · 🇩🇪 [Deutsch](README.de.md) · 🇪🇸 [Español](README.es.md) · 🇫🇷 [Français](README.fr.md) · 🇰🇷 [한국어](README.ko.md) · 🇯🇵 [日本語](README.ja.md) · 🇨🇳 [简体中文](README.zh-CN.md)

> Dies ist eine Übersetzung; maßgeblich ist der ukrainische Text.

Ein in Rust geschriebenes Buchhaltungssystem für Windows und macOS. Das Projekt steht am Anfang. Vorhanden:
- Datenbankliste (erstellen, hinzufügen, umbenennen, sichern, entfernen);
- Import aus 1C in eine neue Datenbank: `.dt`-Export oder die Datei `1Cv8.1CD` selbst (Format 8.2.14; 1C muss beim Kopieren geschlossen sein): Stammdaten, Belege, Register, Buchungen;
- Bereiche nach Funktionen (Bank und Kasse, Einkauf, Verkauf, Lager, Lohn, Vorgänge u. a.) und Belegjournale;
- Erfassung von Kassenein- und -ausgängen, Bankein- und -ausgängen und manuellen Vorgängen: Buchungen, Analytik, Verrechnung mit der ältesten Schuld, Einnahmenbuch; Kopieren, Ändern, Löschen;
- Umlagerung und Abschreibung von Waren mit FIFO-Chargen (getrennt nach steuerlicher Zweckbestimmung), Wareneingang und Leistungen mit Anzahlungsverrechnung, Verkauf von Leistungen;
- Sperre abgeschlossener Zeiträume (Schaltfläche oben rechts);
- Saldenliste (saldiert) und Kontenblatt;
- Kontoanalytik mit unsaldierten Salden und Sprung zu den Buchungen;
- Belegansicht: Angaben, Tabellenteile, Buchungen, Registerbewegungen;
- Ansicht, Suche, Zeitraumfilter und Gruppierung mit Summen in jeder importierten Tabelle;
- Oberfläche in acht Sprachen; Hauptsprache des Projekts ist Ukrainisch.

**Testversion: an einer Kopie der Daten prüfen.** Aus 1C importierte Belege werden nicht verändert. USt-, Personal- und Lohnregister werden bei der Erfassung noch nicht gefüllt; Warenverkauf und Formulare mit strenger Nachweispflicht sind nicht erfassbar; rückdatierte Belege buchen spätere nicht neu; es gibt keinen Export nach 1C. Die Anzahlungsverrechnung berücksichtigt nur Zahlungen der letzten 62 Tage. Es gibt keine stabilen Versionen. 1C-Benutzer, Kennwörter und Zertifikate werden nicht übernommen. Die Datenbank ist nicht verschlüsselt.

📘 [Benutzerhandbuch](de/GUIDE.md)

## Aufbau
| Ordner | Inhalt |
|---|---|
| `app` | Fenster (Tauri); ohne Buchhaltungslogik |
| `crates/core` | Buchhaltungskern: Konten, Buchungen, Saldenliste, Ansicht |
| `crates/storage` | Datenbankdateien und ihre Liste |
| `crates/import-1c` | Import aus 1C |

## Bauen
`cargo test --workspace`; Programm: `cd app && cargo tauri build` (`tauri-cli` 2 nötig). `python3 tools/i18n_check.py` prüft die Vollständigkeit der Übersetzungen. GitHub Actions prüft und baut für Windows und macOS; jeder Build erscheint unter Releases als Testversion (Pre-Release). Sie sind nicht signiert.

Zum Ausprobieren ohne Installation: `*-portable.zip`. Das Archiv enthält einen Ordner mit Versionsnummer (`Oblik-0.1.0-test.N`). Unter Windows entpacken und `oblik.exe` daraus starten (WebView2 nötig, in Windows 11 enthalten); Datenbankliste und Fensterdaten (`webview`) liegen neben dem Programm, zum Entfernen genügt das Löschen des Ordners. Der Ordner muss beschreibbar sein. Unter macOS enthält er `Oblik.app`; die Datenbankliste liegt im üblichen Einstellungsordner.

Lizenz: proprietär, [LICENSE.md](../../LICENSE.md). Copyright © 2026 Roman Zavada.

Regeln und Einstieg (auf Ukrainisch): [START_HERE.md](../../START_HERE.md).
