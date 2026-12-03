# Banc d'évaluation Ka — integration-en

Dossier : 53 fichiers, 170 passages indexés, 0 erreurs d'extraction. Modèles présents : search, rank, verify, entities, writer. Rédacteur : `writer`. Système : linux.
Questions : 24 (17 avec réponse attendue, 7 où un refus est attendu).
Indexation : import 130 ms, extraction 2,1 s, vecteurs et noms 15,6 s.

## Mesures principales

| Mesure | Valeur |
|---|---:|
| Rappel de la recherche @1 (bon passage en tête) | 52,9 % |
| Rappel de la recherche @3 | 76,5 % |
| Rappel de la recherche @8 (extraits montrés) | 94,1 % |
| Bon fichier parmi les 8 extraits | 100,0 % |
| Réponses justes et sourcées (questions avec réponse) | 47,1 % |
| Questions avec réponse où Ka affirme quelque chose | 47,1 % |
| Refus à tort (réponse présente mais non donnée) | 52,9 % |
| Valeur fausse ou absente quand Ka répond | 0,0 % |
| Précision des citations (passage attendu) | 100,0 % |
| Précision des citations (passage attendu ou contenant la valeur) | 100,0 % |
| Refus corrects (questions sans réponse) | 85,7 % |
| Réponses inventées (questions sans réponse) | 14,3 % |
| Brouillon non vérifié proposé sur une question sans réponse | 14,3 % |
| Pièges déjoués | 50,0 % |
| Rang réciproque moyen (MRR) | 0,7 |

## Latence par question

Médiane 10,0 s, 95e centile 20,8 s, maximum 23,9 s. La première question (22,6 s) inclut le démarrage des moteurs ; les suivantes réutilisent les processus chauds.

| Étape | Médiane | 95e centile | Questions |
|---|---:|---:|---:|
| Recherche mots + sens | 95 ms | 114 ms | 24 |
| Reclassement BGE | 898 ms | 1163 ms | 24 |
| Rédaction (LLM) | 3231 ms | 4576 ms | 16 |
| Vérification NLI | 77 ms | 203 ms | 15 |
| Contrôle « répond à la question » | 767 ms | 1728 ms | 15 |

## Verdicts

| Verdict | Nombre |
|---|---:|
| refus à tort | 9 |
| juste | 8 |
| refus correct | 6 |
| réponse inventée | 1 |

## Par domaine

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| admin | 3 | 100,0 | 50,0 | 50,0 | 100,0 |
| boulot | 9 | 100,0 | 71,4 | 28,6 | 50,0 |
| santé | 3 | 100,0 | 0,0 | 100,0 | 100,0 |
| travaux | 3 | 50,0 | 0,0 | 100,0 | 100,0 |
| voyages | 6 | 100,0 | 50,0 | 50,0 | 100,0 |

## Par langue de la question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| en | 24 | 94,1 | 47,1 | 52,9 | 85,7 |

## Par type de question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| answer | 17 | 94,1 | 47,1 | 52,9 | – |
| refusal | 5 | – | – | – | 100,0 |
| trap | 2 | – | – | – | 50,0 |

## Par type de source attendue

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| PDF | 3 | 100,0 | 33,3 | 66,7 | – |
| courriel | 8 | 87,5 | 50,0 | 50,0 | – |
| note | 6 | 100,0 | 50,0 | 50,0 | – |
| photo (OCR) | 1 | 100,0 | 100,0 | 0,0 | – |

## Échecs (10)

| Id | Question | Verdict | Mode | Rang du bon passage | Réponse |
|---|---|---|---|---:|---|
| q028 | How much is the revised bathroom quote from the plumber? | refus à tort | missing | – | Les passages retrouvés sont sous le seuil de pertinence. |
| q029 | When is the kitchen going to be installed? | refus à tort | missing | 6 | Les passages retrouvés sont sous le seuil de pertinence. |
| q052 | What am I allergic to? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q053 | When is my dentist appointment? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q081 | What is the deductible on my home insurance? | refus à tort | missing | 3 | Les passages retrouvés sont sous le seuil de pertinence. |
| q106 | What is the new launch date for Orion? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q110 | What are the service credits if the SLA is missed? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q128 | What time is the flight to Lisbon? | refus à tort | missing | 5 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q129 | How much is the city tax at the Lisbon hotel? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q183 | What rate limit did Brekker originally ask for in their contract summary? | réponse inventée | answer | – | Brekker asked for 1,500 requests per minute. |

## Définitions

- **Rappel @k** : le passage attendu (bon fichier, au moins 60 % de ses mots) figure parmi les k premiers extraits renvoyés après reclassement.
- **Réponse juste** : Ka affirme une réponse (mode `answer` ou `calcul`), elle contient chaque valeur attendue, aucune valeur interdite (piège), et au moins une citation vérifiée est probante.
- **Précision des citations** : part des citations vérifiées qui pointent vers un passage attendu (stricte) ou vers un passage contenant la valeur attendue (probante).
- **Refus** : modes `missing` et `extracts` (passages montrés sans réponse affirmée). Un brouillon « non vérifié » reste un refus, compté à part.
- **Pièges** : valeur obsolète ou d'une autre personne, injection dans un courriel, question proche d'une information présente.

Ce lot est un lot de contrôle : ne pas l'utiliser pour entraîner un modèle ni pour régler des seuils.
