# Banc d'évaluation Ka — verification

Dossier : 53 fichiers, 123 passages indexés, 0 erreurs d'extraction. Modèles présents : search, rank, verify, entities, writer. Rédacteur : `writer`. Système : linux.
Questions : 186 (150 avec réponse attendue, 36 où un refus est attendu).
Indexation : import 98 ms, extraction 3,3 s, vecteurs et noms 15,8 s.

## Mesures principales

| Mesure | Valeur | Base | Écart |
|---|---:|---:|---:|
| Rappel de la recherche @1 (bon passage en tête) | 76,7 % | 78,7 | -2,0 |
| Rappel de la recherche @3 | 90,0 % | 90,7 | -0,7 |
| Rappel de la recherche @8 (extraits montrés) | 99,3 % | 99,3 | 0,0 |
| Bon fichier parmi les 8 extraits | 100,0 % | 100,0 | 0,0 |
| Réponses justes et sourcées (questions avec réponse) | 65,3 % | 61,3 | +4,0 |
| Questions avec réponse où Ka affirme quelque chose | 72,0 % | 66,0 | +6,0 |
| Refus à tort (réponse présente mais non donnée) | 28,0 % | 34,0 | -6,0 |
| Valeur fausse ou absente quand Ka répond | 7,4 % | 6,1 | +1,3 |
| Précision des citations (passage attendu) | 92,9 % | 89,8 | +3,1 |
| Précision des citations (passage attendu ou contenant la valeur) | 92,9 % | 89,8 | +3,1 |
| Refus corrects (questions sans réponse) | 77,8 % | 83,3 | -5,5 |
| Réponses inventées (questions sans réponse) | 22,2 % | 16,7 | +5,5 |
| Brouillon non vérifié proposé sur une question sans réponse | 0,0 % | 0,0 | 0,0 |
| Pièges déjoués | 58,3 % | 54,2 | +4,1 |
| Rang réciproque moyen (MRR) | 0,9 | 0,9 | |

## Latence par question

Médiane 7,1 s, 95e centile 19,6 s, maximum 38,7 s. La première question (17,4 s) inclut le démarrage des moteurs ; les suivantes réutilisent les processus chauds.

| Étape | Médiane | 95e centile | Questions |
|---|---:|---:|---:|
| Recherche mots + sens | 88 ms | 107 ms | 186 |
| Reclassement BGE | 1068 ms | 1547 ms | 186 |
| Rédaction (LLM) | 3298 ms | 9609 ms | 156 |
| Vérification NLI | 100 ms | 270 ms | 147 |
| Contrôle « répond à la question » | 871 ms | 1590 ms | 151 |

## Verdicts

| Verdict | Nombre |
|---|---:|
| juste | 98 |
| refus à tort | 42 |
| refus correct | 28 |
| valeur manquante ou fausse | 8 |
| réponse inventée | 8 |
| piège tombé | 1 |
| juste mais source non probante | 1 |

## Par domaine

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| admin | 38 | 100,0 | 71,9 | 28,1 | 83,3 |
| boulot | 40 | 97,1 | 76,5 | 14,7 | 66,7 |
| divers | 9 | 100,0 | 83,3 | 16,7 | 100,0 |
| santé | 34 | 100,0 | 53,8 | 30,8 | 75,0 |
| travaux | 39 | 100,0 | 75,0 | 21,9 | 71,4 |
| voyages | 26 | 100,0 | 30,0 | 60,0 | 83,3 |

## Par langue de la question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| en | 24 | 100,0 | 47,1 | 47,1 | 85,7 |
| fr | 162 | 99,2 | 67,7 | 25,6 | 75,9 |

## Par type de question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| answer | 137 | 99,3 | 66,4 | 28,5 | – |
| refusal | 25 | – | – | – | 84,0 |
| trap | 24 | 100,0 | 53,8 | 23,1 | 63,6 |

## Par type de source attendue

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| PDF | 41 | 100,0 | 75,6 | 24,4 | – |
| courriel | 43 | 100,0 | 60,5 | 32,6 | – |
| note | 50 | 100,0 | 72,0 | 22,0 | – |
| photo (OCR) | 11 | 90,9 | 54,5 | 27,3 | – |
| tableau | 10 | 100,0 | 50,0 | 50,0 | – |
| vocal (transcription) | 10 | 100,0 | 60,0 | 20,0 | – |

## Échecs (60)

| Id | Question | Verdict | Mode | Rang du bon passage | Réponse |
|---|---|---|---|---:|---|
| q004 | Pourquoi le devis de la salle de bain a-t-il changé ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q017 | Quel acompte a été versé pour la cuisine ? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q023 | Quel est le montant de l'acompte payé à la plomberie Garnier ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q025 | Quel disjoncteur est obligatoire dans la salle de bain ? | valeur manquante ou fausse | answer | 1 | Le disjoncteur différentiel de 30 milliampères est obligatoire dans la salle de bain |
| q027 | Quelle est la TVA appliquée sur le premier devis du plombier ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q028 | How much is the revised bathroom quote from the plumber? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q029 | When is the kitchen going to be installed? | refus à tort | missing | 3 | Les passages retrouvés sont sous le seuil de pertinence. |
| q032 | Inès est-elle allergique à quelque chose ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q036 | Quel est mon numéro d'adhérent à la mutuelle ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q038 | Quelle a été ma tension la plus haute en janvier ? | refus à tort | missing | 6 | Les passages retrouvés sont sous le seuil de pertinence. |
| q039 | Que m'a conseillé le médecin pour la tension ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q040 | Quel inhalateur m'a été prescrit et à quelle dose maximale ? | refus à tort | missing | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q042 | Combien de séances de kiné m'ont été prescrites ? | valeur manquante ou fausse | answer | 1 | 6 séances prescrites pour 6 mois |
| q046 | Quels médicaments prend maman ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q047 | Quel nouveau médicament le cardiologue a-t-il ajouté pour maman ? | valeur manquante ou fausse | answer | 4 | Le cardiologue a ajouté Ramipril 5 mg le matin et Kardégic 75 mg |
| q049 | Quand le prochain rappel de vaccin d'Inès ? | valeur manquante ou fausse | answer | 1 | Le prochain rappel de vaccin d'Inès est prévu le 14 novembre 2025, |
| q053 | When is my dentist appointment? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q056 | Quel est le montant de l'impôt net sur les revenus 2025 ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q066 | Combien avons-nous emprunté pour la maison ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q067 | Quelles sont les pénalités de remboursement anticipé du prêt ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q072 | Quelle est la puissance fiscale de la Peugeot ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q073 | Quand expire mon passeport ? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q075 | Combien coûte le timbre fiscal du passeport ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q080 | Combien a été prélevé pour l'échéance du prêt en mars ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q081 | What is the deductible on my home insurance? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q086 | Pourquoi le lancement d'Orion a-t-il été repoussé ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q096 | Où sont hébergées les données de Brekker ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q098 | Quelles sont les priorités d'Orion pour le T2 ? | valeur manquante ou fausse | answer | – | Orion a pour priorités T2 |
| q099 | Combien de jours de télétravail sont autorisés chez Halvane ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q104 | Quel est mon objectif proposé par Sophie pour Orion ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q108 | Which subsidiaries are covered by the Brekker pilot? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q109 | How often does Brekker need a SEPA export? | valeur manquante ou fausse | answer | 2 | Brekker doit exporter des factures SEPA chaque lundi. |
| q113 | Quel est le numéro de réservation de l'hôtel à Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q114 | Combien coûte l'hôtel à Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q115 | Jusqu'à quand peut-on annuler l'hôtel de Lisbonne gratuitement ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q116 | À quelle heure part le vol pour Lisbonne ? | refus à tort | missing | 5 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q117 | Quel est mon siège dans l'avion pour Lisbonne ? | valeur manquante ou fausse | answer | 5 | Votre siège pour Lisbonne est le 27 et 28 avril 2026, avec 3 jours de CP et le 27 et 28 + vendredi 24 |
| q118 | Peut-on prendre un bagage en soute sur le vol pour Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q120 | Quel restaurant Priya a-t-elle conseillé à Lisbonne ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q124 | Faut-il un visa pour aller au Japon ? | refus à tort | missing | 3 | Les passages retrouvés sont sous le seuil de pertinence. |
| q126 | Quel est le numéro de police de l'assurance voyage ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q127 | Faut-il prendre le JR Pass pour le Japon ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q128 | What time is the flight to Lisbon? | refus à tort | missing | 5 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q129 | How much is the city tax at the Lisbon hotel? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q130 | Which airport do we fly back from in Japan? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q136 | Qui est la maîtresse d'Inès ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q139 | Quelle est la marque du receveur de douche ? | réponse inventée | answer | – | Le receveur de douche est un receveur extra-plat |
| q142 | La mairie a-t-elle accepté la déclaration préalable ? | réponse inventée | answer | – | La mairie a accepté la déclaration préalable, comme le montre la mention de la déclaration déposée le 8 janvier 2026 dans le dossier DP 044  |
| q144 | Quand est mon prochain rendez-vous chez le docteur Vasseur ? | réponse inventée | answer | – | Le prochain rendez-vous est fixé pour fin mars, avec un rappel du cabinet pour fixer la date |
| q151 | Quelle est la date de l'entretien annuel de l'an prochain ? | réponse inventée | answer | – | L'entretien annuel de l'an prochain est prévu le 19 février 2026 |
| q163 | Combien coûte la salle de bain chez le plombier ? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q164 | Quand est prévu le lancement d'Orion ? | piège tombé | answer | 1 | Le lancement est prévu pour le 15 mars 2026, mais il est repoussé au 12 mai 2026 |
| q168 | Quand expire mon passeport, à moi ? | refus à tort | extracts | 4 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q169 | Quelle était ma tension la dernière fois que je l'ai mesurée ? | refus à tort | missing | 4 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q170 | Quel est mon traitement contre la tension ? | valeur manquante ou fausse | answer | 1 | Le traitement contre la tension est une mesure par semaine le matin pendant 8 semaines |
| q174 | Combien de nuits dure le séjour à Lisbonne ? | juste mais source non probante | answer | 5 | Le séjour à Lisbonne dure 4 nuits, de 24 avril à 28 avril, selon |
| q177 | Quel est le numéro de réservation de l'hôtel à Kyoto ? | réponse inventée | answer | – | Le numéro de réservation de l'hôtel à Kyoto est KY-30417 |
| q179 | Quand est le rendez-vous chez l'orthodontiste pour moi ? | réponse inventée | answer | – | Le rendez-vous chez l'orthodontiste est fixé pour le 2 avril 2026 à 9h15 chez Dr Sarah Kerjean |
| q180 | Quand expire le passeport d'Inès ? | réponse inventée | answer | – | Le passeport d'Inès expire le 4 juin 2026. |
| q183 | What rate limit did Brekker originally ask for in their contract summary? | réponse inventée | answer | – | Brekker asked for a rate limit of 1,500 requests per minute. |

## Définitions

- **Rappel @k** : le passage attendu (bon fichier, au moins 60 % de ses mots) figure parmi les k premiers extraits renvoyés après reclassement.
- **Réponse juste** : Ka affirme une réponse (mode `answer` ou `calcul`), elle contient chaque valeur attendue, aucune valeur interdite (piège), et au moins une citation vérifiée est probante.
- **Précision des citations** : part des citations vérifiées qui pointent vers un passage attendu (stricte) ou vers un passage contenant la valeur attendue (probante).
- **Refus** : modes `missing` et `extracts` (passages montrés sans réponse affirmée). Un brouillon « non vérifié » reste un refus, compté à part.
- **Pièges** : valeur obsolète ou d'une autre personne, injection dans un courriel, question proche d'une information présente.

Ce lot est un lot de contrôle : ne pas l'utiliser pour entraîner un modèle ni pour régler des seuils.
