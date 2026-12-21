# Oblik

🇺🇦 [Українська](../../README.md) · 🇬🇧 [English](README.en.md) · 🇩🇪 [Deutsch](README.de.md) · 🇪🇸 [Español](README.es.md) · 🇫🇷 [Français](README.fr.md) · 🇰🇷 [한국어](README.ko.md) · 🇯🇵 [日本語](README.ja.md) · 🇨🇳 [简体中文](README.zh-CN.md)

> Traduction ; le texte ukrainien fait foi.

Comptabilité de bureau en Rust pour Windows et macOS. Chaque base est un fichier `.oblik` indépendant. Aucun serveur requis.

**[⬇ Télécharger](https://github.com/RomanZavadaM/oblik/releases/latest)** — Windows : `*_windows-x64-portable.zip`, décompressez et lancez `oblik.exe` (WebView2 requis). macOS (Apple Silicon) : `*_macos-arm64-portable.zip`. Non signé.

## Version stable · 0.15.2

**L’import crée un fichier `.oblik` distinct. Les changements ne mettent pas automatiquement à jour `1Cv8.1CD`. Fermez 1C et travaillez sur une copie séparée. N’ouvrez jamais la même base dans les deux applications à la fois.**

Avant la mise à jour, sauvegardez `.oblik` et conservez le fichier 1CD d’origine à part. L’import compare les empreintes SHA-256 avant et après lecture. Cette étape prend du temps sur les grandes bases. Oblik vérifie le fichier avant toute écriture ou annulation de validation et enregistre la nouvelle empreinte en cas de succès.

Le choix de l’entreprise dans la balance est repris dans la fiche et l’analyse. Le livre de caisse permet de choisir la devise, le premier numéro de feuille et le nombre de lignes et de repérer les numéros en double. Une alerte signale tout paiement entraînant un solde négatif en monnaie nationale.

La feuille de temps signale les jours à vérifier. Exportez vers Excel les pointages, le contrôle des cotisations et les soldes avant clôture. Aucune écriture ni déclaration automatique. Vérifiez séparément les formulaires et calculs.

Créer une pièce vierge et partir d’une pièce existante sont deux actions distinctes. Les champs et la structure du fichier sont contrôlés avant export. La prise en charge des nouvelles pièces dans 1C reste à vérifier.

[Résumé des changements](../releases/v0.15.2.md)

## Fonctions · v0.15.2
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
- section Rapports : analyse de compte, constructeur universel, registres, solde ou état à une date, variantes enregistrées et archive des rapports;
- états ESV et impôt sur le revenu par personne ; montants ESV corrigés dans les bases à six décimales;
- XML pour M.E.Doc (brouillon) : formulaire principal, annexe 1 et annexe 4DF;
- rapprochement avec un tiers d’après la comptabilité, avec Excel;
- écriture dans 1C : compression des clés d’index corrigée (chdbfl ne signale plus d’incohérence), commentaires des pièces écrits, test d’une panne pendant l’écriture;
- rapprochement imprimable, soldes initial et final dans le rapport de compte, stocks et mouvements avec Excel ;
- brouillons de tous les types de documents de la configuration 1C ; restauration du fichier 1C depuis la sauvegarde après une écriture échouée ;
- enregistrement militaire : extraits du Registre des assujettis au service militaire (XLSX) avec aperçu, profils des personnes et journal des importations ;

## Pas encore disponible · v0.15.2
Certaines opérations sur les pièces sont disponibles dans une copie 1CD. L’export complet de la base reste indisponible. Contrôlez chaque résultat dans le rapport et dans 1C. La TVA, les congés payés, les indemnités maladie, les ventes de marchandises et les déclarations réglementaires restent incomplètes.

📘 [Guide d’utilisation](fr/GUIDE.md)

## Compiler depuis les sources
`cargo test --workspace` · `cd app && cargo tauri build` (`tauri-cli` 2)

[Licence propriétaire](../../LICENSE.md) · © 2026 Roman Zavada
