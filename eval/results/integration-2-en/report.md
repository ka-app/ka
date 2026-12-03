# Banc d'évaluation Ka — integration-2-en

Dossier : 53 fichiers, 123 passages indexés, 0 erreurs d'extraction. Modèles présents : search, rank, verify, entities, writer. Rédacteur : `writer`. Système : linux.
Questions : 24 (17 avec réponse attendue, 7 où un refus est attendu).
Indexation : import 373 ms, extraction 3,0 s, vecteurs et noms 16,4 s.

## Mesures principales

| Mesure | Valeur |
|---|---:|
| Rappel de la recherche @1 (bon passage en tête) | 58,8 % |
| Rappel de la recherche @3 | 82,4 % |
| Rappel de la recherche @8 (extraits montrés) | 100,0 % |
| Bon fichier parmi les 8 extraits | 100,0 % |
| Réponses justes et sourcées (questions avec réponse) | 64,7 % |
| Questions avec réponse où Ka affirme quelque chose | 64,7 % |
| Refus à tort (réponse présente mais non donnée) | 35,3 % |
| Valeur fausse ou absente quand Ka répond | 0,0 % |
| Précision des citations (passage attendu) | 100,0 % |
| Précision des citations (passage attendu ou contenant la valeur) | 100,0 % |
| Refus corrects (questions sans réponse) | 100,0 % |
| Réponses inventées (questions sans réponse) | 0,0 % |
| Brouillon non vérifié proposé sur une question sans réponse | 28,6 % |
| Pièges déjoués | 100,0 % |
| Rang réciproque moyen (MRR) | 0,7 |

## Latence par question

Médiane 11,3 s, 95e centile 19,7 s, maximum 26,0 s. La première question (17,7 s) inclut le démarrage des moteurs ; les suivantes réutilisent les processus chauds.

| Étape | Médiane | 95e centile | Questions |
|---|---:|---:|---:|
| Recherche mots + sens | 110 ms | 141 ms | 24 |
| Reclassement BGE | 1364 ms | 1731 ms | 24 |
| Rédaction (LLM) | 3807 ms | 5840 ms | 18 |
| Vérification NLI | 99 ms | 263 ms | 17 |
| Contrôle « répond à la question » | 1041 ms | 1809 ms | 17 |

## Verdicts

| Verdict | Nombre |
|---|---:|
| juste | 11 |
| refus correct | 7 |
| refus à tort | 6 |

## Par domaine

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| admin | 3 | 100,0 | 50,0 | 50,0 | 100,0 |
| boulot | 9 | 100,0 | 71,4 | 28,6 | 100,0 |
| santé | 3 | 100,0 | 100,0 | 0,0 | 100,0 |
| travaux | 3 | 100,0 | 50,0 | 50,0 | 100,0 |
| voyages | 6 | 100,0 | 50,0 | 50,0 | 100,0 |

## Par langue de la question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| en | 24 | 100,0 | 64,7 | 35,3 | 100,0 |

## Par type de question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| answer | 17 | 100,0 | 64,7 | 35,3 | – |
| refusal | 5 | – | – | – | 100,0 |
| trap | 2 | – | – | – | 100,0 |

## Par type de source attendue

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| PDF | 3 | 100,0 | 33,3 | 66,7 | – |
| courriel | 8 | 100,0 | 62,5 | 37,5 | – |
| note | 6 | 100,0 | 83,3 | 16,7 | – |
| photo (OCR) | 1 | 100,0 | 100,0 | 0,0 | – |

## Échecs (6)

| Id | Question | Verdict | Mode | Rang du bon passage | Réponse |
|---|---|---|---|---:|---|
| q029 | When is the kitchen going to be installed? | refus à tort | missing | 3 | Les passages retrouvés sont sous le seuil de pertinence. |
| q081 | What is the deductible on my home insurance? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q106 | What is the new launch date for Orion? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q110 | What are the service credits if the SLA is missed? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q128 | What time is the flight to Lisbon? | refus à tort | missing | 5 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q129 | How much is the city tax at the Lisbon hotel? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |

## Définitions

- **Rappel @k** : le passage attendu (bon fichier, au moins 60 % de ses mots) figure parmi les k premiers extraits renvoyés après reclassement.
- **Réponse juste** : Ka affirme une réponse (mode `answer` ou `calcul`), elle contient chaque valeur attendue, aucune valeur interdite (piège), et au moins une citation vérifiée est probante.
- **Précision des citations** : part des citations vérifiées qui pointent vers un passage attendu (stricte) ou vers un passage contenant la valeur attendue (probante).
- **Refus** : modes `missing` et `extracts` (passages montrés sans réponse affirmée). Un brouillon « non vérifié » reste un refus, compté à part.
- **Pièges** : valeur obsolète ou d'une autre personne, injection dans un courriel, question proche d'une information présente.

Ce lot est un lot de contrôle : ne pas l'utiliser pour entraîner un modèle ni pour régler des seuils.
