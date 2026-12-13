# oblik

🇺🇦 [Українська](../../README.md) · 🇬🇧 [English](README.en.md) · 🇩🇪 [Deutsch](README.de.md) · 🇪🇸 [Español](README.es.md) · 🇫🇷 [Français](README.fr.md) · 🇰🇷 [한국어](README.ko.md) · 🇯🇵 [日本語](README.ja.md) · 🇨🇳 [简体中文](README.zh-CN.md)

> Traduction ; le texte ukrainien fait foi.

Comptabilité de bureau écrite en Rust pour Windows et macOS. Sans serveur ; un fichier par entreprise.

**[⬇ Télécharger](https://github.com/RomanZavadaM/oblik/releases/latest)** — Windows : `*_windows-x64-portable.zip`, décompressez et lancez `oblik.exe` (WebView2 requis). macOS (Apple Silicon) : `*_macos-arm64-portable.zip`. Non signé.

## Dans la branche de test · `step1-import`

**Changements en test depuis v0.8.1. Travaillez sur une copie distincte des données.**

Le choix de l’entreprise dans la balance est repris dans la fiche et l’analyse. Le livre de caisse permet de choisir la devise, le premier numéro de feuille et le nombre de lignes et de repérer les numéros en double. Une alerte signale tout paiement entraînant un solde négatif en monnaie nationale.

La feuille de temps signale les jours à vérifier. Exportez vers Excel les pointages, le contrôle des cotisations et les soldes avant clôture. Aucune écriture ni déclaration automatique. Vérifiez séparément les formulaires et calculs.

Créer une pièce vierge et partir d’une pièce existante sont deux actions distinctes. Les champs et la structure du fichier sont contrôlés avant export. La prise en charge des nouvelles pièces dans 1C reste à vérifier.

[Résumé des changements](../releases/test-step1.md)

## Fonctions · v0.8.1
- domaines comptables dans un panneau à gauche et l’aide « Ordre des opérations » montrant l’enchaînement des documents ;
- import depuis 1C : export `.dt` ou fichier `1Cv8.1CD` (8.2.14) ;
- balance, fiches de comptes et de documents, analytique, journaux, recherche ;
- banque, caisse, opérations manuelles, transferts, sorties, réceptions, vente de services (FIFO) ;
- principaux formulaires imprimés (pièces de caisse, ordre de paiement, facture, attestation de service, bons de livraison, paie, etc.) ;
- paie (première version) et journal des écritures ;
- bordereaux de paie et paiement par caisse et banque ;
- politique comptable : taux, coordonnées et autres variables avec date « à compter du »;
- feuille de temps avec horaires ; impression du formulaire P-5, vue compacte et récapitulatif;
- ordres du personnel (embauche, mutation, congés, service militaire, départ) avec textes et impression ; logo;
- reprise de vos propres données dans une base 1C fraîchement importée;
- journal des écritures : filtre par compte, type de document, entreprise, contrepartie et montant ; recherche multi-mots avec `dt:361`, `ct:70`, `>500` ; synthèses, contrôles, CSV pour Excel ;
- majorations pour heures de nuit, de soirée et supplémentaires et décompte cumulé du temps de travail (facultatif) ;
- verrouillage des périodes clôturées ; interface en 8 langues.
- livre de caisse (KO-4) et registre des pièces de caisse (KO-3) ;
- écriture et validation des documents directement dans une copie de la base 1C (`1Cv8.1CD`), et annulation ;

## Pas encore disponible · v0.8.1
TVA, congés et maladie, vente de marchandises, déclarations, autres formulaires ; seules les copies de documents existants sont écrites dans la base 1C ; le transfert de nouvelles pièces de paie n’est pas encore testé. **Vérifiez sur une copie de vos données.**

📘 [Guide d’utilisation](fr/GUIDE.md)

## Compiler depuis les sources
`cargo test --workspace` · `cd app && cargo tauri build` (`tauri-cli` 2)

[Licence propriétaire](../../LICENSE.md) · © 2026 Roman Zavada
