# oblik

🇺🇦 [Українська](../../README.md) · 🇬🇧 [English](README.en.md) · 🇩🇪 [Deutsch](README.de.md) · 🇪🇸 [Español](README.es.md) · 🇫🇷 [Français](README.fr.md) · 🇰🇷 [한국어](README.ko.md) · 🇯🇵 [日本語](README.ja.md) · 🇨🇳 [简体中文](README.zh-CN.md)

> Traduction ; le texte ukrainien fait foi.

Comptabilité de bureau écrite en Rust pour Windows et macOS. Sans serveur ; un fichier par entreprise.

**[⬇ Télécharger](https://github.com/RomanZavadaM/oblik/releases/latest)** — Windows : `*_windows-x64-portable.zip`, décompressez et lancez `oblik.exe` (WebView2 requis). macOS (Apple Silicon) : `*_macos-arm64-portable.zip`. Non signé.

## Fonctions
- import depuis 1C : export `.dt` ou fichier `1Cv8.1CD` (8.2.14) ;
- balance, fiches de comptes et de documents, analytique, journaux, recherche ;
- banque, caisse, opérations manuelles, transferts, sorties, réceptions, vente de services (FIFO) ;
- principaux formulaires imprimés (pièces de caisse, ordre de paiement, facture, attestation de service, bons de livraison, paie, etc.) ;
- paie (première version) et journal des écritures ;
- bordereaux de paie et paiement par caisse et banque ;
- verrouillage des périodes clôturées ; interface en 8 langues.

## Pas encore disponible
TVA, indemnités de congés et de maladie, vente de marchandises, états, autres formulaires imprimés, export vers 1C. **Vérifiez sur une copie de vos données.**

📘 [Guide d’utilisation](fr/GUIDE.md)

## Compiler depuis les sources
`cargo test --workspace` · `cd app && cargo tauri build` (`tauri-cli` 2)

[Licence propriétaire](../../LICENSE.md) · © 2026 Roman Zavada
