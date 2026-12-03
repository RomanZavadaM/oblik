# oblik

🇺🇦 [Українська](../../README.md) · 🇬🇧 [English](README.en.md) · 🇩🇪 [Deutsch](README.de.md) · 🇪🇸 [Español](README.es.md) · 🇫🇷 [Français](README.fr.md) · 🇰🇷 [한국어](README.ko.md) · 🇯🇵 [日本語](README.ja.md) · 🇨🇳 [简体中文](README.zh-CN.md)

> Ceci est une traduction ; le texte ukrainien fait foi.

Système comptable écrit en Rust pour Windows et macOS. Le projet en est à ses débuts. Disponible :
- liste des bases (créer, ajouter, renommer, sauvegarder, retirer) ;
- import depuis 1C dans une nouvelle base : export `.dt` ou le fichier `1Cv8.1CD` lui-même (format 8.2.14 ; 1C doit être fermé pendant la copie) : référentiels, documents, registres, écritures ;
- sections par fonction (banque et caisse, achats, ventes, stock, paie, opérations, etc.) et journaux de documents ;
- saisie des encaissements et décaissements de caisse et de banque et des opérations manuelles : écritures, analytique, imputation sur la dette la plus ancienne, livre des recettes ; copie, modification, suppression ;
- transferts et sorties de stock avec lots FIFO (séparés par affectation fiscale), réceptions de marchandises et services avec imputation des avances, vente de services ;
- verrouillage des périodes clôturées (bouton en haut à droite) ;
- balance (soldes nets) et fiche de compte ;
- analytique du compte avec soldes détaillés et accès aux écritures ;
- fiche du document : informations, parties tabulaires, écritures, mouvements des registres ;
- consultation, recherche, filtre par dates et regroupement avec totaux dans toute table importée ;
- interface en huit langues ; la langue principale du projet est l’ukrainien.

**Version d’essai : vérifiez sur une copie de vos données.** Les documents importés de 1C ne sont pas modifiés. Les registres de TVA, du personnel et de paie ne sont pas encore alimentés ; les ventes de marchandises et les formulaires à suivi strict ne peuvent pas être saisis ; les documents antidatés ne recomptabilisent pas les suivants ; il n’y a pas d’export vers 1C. L’imputation des avances fournisseurs ne prend en compte que les paiements des 62 derniers jours. Il n’existe pas de version stable. Les utilisateurs, mots de passe et certificats 1C ne sont pas transférés. La base n’est pas chiffrée.

📘 [Guide d’utilisation](fr/GUIDE.md)

## Structure
| Dossier | Contenu |
|---|---|
| `app` | fenêtres (Tauri) ; sans logique comptable |
| `crates/core` | noyau comptable : comptes, écritures, balance, consultation |
| `crates/storage` | fichiers de base et leur liste |
| `crates/import-1c` | import depuis 1C |

## Compilation
`cargo test --workspace` ; l’application : `cd app && cargo tauri build` (`tauri-cli` 2 requis). `python3 tools/i18n_check.py` vérifie que les traductions sont complètes. GitHub Actions contrôle et compile pour Windows et macOS ; chaque compilation est publiée dans Releases comme version d’essai. Elles ne sont pas signées.

Pour essayer sans installer : `*-portable.zip`. L’archive contient un dossier portant le numéro de version (`Oblik-0.1.0-test.N`). Sous Windows, décompressez et lancez `oblik.exe` depuis ce dossier (WebView2 requis, inclus dans Windows 11) ; la liste des bases et les données de fenêtre (`webview`) restent à côté du programme : supprimer le dossier suffit. Il doit être accessible en écriture. Sous macOS il contient `Oblik.app` ; la liste des bases est dans le dossier de réglages habituel.

Licence : propriétaire, [LICENSE.md](../../LICENSE.md). Copyright © 2026 Roman Zavada.

Règles et point d’entrée (en ukrainien) : [START_HERE.md](../../START_HERE.md).
