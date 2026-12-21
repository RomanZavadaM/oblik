# Guide d’utilisation

**Oblik 0.15.2 · Version stable**

🇺🇦 [Українська](../../GUIDE.md) · 🇬🇧 [English](../en/GUIDE.md) · 🇩🇪 [Deutsch](../de/GUIDE.md) · 🇪🇸 [Español](../es/GUIDE.md) · 🇫🇷 [Français](../fr/GUIDE.md) · 🇰🇷 [한국어](../ko/GUIDE.md) · 🇯🇵 [日本語](../ja/GUIDE.md) · 🇨🇳 [简体中文](../zh-CN/GUIDE.md)

**0.15** — Nouveau : « Enregistrement militaire » dans le personnel : chargement d’extraits du Registre des assujettis au service militaire (XLSX) avec aperçu avant application, profils des personnes et journal des importations ; report dans une base fraîchement chargée.

**0.14** — Nouveau : section « Tous les documents » : brouillon d’un document de n’importe quel type de la configuration 1C, avec des champs typés et des références choisies dans les catalogues ; les brouillons n’entrent ni dans la comptabilité ni dans le fichier 1C; écriture dans 1C : si l’écriture échoue, `1Cv8.1CD` est restauré depuis la sauvegarde à son état antérieur.

**0.13** — Nouveau : « Formulaire imprimable » dans le rapprochement (mêmes lignes et zones de signature) et soldes d’ouverture et de clôture des comptes choisis dans le rapport et l’analyse de compte.

Nouveau : Rapports → Marchandises et matériaux → « Stocks et mouvements » : quantité et montant d’ouverture, entrées, sorties et clôture par article et entrepôt (comptes 20, 22, 28), avec Excel. Lecture seule ; les quantités d’articles différents ne sont pas additionnées.

Après un déplacement, retirez l’ancienne entrée de la liste. Le fichier reste intact. Ajoutez le fichier existant depuis son nouvel emplacement. Chaque copie peut avoir son propre nom.

Rapports → Règlements → Rapprochement d’après la comptabilité : choisissez un tiers et une période pour voir le solde d’ouverture, les pièces au débit et au crédit, les mouvements et le solde de clôture des comptes 36, 37, 63 et 68 (compensé). Lecture seule ; ce n’est pas un document signé, vérifiez avant envoi. Le bouton « Excel (.xlsx) » enregistre le même rapprochement dans un classeur.

ESV → XML pour M.E.Doc (brouillon) : renseignez les coordonnées de l’entreprise et du signataire (JSON), choisissez Créer le XML et un dossier : le programme écrit le formulaire principal J0500111 et l’annexe 1 J0510111 du mois choisi (à partir de juillet 2026). Importez les fichiers dans M.E.Doc (Fichier → Importer → Importer des rapports) ; ajoutez l’annexe au paquet du formulaire principal. Employeurs ordinaires uniquement : les arrêts maladie et les personnes en situation de handicap exigent l’autorisation verified_cases, car M.E.Doc ne les a pas encore confirmés. Une personne doit vérifier et signer le rapport avant le dépôt. Avec la case « Ajouter l’impôt sur le revenu (annexe 4DF) », le programme produit aussi l’annexe 4DF J0510411 (calculé d’après le registre de l’impôt, payé d’après les règlements, prélèvement militaire).

Correction : le contrôle ESV et l’état ESV par personne fonctionnent désormais quand le champ Montant du registre a six décimales, comme dans les vraies bases 1C. Auparavant, une erreur de précision s’affichait. Les montants sont additionnés en pleine précision et arrondis au centime une fois par groupe.

Rapports → Rapports comptables standard → Analyse de compte. Choisissez le compte et la période puis générez le rapport. Dépliez chaque compte de contrepartie pour voir les écritures. Synthèse Excel exporte les totaux par groupe et Excel (.xlsx) le détail. Les deux tiennent compte de la recherche.

Dans un rapport par compte ou l’analyse de compte, choisissez Archiver. Les lignes du rapport sont enregistrées dans cette base comme un exemplaire distinct et daté. Ouvrez-le dans Rapports → Archives des rapports générés : les totaux ne changent pas si les écritures sont modifiées, et Excel (.xlsx) utilise les lignes enregistrées sans recalcul. Après confirmation, un exemplaire peut être retiré ; les écritures ne sont pas touchées. C’est un résultat conservé, pas un dépôt de déclaration. Les archives sont transférées avec les autres données propres de la base.

Les archives fonctionnent aussi pour les registres : dans Rapports → Registres, après Afficher, choisissez Archiver. La sélection actuelle est enregistrée (jusqu’à 10 000 lignes et 500 000 cellules), comme pour Excel. Consultation, Excel et retrait fonctionnent comme pour un rapport par compte.

Section ESV → État par personne : affiche pour le mois, par personne, le numéro fiscal, les écritures, le montant calculé, la base, la cotisation et le complément du registre ESV, avec un total ; Excel par personne l’enregistre dans un classeur. Ce sont des données de contrôle du registre, pas une déclaration fiscale ni un fichier pour M.E.Doc : le code de formulaire et le schéma XSD de 2026 ne sont pas encore confirmés.

ESV → État de l’impôt sur le revenu par personne : affiche pour le mois le revenu et l’impôt calculés par personne et type de revenu d’après le registre, avec un total ; Excel de l’impôt par personne l’enregistre dans un classeur. Paiement et reversement ne sont pas calculés ici. Ce sont des données de contrôle, pas l’annexe 4DF ni un fichier à déposer.

L’import mémorise désormais quelles colonnes d’un registre sont des dimensions et des ressources (réimportez la base : les anciens fichiers ne l’ont pas). Dans Rapports → Registres, indiquez la date « au » et choisissez Solde ou coupe à la date : pour un registre de cumul avec type de mouvement, le solde par dimensions (entrées moins sorties, groupes à solde nul masqués) ; pour un registre d’informations, le dernier enregistrement de chaque combinaison de dimensions. Archiver conserve le résultat.

Dans un rapport par compte ou registre, choisissez Enregistrer la variante et donnez-lui un nom. Rouvrez-la dans Rapports pour consulter les données actuelles de cette base. L’étoile la place en tête. Après confirmation, × retire seulement les paramètres. Les résultats ne sont pas archivés.

Rapports → Créateur de rapports → Registres. Choisissez un registre importé d’informations ou de cumul et filtrez les lignes. La période est disponible pour les lignes datées. Ouvrez un groupe pour voir le détail. Excel exporte le détail filtré dans la limite de 10 000 lignes et 500 000 cellules. Les soldes et dernières valeurs à une date ne sont pas calculés.

Choisissez le premier compte, cliquez sur ＋ puis choisissez le suivant. Les comptes épinglés et le compte courant sont inclus. Cliquez sur × pour détacher un compte. Les sous-comptes ne sont pas comptés deux fois.

Rapports → Créateur de rapports → Rapport par compte. Dans la base de la société, choisissez la période, le compte et éventuellement un axe analytique. Générez le rapport, choisissez les colonnes, recherchez, triez, groupez par mois et ouvrez les pièces liées. Excel reprend les lignes filtrées et le total général sans sous-totaux. Réduisez la période au-delà de 50 000 lignes. Cliquez sur le sous-total pour masquer ou afficher les écritures. Excel inclut les lignes masquées.

Une base par société. Les virements entre sous-comptes apparaissent séparément au débit et au crédit. Ouvrez une ligne liée puis utilisez Retour. Régénérez le rapport après modification.

## Vérification de la source et mise à jour

Sous Windows x64, choisissez l’installeur `.exe` ou le ZIP portable. Sur Mac Apple Silicon, choisissez `.dmg` ou ZIP. Les fichiers ne sont pas signés. Comparez le SHA-256 à `SHA256SUMS.txt`.

**L’import crée un fichier `.oblik` distinct. Les changements ne mettent pas automatiquement à jour `1Cv8.1CD`. Fermez 1C et travaillez sur une copie séparée. N’ouvrez jamais la même base dans les deux applications à la fois.**

Avant la mise à jour, sauvegardez `.oblik` et conservez le fichier 1CD d’origine à part. L’import compare les empreintes SHA-256 avant et après lecture. Cette étape prend du temps sur les grandes bases. Oblik vérifie le fichier avant toute écriture ou annulation de validation et enregistre la nouvelle empreinte en cas de succès.

Si la base a changé, arrêtez-vous. Conservez les deux fichiers, importez une copie récente du fichier 1CD sous un autre nom et comparez pièces et soldes. Les anciennes bases sans empreinte et les imports `.dt` restent consultables, mais l’écriture dans 1CD est bloquée. Recherchez les doublons avant de transférer vos données.

Après une interruption, ne relancez pas immédiatement l’écriture. Gardez le rapport, les deux fichiers et la sauvegarde `.before-oblik-…`. Vérifiez le résultat sur une autre copie. La récupération automatique et le cycle complet entre 1C et Oblik restent à valider.

[Résumé des changements](../../releases/v0.15.2.md)

## Langue
Choisissez la langue en haut à droite de la liste des bases. Le choix est mémorisé. Seul l’affichage du programme est traduit : les noms de comptes, documents et champs issus de la configuration 1C et les données des référentiels restent tels que dans la base.

La **période de travail** (en haut) limite les listes de documents et le journal : mois, trimestre, année, depuis l’an dernier ou toutes les années, à partir de la dernière date de la base. Les dates d’une liste restent modifiables. Les **référentiels** sont répartis en quotidiens, paramétrage comptable, nomenclatures et autres.

## Importer depuis 1C
1. Fermez 1C et copiez le fichier `1Cv8.1CD` (ou faites un export `.dt` depuis le Configurateur).
2. « Importer depuis 1C… », saisissez le nom de l’entreprise, choisissez la copie et l’emplacement de la nouvelle base (`.oblik`).
3. Attendez le message indiquant le nombre de tables, de lignes et d’écritures.
4. Comparez la balance de plusieurs périodes avec 1C.

## Consultation
Un clic sur l’en-tête trie la colonne ; le champ en dessous filtre (Entrée) ; pour les nombres : `>100` ou `100..200`. Les sections à gauche regroupent les journaux par fonction ; au-dessus du journal, « Ordre des opérations » montre l’enchaînement des documents et ouvre celui choisi ; « Toutes les données » montre chaque table importée. « Balance » → compte → fiche de compte → document. La fiche permet de choisir un axe analytique.

## Liens
Chaque valeur soulignée en pointillés ouvre la fiche de son objet. « Utilisations », en bas, liste référentiels, documents, registres et écritures qui le citent ; on peut continuer de là. « Retour » remonte la chaîne.

## Formulaires imprimés
Les boutons « Imprimer : … » de la fiche ouvrent le formulaire rempli ; « Imprimer » ouvre la boîte système, d’où l’on peut enregistrer un PDF. Disponibles : pièces de caisse KO-1 et KO-2, ordre de paiement, facture, attestation de service, bon de livraison, note comptable, compensation, rapprochement, bordereau de paie, attestation de revenus. Ils sont en ukrainien et pas encore vérifiés avec les modèles officiels en vigueur.

Modèle personnel : placez un fichier HTML dans le dossier `forms` à côté de la base : `ko1.html` ou `ko1@2027-01-01.html` (selon la date du document). Noms : `ko1`, `ko2`, `payment`, `bill`, `act`, `waybill`, `note`, `offset`, `reconciliation`, `payroll`, `income`. Champs `{{…}}` : voir `crates/core/forms`.

Également : note de frais, facture fiscale, formulaires de paie, ordres du personnel, procuration, lettre de voiture, M-4, M-11, inventaire, formulaires d’immobilisations, attestations. Noms des modèles : `advance`, `taxinvoice`, `payslip`, `pdfo`, `timesheet`, `registry`, `registry_tax`, `benefit`, `p1`, `p4`, `person`, `proxy`, `proxy_blank`, `ttn`, `m11`, `m4`, `bill_in`, `prices`, `inventory`, `inventory_diff`, `os_inventory`, `os_diff`, `os_order`, `oz1`, `oz6`, `na1`, `na2`, `income_subsidy`, `income_social`, `income_pension`. Un modèle personnel peut utiliser tout attribut par son nom interne : `{{doc.Name}}`, `{{#part.Name}}…{{/part.Name}}`, `{{sum.Part.Name}}`.

**Modifier un formulaire.** « Modifier » permet de corriger le texte directement sur le formulaire ; ce qui est affiché est imprimé. « Enregistrer les modifications » (ou quitter) conserve la modification dans la base pour ce document ; « Annuler » abandonne le non enregistré ; « Rétablir d’après les données » (deux clics) la supprime. Les données comptables ne changent pas. Si le document change ensuite, un avertissement s’affiche.
**Documents de caisse.** Les KO-1, KO-2 et bordereaux de paie en espèces comptabilisés affichent les données comptables. Cliquez sur « Afficher mes modifications » pour consulter les anciennes retouches, puis sur « Afficher les données actuelles » pour revenir à l’impression. Après comptabilisation, les retouches ne peuvent être ni modifiées ni supprimées. Pour les autres formulaires, la comparaison est disponible si les données ou le modèle ont changé.

Vérifiez la devise et les totaux par compte. Traitez les alertes avant émission. Insérez `{{#cash_mismatch}}…{{/cash_mismatch}}` dans vos modèles de bons. Ne remplacez pas le matricule par le numéro fiscal. Les listes de paiement en espèces sont regroupées par lots de 12 personnes maximum. Vérifiez les champs vides, les totaux, les signatures et les sauts de page du PDF. La liste bancaire conserve des colonnes distinctes pour le numéro fiscal et le compte.

## Saisir des documents
Dans un journal, appuyez sur « + Nouveau ». « Afficher les écritures » n’enregistre rien ; « Enregistrer et comptabiliser » enregistre. Seuls les documents saisis dans ce programme sont modifiables ou supprimables ; tout document de ces types peut être copié.

## Tous les documents (brouillons)
La section « Tous les documents » permet de saisir un document de n'importe quel type de la configuration 1C : l'en-tête et les parties tabulaires suivent les types de champs, et les références se choisissent dans les listes des catalogues. Ce sont des brouillons : ils sont enregistrés dans la base, mais n'entrent ni dans la comptabilité ni dans le fichier 1C tant qu'il n'existe pas de règles de comptabilisation pour le type. La liste des types est enregistrée lors du « Chargement depuis 1C » ; les bases chargées auparavant doivent donc être rechargées.

## Journal des écritures
Toutes les écritures de la période par date. Filtrez par compte débit et crédit (code, sous-comptes inclus), par texte du libellé, du document ou de l’analytique, ou par montant exact. Une ligne ouvre le document.

## Arrêtés du personnel
Onglet « Arrêtés » : congé sans solde, congé annuel, service militaire, licenciement. Choisissez le type, « + Arrêté », ajoutez salariés et périodes, enregistrez. La feuille de temps et la paie reprennent absences et départs directement des arrêtés. « Prolonger au mois suivant » prépare un nouvel arrêté pour les congés sans solde se terminant au mois choisi. « Imprimer » affiche un texte type en ukrainien (noms au nominatif), modifiable et enregistrable. Arrêté d’embauche : choisissez une personne du répertoire ou saisissez-en une nouvelle (nom complet, numéro fiscal, date de naissance), poste, service, salaire et premier jour de travail. Après enregistrement, le salarié apparaît dans la feuille de temps et la paie. L’embauche ne peut pas être supprimée tant qu’il existe des saisies, arrêtés ou calculs à son nom. Le programme ne produit pas la déclaration d’embauche au fisc. Arrêté de mutation : salarié, date « Du » et seulement ce qui change — poste, service ou salaire. À partir de cette date, la feuille de temps, le P-5 et la paie appliquent les nouvelles conditions ; une mutation en cours de mois donne deux lignes. Les mois antérieurs ne changent pas. L’arrêté ne remplace pas les données RH issues de 1C. Le filtre par service du bordereau de paiement ne tient pas encore compte des mutations. Vérifiez les textes avant la première utilisation.

Le logo des imprimés se définit dans « Politique comptable », données de l’entreprise.

Les arrêtés, la feuille de temps et les autres données absentes de 1C sont conservés dans la base du programme. Un nouvel import depuis 1C crée une nouvelle base. Pour y transférer vos données, sélectionnez la nouvelle base, cliquez sur « Transférer mes données… » et indiquez l’ancien fichier, juste après l’import et avant toute saisie. Le programme liste ce qui n’a pas été transféré (salarié absent, document semblable déjà dans 1C, etc.) : vérifiez-le à la main. Les données de l’ancienne base ne changent pas et une copie de la nouvelle d’avant le transfert reste à côté. Les modifications de registres 1C faites via la politique comptable par les versions précédentes n’étaient pas suivies : ressaisissez-les.

« Charger depuis un tableau… » saisit les arrêtés pris hors du programme depuis un fichier CSV (UTF-8, séparateur « ; »). Première ligne : `вид;номер;дата;працівник;з;по;підстава` ; type : `unpaid`, `annual`, `military` ou `dismiss` ; nom complet comme dans la base. Les arrêtés déjà enregistrés ne sont pas répétés et les lignes inutilisables sont listées.

## Feuille de temps
L’onglet « Feuille de temps » présente le mois par salarié et par jour. Choisissez une marque (codes du formulaire P-5), éventuellement les heures, de nuit, de soirée ou supplémentaires, puis cliquez sur les jours. « Remplir depuis le planning » reporte le planning sur les jours ouvrés vides ; ces marques sont en italique et les saisies existantes sont conservées.

Cliquez sur un nom pour définir le régime avec une date « En vigueur à partir du » : par jours de la semaine ou cycle de postes (ex. 2/2). Sans entrée : semaine de cinq jours de 8 heures.

Une absence de longue durée (par ex. un congé sans solde sous la loi martiale) se saisit une seule fois au même endroit : « Du », « Au », type et justificatif. « Au » vide signifie sans terme ; saisissez la date de fin au retour de la personne. La feuille de temps marque elle-même ces jours, et une marque saisie à la main pour un jour donné prime. Qui n’a pas travaillé de tout le mois et n’a pas d’absence payée n’apparaît pas dans la paie ; pour un mois partiel, les jours hors absence sont payés.

Quand tous les jours prévus sont renseignés, la paie reprend les jours et heures travaillés. Congés, maladie, missions, travail les jours de repos et heures de nuit se saisissent à la main — le programme le signale. Impression : « Imprimer : formulaire P-5 » donne le formulaire type ukrainien avec codes et totaux ; « Imprimer : relevé compact » une ligne par personne ; « Imprimer : synthèse » la norme, le temps travaillé et les absences du mois. Format A4 paysage. Les données viennent des saisies : remplissez d’abord la feuille.

## Paie
« Remplir » reprend les salariés et les taux de la base et calcule les éléments de paie, l’impôt sur le revenu, la contribution militaire et la cotisation sociale. Vérifiez les avertissements, corrigez, cliquez sur « Recalculer » et enregistrez. Un « Acompte » ne passe aucune écriture. Pas encore automatiques : congés, maladie, indexation, complément au salaire minimum (avertissement seulement) ; l’avantage fiscal est choisi par vous.

## Versement des salaires
Dans le bordereau de paiement (caisse ou banque), choisissez le mois et le type (paiement régulier, acompte, virement des cotisations) puis « Remplir ». Le programme reprend les dettes à la date du bordereau, arrondit, reporte les kopecks restants au mois suivant et affiche les impôts. Retirez les lignes en trop, cliquez sur « Recalculer » et enregistrez. Le bordereau ne génère pas d’écritures. Pour payer, créez un ordre de décaissement (bordereau de caisse) ou un débit bancaire (bordereau bancaire) avec l’opération de paiement des salaires et ajoutez le bordereau : les écritures en découlent. Vérifiez les cotisations avant le virement ; elles sont modifiables.

## Enregistrement militaire
L’onglet « Enregistrement militaire » (section « Paie et personnel ») reprend dans la base les données d’un extrait du Registre des assujettis au service militaire, obtenu dans l’application Diia sous forme de fichier XLSX. Deux formulaires sont lus : «Відомості персонального обліку» et «Інформація про працівників». Tout autre fichier est refusé avec une explication.

1. Cliquez sur « Choisir le fichier d’extrait… ». Un aperçu s’affiche ; rien n’est encore écrit dans la base.
2. Vérifiez la colonne « Statut ». La personne est recherchée par son numéro fiscal (RNOKPP), sinon par son nom complet et sa date de naissance. États possibles : « Trouvé », « Absent de la base », « Plusieurs correspondances », « Contradiction », « Aucune donnée pour le rapprochement ». Seules les lignes « Trouvé » sont appliquées ; les autres sont ignorées avec le motif, à vérifier à la main.
3. Choisissez le mode. « Compléter les champs vides » n’écrit que ce qui manque au profil. « Mettre à jour depuis le registre et compléter » remplace en outre les valeurs différentes.
4. Cliquez sur « Appliquer ».

Plus bas figurent « Profils » et « Journal des importations » : date, fichier, mode, nombres de lignes et début de la somme de contrôle du fichier. Le programme ne crée pas de nouvelles personnes, une valeur vide de l’extrait n’efface rien, et ni les données de passeport, ni les adresses, ni le fichier lui-même ne sont conservés. « Transférer mes données… » reporte les profils et le journal dans une base fraîchement chargée.

Le rapprochement manuel, la modification des profils, le journal des démarches avec échéances et l’état destiné au centre de recrutement ne sont pas encore disponibles. L’extrait et la base contiennent des données personnelles : gardez-les hors de portée des tiers.

## Politique comptable
L’onglet « Politique comptable » regroupe tout ce qui change avec le temps : données de l’entreprise, codes d’immatriculation, responsables, fiscalité et TVA, évaluation des stocks, taux, plafonds de cotisation, salaire minimum, minimum vital, loi martiale.

Chaque entrée a une date « En vigueur à partir du ». Un changement est une nouvelle entrée ; les précédentes restent dans l’historique. Un document suit ce qui est en vigueur à sa date : un taux ultérieur ne touche pas les anciens documents. Rien ne s’ajoute ni ne change dans une période close. Dans la paie, le bloc « En vigueur au … » montre les taux applicables et la période de chacun.

Les taux de TVA par défaut (20, 7, 14) viennent du Code des impôts : vérifiez-les.

## Journal des écritures
L’onglet « Journal des écritures » se trouve à gauche, sous « Opérations ». En haut : la période, les comptes débit et crédit (sous-comptes inclus) et la zone de recherche. On peut y écrire plusieurs mots (tous doivent figurer dans le libellé, le nom du document ou l’analytique), des comptes `dt:361` et `ct:70` (aussi `dr:`/`cr:`) et des bornes de montant `>500`, `<1000`, `100..900`. « Autres filtres » propose le type de document, l’entreprise (s’il y en a plusieurs), la contrepartie, le contrat ou le salarié, les bornes de montant et le contrôle des écritures suspectes (montants nuls, débit = crédit, sans document, extournes) ; les boutons avec compteur au-dessus du tableau les sélectionnent en un clic.

Un clic sur l’en-tête d’une colonne trie les écritures. « Affichage » remplace la liste par une synthèse par documents, comptes débit ou crédit, mois, types de document ou entreprises ; un clic sur une ligne de la synthèse restreint le filtre. « Correspondance des comptes » montre les paires débit/crédit avec les montants, « Vers un tableau (CSV)… » enregistre la sélection pour Excel, « Effacer le filtre » remet tout à zéro.

## Majorations et décompte cumulé
Les deux mécanismes sont facultatifs. Par défaut, un salarié n’a qu’un taux ; les heures de nuit, de soirée et supplémentaires et leurs majorations s’activent lorsqu’elles apparaissent dans la feuille de présence. Les taux de majoration forment une section de la politique comptable avec date d’effet : par défaut 20 % de nuit, 0 % de soirée, 200 % supplémentaires (jamais en dessous du minimum du Code du travail). Le décompte cumulé se définit par une période de référence dans le régime de travail (1, 2, 3, 4, 6 ou 12 mois) ; les heures supplémentaires sont comptées par période.

## Période clôturée
Le bouton en haut à droite fixe la date jusqu’à laquelle (incluse) les modifications sont interdites. Un champ vide lève le verrou.

## Écriture et validation dans la base 1C

Fermez 1C et choisissez uniquement une copie distincte de 1Cv8.1CD pour comptabiliser ou annuler. Une sauvegarde complète est créée dans le même dossier. Les deux dernières sont conservées. « Créer à partir du document » reprend les champs du document choisi. Le transfert des pièces sans source et des nouvelles pièces de paie reste à vérifier dans 1C. Examinez chaque résultat.

La sélection des documents pour 1C affiche l’entreprise ou son identifiant si le nom manque. Avant toute écriture, chaque identifiant d’entreprise renseigné doit correspondre à une seule entreprise active dans la copie 1C. Sinon, le lot entier est bloqué. Le rapport distingue les documents ajoutés de ceux déjà présents dans la copie 1C et indique séparément le résultat de la comptabilisation.

Certaines opérations sur les pièces sont disponibles dans une copie 1CD. L’export complet de la base reste indisponible. Contrôlez chaque résultat dans le rapport et dans 1C. La TVA, les congés payés, les indemnités maladie, les ventes de marchandises et les déclarations réglementaires restent incomplètes.

Sélectionnez un ou plusieurs documents. Rien n’est présélectionné. Vérifiez la liste avant confirmation, y compris pour une annulation. Les décisions RH, feuilles de temps et paramètres restent dans Oblik. Les documents existants ne sont pas écrasés. La comptabilisation est ignorée si les champs d’en-tête pris en charge diffèrent. Vérifiez le rapport, les montants et les lignes dans la copie de test.

## Livre de caisse

Dans Banque et caisse, choisissez la devise et la période pour KO-4 ou KO-3. La caisse en devises utilise les montants en devise des comptes 302. Indiquez le premier numéro annuel et la limite de lignes de KO-4. Zéro donne une feuille par jour. Le solde passe à la feuille suivante. Vous pouvez imprimer après l’alerte de solde négatif. Comparez avec le formulaire en vigueur.

Avant l’enregistrement d’un décaissement, Oblik vérifie le solde de caisse de l’entreprise en monnaie nationale à l’heure de la pièce. Si le solde est négatif, annulez ou confirmez le montant affiché.

## Sauvegardes
« Sauvegarde… » dans la liste des bases enregistre un fichier distinct. « Retirer de la liste » ne supprime pas le fichier.

## Contrôle des cotisations

Dans Paie et personnel, ouvrez le contrôle des cotisations, choisissez un mois et générez le tableau. Les écritures actives sont regroupées par entreprise, poste et type de calcul. L’assiette et la cotisation sont affichées avec et sans complément. Les corrections restent séparées. Aucun XML ni envoi à M.E.Doc.

## Excel

Dans la feuille de temps ou le contrôle des cotisations, choisissez un mois puis Excel (.xlsx). La feuille de temps comprend une synthèse, les données journalières avec leur origine et les codes. Les données exportées sont celles enregistrées à cet instant. Utilisez le bouton dédié pour imprimer P-5. Modifier le classeur ne change pas la base. Protégez les fichiers du personnel.

Dans la feuille mensuelle, les heures figurent sous les codes et les totaux à droite. Le fichier Excel avant clôture reprend les soldes, mouvements et le choix pour 91. Les deux classeurs sont distincts.

## Entreprises et caisse

S’il y a plusieurs entreprises, choisissez celle du livre de caisse avant impression. Les opérations sans entreprise sont séparées. Les sorties de stock et l’imputation des paiements sont limitées à cette entreprise. L’affectation fiscale du lot doit aussi correspondre.

Dans le livre de caisse, choisissez la date de début puis vérifiez les numéros. Toute l’année initiale est couverte, toutes caisses confondues, par entreprise et sens. 001 et 1 sont identiques. Les trous possibles vont de 1 au plus grand numéro. Ouvrez la pièce par numéro ou date. Aucune renumérotation.

## Contrôle avant clôture

Dans Opérations, ouvrez la vue avant clôture mensuelle. Choisissez le mois et incluez 91 au besoin. Comparez les soldes initiaux, mouvements et soldes finaux par entreprise. 79 et 443 servent au contrôle. Le compte de résultat est indicatif. Aucune écriture créée.

## Balance par entreprise

Dans la balance, choisissez une entreprise, toutes ou les écritures sans entreprise. La sélection s’applique aux soldes, aux mouvements, à la fiche ouverte depuis la ligne et à son analyse. Le journal a ses propres filtres.

## Vérification des pointages

Avant la paie, dépliez ⚠ et comparez les pointages manquants, conflits d’absence, changements de planning et écarts horaires aux justificatifs. La feuille Excel par jour les indique sans correction.

## Lire les résultats

### Pourquoi un numéro apparaît-il deux fois ?

Dans Banque et caisse, ouvrez le livre de caisse, choisissez une date de début et vérifiez les numéros. Même pour mars, le contrôle porte sur l’année entière par entreprise et type de pièce. Avec 001, 1 et 4, le 1 apparaît deux fois et 2–3 pourraient manquer. Cliquez sur le numéro ou la date et comparez avec le papier. Aucune renumérotation.

### Que signifie ⚠ sur la feuille de temps ?

Six heures sont saisies lundi, puis un congé est enregistré pour le même jour. Dépliez la liste au-dessus de la feuille pour lire le nom, le motif et les jours. Avant la paie, comparez le justificatif et le pointage. Rien n’est effacé. La feuille Excel par jour indique la source des heures.

### Que signifie le solde avant clôture ?

Dans Opérations, ouvrez le contrôle avant clôture. Sans mouvement, un solde initial de 100 reste à 100 à la fin du mois. Il vient d’une période antérieure. Cet aperçu ne comptabilise aucun nouveau revenu.
