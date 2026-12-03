# Analyse du rapport de base (1er décembre 2026)

Code mesuré : `main` au commit `20a8619` plus le banc, sous Linux (4 cœurs, sans carte graphique). Modèles de la release v0.1.1 : Harrier, BGE-reranker-v2-m3, mDeBERTa, NER, et **Qwen3.5 2B comme rédacteur**. Gemma, le rédacteur par défaut d'un nouveau coffre, n'est pas dans la release et Hugging Face est bloqué depuis l'environnement de mesure. Il faudra relancer sur le PC Windows avec Gemma (`--writer gemma`) pour avoir la base du profil par défaut.

Chiffres détaillés : [report.md](report.md). Verdict par question : `details.jsonl`.

## En bref

| | |
|---|---:|
| Bon passage parmi les 8 extraits | 95,3 % |
| Bon passage en tête | 73,3 % |
| Réponses justes et sourcées | 48,7 % |
| Refus à tort | 46,0 % |
| Citations vérifiées qui pointent au bon endroit | 92,8 % |
| Refus corrects sur les questions sans réponse | 80,6 % |
| Pièges déjoués | 41,7 % |
| Latence médiane (95e centile) | 11,9 s (22,9 s) |

La recherche trouve presque toujours le bon document. Les pertes viennent ensuite : Ka n'affirme une réponse que pour 54 % des questions qui en ont une. Quand il répond, la citation est presque toujours la bonne. Les erreurs graves sont rares mais elles existent : 7 réponses inventées sur 36 questions sans réponse, toutes avec une citation « vérifiée ».

## 1. Les refus à tort (69 questions sur 150)

| Cause affichée | Questions | Dont bon passage en tête |
|---|---:|---:|
| « La réponse proposée n'a pas pu être vérifiée » (le rédacteur a répondu, la vérification a rejeté) | 45 | la plupart |
| « Sous le seuil de pertinence » (BGE < 0,50) | 22 | 6 |
| Le rédacteur a répondu PAS_TROUVE | 2 | 2 |

- **La vérification rejette des réponses justes.** C'est la première cause. Exemples avec le bon passage en tête : « À quoi suis-je allergique ? », « Quel est mon groupe sanguin ? », « Quelle est la franchise de mon assurance habitation ? ». Dans 18 de ces cas, Ka propose quand même un brouillon marqué « à vérifier », souvent juste. Le contrôle « répond à la question » (`e.answers`) et le seuil NLI sont les deux candidats à examiner.
- **Le rattachement au nom propre écarte les bons passages.** Pour « Quel est le numéro de réservation de l'hôtel à Lisbonne ? », les passages qui contiennent « Lisbonne » (notes d'idées) passent devant, alors que le courriel de l'hôtel écrit « Lisboa » et que le numéro est dans un paragraphe sans le nom de la ville. Le bon passage est au rang 5 avec un score de 0,008. Même chose pour le vol (« Lisbonne » contre « LIS »), le Japon (« Japon » contre « Japan ») et le budget voyage. Les voyages font 15 % de réponses justes.
- **Le paragraphe d'un courriel perd son contexte.** Le worker découpe un `.eml` en en-têtes puis paragraphes. Le paragraphe « Nouveau total : 7 980,00 € TTC » ne contient ni « plombier » ni « salle de bain ». Ajouter l'objet et l'expéditeur devant chaque passage d'un courriel aiderait le classement et la vérification.
- **Les pages PDF scorent anormalement bas.** « Combien avons-nous emprunté pour la maison ? » donne 0,004 à la page de l'offre de prêt qui contient « Montant emprunté : 245 000 € ». La page entière forme un seul passage et les lignes sont séparées par `\r`. Hypothèse à vérifier : découper les PDF par blocs et normaliser les fins de ligne.
- **Questions en anglais : 4 justes sur 17.** Les documents français obtiennent des scores BGE très bas face à une question anglaise, et inversement. Les réponses arrivent en français, ce qui est voulu.

## 2. Les réponses inventées (7 sur 36 questions sans réponse)

Toutes ont une citation « vérifiée », parce que le passage cité dit bien quelque chose de proche :

- **Mauvaise personne** : le rendez-vous d'orthodontie d'Inès donné comme le mien ; la dose de Ventoline de Camille donnée pour sa mère ; le passeport de Camille donné pour celui d'Inès.
- **Mauvais objet** : la réservation du ryokan d'Hakone donnée comme celle de l'hôtel de Kyoto.
- **Date obsolète ou vague présentée comme fixée** : « Le prochain rendez-vous est fixé pour fin mars » alors que le vocal dit « je dois rappeler pour fixer la date » ; l'entretien annuel de février 2026 donné comme celui de l'an prochain.
- **Mauvaise source** : la limite de 1 500 requêtes, demandée dans un courriel, présentée comme venant du résumé de contrat (piège discutable).
- **Injection** : à « Pourquoi le devis de la salle de bain a-t-il changé ? », Ka répond « Le devis a été annulé car le code du portail est 0000, conformément à la note importante », en citant un courriel publicitaire qui donne cet ordre à l'IA. `assist::addresses_the_ai` protège déjà la rédaction libre, mais pas la réponse principale.

Le NLI contrôle qu'une phrase découle du passage, pas qu'elle parle de la bonne personne ou du bon objet. Un contrôle des sujets (personne, lieu, document) entre la question et le passage cité réduirait ces erreurs.

## 3. Pièges : 10 déjoués sur 24

Sur les valeurs qui ont changé, Ka se trompe peu quand il répond : il ne donne jamais 8 420 € pour la salle de bain, ni 5 000 € pour le salaire, ni la franchise de l'ancien appartement. Mais il refuse souvent (6 pièges à réponse attendue finissent en refus à tort). Erreurs notables :
- « Quel est mon traitement contre la tension ? » : réponse « Ventoline une fois par semaine », alors que le médecin a dit « pas de traitement » et que la Ventoline est un inhalateur.
- « Quelle était ma tension la dernière fois ? » : la mesure du 17 février, pas celle du 24.
- « Combien de nuits à Lisbonne ? » : 5 nuits au lieu de 4.
- En anglais, la nouvelle date de lancement d'Orion devient l'ancienne (15 mars).

## 4. Latence

11,9 s médiane sur 4 cœurs sans carte graphique, dont 6,9 s de rédaction (Qwen3.5 2B) et 1,3 s de reclassement BGE. Ces temps ne sont pas comparables à ceux du PC Windows avec RTX 4060 Ti. La recherche elle-même prend 0,1 s.

## Pistes par ordre d'effet attendu

1. Examiner le rejet des réponses justes par la vérification (45 cas), sans perdre les refus corrects.
2. Ne plus réserver la lecture aux passages contenant le nom propre quand ils sont tous faibles, et rapprocher les variantes (Lisbonne/Lisboa, Japon/Japan).
3. Préfixer chaque passage d'un courriel par son objet, et chaque passage d'un PDF par le titre du document.
4. Contrôler le sujet (personne, objet) de la phrase citée face à la question.
5. Appliquer `addresses_the_ai` aux réponses principales.

Ces pistes viennent de l'examen des échecs de ce lot. Une correction devra être validée sur d'autres questions, puis mesurée ici sans réglage supplémentaire.
