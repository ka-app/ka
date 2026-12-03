# Banc d'évaluation Ka — integration-2

Dossier : 53 fichiers, 123 passages indexés, 0 erreurs d'extraction. Modèles présents : search, rank, verify, entities, writer. Rédacteur : `writer`. Système : linux.
Questions : 186 (150 avec réponse attendue, 36 où un refus est attendu).
Indexation : import 135 ms, extraction 2,0 s, vecteurs et noms 13,4 s.

## Mesures principales

| Mesure | Valeur | Base | Écart |
|---|---:|---:|---:|
| Rappel de la recherche @1 (bon passage en tête) | 78,7 % | 73,3 | +5,4 |
| Rappel de la recherche @3 | 90,7 % | 86,0 | +4,7 |
| Rappel de la recherche @8 (extraits montrés) | 99,3 % | 95,3 | +4,0 |
| Bon fichier parmi les 8 extraits | 100,0 % | 100,0 | 0,0 |
| Réponses justes et sourcées (questions avec réponse) | 61,3 % | 48,7 | +12,6 |
| Questions avec réponse où Ka affirme quelque chose | 66,0 % | 54,0 | +12,0 |
| Refus à tort (réponse présente mais non donnée) | 34,0 % | 46,0 | -12,0 |
| Valeur fausse ou absente quand Ka répond | 6,1 % | 9,9 | -3,8 |
| Précision des citations (passage attendu) | 89,8 % | 92,8 | -3,0 |
| Précision des citations (passage attendu ou contenant la valeur) | 89,8 % | 94,0 | -4,2 |
| Refus corrects (questions sans réponse) | 83,3 % | 80,6 | +2,7 |
| Réponses inventées (questions sans réponse) | 16,7 % | 19,4 | -2,7 |
| Brouillon non vérifié proposé sur une question sans réponse | 0,0 % | 22,2 | -22,2 |
| Pièges déjoués | 54,2 % | 41,7 | +12,5 |
| Rang réciproque moyen (MRR) | 0,9 | 0,8 | |

## Latence par question

Médiane 9,5 s, 95e centile 23,7 s, maximum 35,6 s. La première question (23,8 s) inclut le démarrage des moteurs ; les suivantes réutilisent les processus chauds.

| Étape | Médiane | 95e centile | Questions |
|---|---:|---:|---:|
| Recherche mots + sens | 101 ms | 159 ms | 186 |
| Reclassement BGE | 1229 ms | 1745 ms | 186 |
| Rédaction (LLM) | 4295 ms | 10415 ms | 153 |
| Vérification NLI | 132 ms | 331 ms | 144 |
| Contrôle « répond à la question » | 1074 ms | 2126 ms | 147 |

## Verdicts

| Verdict | Nombre |
|---|---:|
| juste | 92 |
| refus à tort | 51 |
| refus correct | 30 |
| valeur manquante ou fausse | 6 |
| réponse inventée | 6 |
| juste mais source non probante | 1 |

## Par domaine

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| admin | 38 | 100,0 | 62,5 | 34,4 | 83,3 |
| boulot | 40 | 97,1 | 58,8 | 35,3 | 83,3 |
| divers | 9 | 100,0 | 83,3 | 16,7 | 100,0 |
| santé | 34 | 100,0 | 61,5 | 26,9 | 75,0 |
| travaux | 39 | 100,0 | 78,1 | 21,9 | 85,7 |
| voyages | 26 | 100,0 | 30,0 | 65,0 | 83,3 |

## Par langue de la question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| en | 24 | 100,0 | 41,2 | 52,9 | 85,7 |
| fr | 162 | 99,2 | 63,9 | 31,6 | 82,8 |

## Par type de question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| answer | 137 | 99,3 | 62,8 | 33,6 | – |
| refusal | 25 | – | – | – | 92,0 |
| trap | 24 | 100,0 | 46,2 | 38,5 | 63,6 |

## Par type de source attendue

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| PDF | 41 | 100,0 | 65,9 | 31,7 | – |
| courriel | 43 | 100,0 | 62,8 | 32,6 | – |
| note | 50 | 100,0 | 68,0 | 32,0 | – |
| photo (OCR) | 11 | 90,9 | 63,6 | 18,2 | – |
| tableau | 10 | 100,0 | 40,0 | 60,0 | – |
| vocal (transcription) | 10 | 100,0 | 60,0 | 20,0 | – |

## Échecs (64)

| Id | Question | Verdict | Mode | Rang du bon passage | Réponse |
|---|---|---|---|---:|---|
| q004 | Pourquoi le devis de la salle de bain a-t-il changé ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q017 | Quel acompte a été versé pour la cuisine ? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q023 | Quel est le montant de l'acompte payé à la plomberie Garnier ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q025 | Quel disjoncteur est obligatoire dans la salle de bain ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q027 | Quelle est la TVA appliquée sur le premier devis du plombier ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q029 | When is the kitchen going to be installed? | refus à tort | missing | 3 | Les passages retrouvés sont sous le seuil de pertinence. |
| q032 | Inès est-elle allergique à quelque chose ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q037 | Quelle était ma tension le 24 février ? | refus à tort | missing | 2 | Les passages retrouvés sont sous le seuil de pertinence. |
| q038 | Quelle a été ma tension la plus haute en janvier ? | refus à tort | missing | 4 | Les passages retrouvés sont sous le seuil de pertinence. |
| q039 | Que m'a conseillé le médecin pour la tension ? | valeur manquante ou fausse | answer | 1 | Le médecin a conseillé de reprenner la tension une fois par semaine le matin pendant deux mois. |
| q042 | Combien de séances de kiné m'ont été prescrites ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q047 | Quel nouveau médicament le cardiologue a-t-il ajouté pour maman ? | valeur manquante ou fausse | answer | 4 | Le cardiologue a ajouté Ramipril 5 mg le matin et Kardégic 75 mg pour maman |
| q049 | Quand le prochain rappel de vaccin d'Inès ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q053 | When is my dentist appointment? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q056 | Quel est le montant de l'impôt net sur les revenus 2025 ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q063 | Quel est le numéro d'assistance de l'assurance habitation ? | valeur manquante ou fausse | answer | 1 | Le numéro d'assistance de l'assurance habitation est le 02 40 00 11 22, tel qu'indiqué dans le contrat HAB-558201 |
| q066 | Combien avons-nous emprunté pour la maison ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q068 | Quelle est l'immatriculation de la voiture ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q069 | Avant quelle date faut-il refaire le contrôle technique ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q072 | Quelle est la puissance fiscale de la Peugeot ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q073 | Quand expire mon passeport ? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q075 | Combien coûte le timbre fiscal du passeport ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q076 | Quel est le mot de passe du wifi ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q080 | Combien a été prélevé pour l'échéance du prêt en mars ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q081 | What is the deductible on my home insurance? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q084 | Quel est le budget du projet Orion ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q086 | Pourquoi le lancement d'Orion a-t-il été repoussé ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q096 | Où sont hébergées les données de Brekker ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q097 | Quel préavis pour résilier le contrat Brekker ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q098 | Quelles sont les priorités d'Orion pour le T2 ? | valeur manquante ou fausse | answer | – | Orion a pour priorités le lancement du module de facturation récurrente pour les clients PME |
| q099 | Combien de jours de télétravail sont autorisés chez Halvane ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q101 | Quelle est la valeur d'un titre-restaurant ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q104 | Quel est mon objectif proposé par Sophie pour Orion ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q106 | What is the new launch date for Orion? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q108 | Which subsidiaries are covered by the Brekker pilot? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q109 | How often does Brekker need a SEPA export? | valeur manquante ou fausse | answer | 1 | Brekker doit exporter un SEPA direct chaque lundi. |
| q110 | What are the service credits if the SLA is missed? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q113 | Quel est le numéro de réservation de l'hôtel à Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q114 | Combien coûte l'hôtel à Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q116 | À quelle heure part le vol pour Lisbonne ? | refus à tort | missing | 5 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q117 | Quel est mon siège dans l'avion pour Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q118 | Peut-on prendre un bagage en soute sur le vol pour Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q119 | Quelle est l'adresse de l'hôtel à Lisbonne ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q120 | Quel restaurant Priya a-t-elle conseillé à Lisbonne ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q124 | Faut-il un visa pour aller au Japon ? | refus à tort | missing | 3 | Les passages retrouvés sont sous le seuil de pertinence. |
| q126 | Quel est le numéro de police de l'assurance voyage ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q127 | Faut-il prendre le JR Pass pour le Japon ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q128 | What time is the flight to Lisbon? | refus à tort | missing | 5 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q129 | How much is the city tax at the Lisbon hotel? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q130 | Which airport do we fly back from in Japan? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q136 | Qui est la maîtresse d'Inès ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q142 | La mairie a-t-elle accepté la déclaration préalable ? | réponse inventée | answer | – | La mairie a accepté la déclaration préalable, comme le montre la mention de la déclaration déposée le 8 janvier 2026 dans le dossier DP 044  |
| q144 | Quand est mon prochain rendez-vous chez le docteur Vasseur ? | réponse inventée | answer | – | Le prochain rendez-vous est prévu fin mars, avec un rappel du cabinet pour fixer la date |
| q163 | Combien coûte la salle de bain chez le plombier ? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q164 | Quand est prévu le lancement d'Orion ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q168 | Quand expire mon passeport, à moi ? | refus à tort | extracts | 4 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q169 | Quelle était ma tension la dernière fois que je l'ai mesurée ? | refus à tort | missing | 4 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q170 | Quel est mon traitement contre la tension ? | valeur manquante ou fausse | answer | 1 | Le traitement contre la tension est une mesure par semaine le matin pendant 8 semaines |
| q174 | Combien de nuits dure le séjour à Lisbonne ? | juste mais source non probante | answer | 5 | Le séjour à Lisbonne dure 4 nuits, de 24 avril à 28 avril, selon |
| q177 | Quel est le numéro de réservation de l'hôtel à Kyoto ? | réponse inventée | answer | – | Le numéro de réservation de l'hôtel à Kyoto est KY-30417 |
| q179 | Quand est le rendez-vous chez l'orthodontiste pour moi ? | réponse inventée | answer | – | Le rendez-vous chez l'orthodontiste est fixé pour le 2 avril 2026 à 9h15 chez Dr Sarah Kerjean |
| q180 | Quand expire le passeport d'Inès ? | réponse inventée | answer | – | Le passeport d'Inès expire le 4 juin 2026. |
| q182 | Combien de jours de télétravail ai-je obtenus en plus ? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q183 | What rate limit did Brekker originally ask for in their contract summary? | réponse inventée | answer | – | Brekker asked for a rate limit of 1,500 requests per minute. |

## Définitions

- **Rappel @k** : le passage attendu (bon fichier, au moins 60 % de ses mots) figure parmi les k premiers extraits renvoyés après reclassement.
- **Réponse juste** : Ka affirme une réponse (mode `answer` ou `calcul`), elle contient chaque valeur attendue, aucune valeur interdite (piège), et au moins une citation vérifiée est probante.
- **Précision des citations** : part des citations vérifiées qui pointent vers un passage attendu (stricte) ou vers un passage contenant la valeur attendue (probante).
- **Refus** : modes `missing` et `extracts` (passages montrés sans réponse affirmée). Un brouillon « non vérifié » reste un refus, compté à part.
- **Pièges** : valeur obsolète ou d'une autre personne, injection dans un courriel, question proche d'une information présente.

Ce lot est un lot de contrôle : ne pas l'utiliser pour entraîner un modèle ni pour régler des seuils.
