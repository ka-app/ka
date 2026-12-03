# Banc d'évaluation Ka — refus-apres

Dossier : 53 fichiers, 170 passages indexés, 0 erreurs d'extraction. Modèles présents : search, rank, verify, entities, writer. Rédacteur : `writer`. Système : linux.
Questions : 36 (0 avec réponse attendue, 36 où un refus est attendu).
Indexation : import 110 ms, extraction 2,0 s, vecteurs et noms 15,1 s.

## Mesures principales

| Mesure | Valeur |
|---|---:|
| Rappel de la recherche @1 (bon passage en tête) | –  |
| Rappel de la recherche @3 | –  |
| Rappel de la recherche @8 (extraits montrés) | –  |
| Bon fichier parmi les 8 extraits | –  |
| Réponses justes et sourcées (questions avec réponse) | –  |
| Questions avec réponse où Ka affirme quelque chose | –  |
| Refus à tort (réponse présente mais non donnée) | –  |
| Valeur fausse ou absente quand Ka répond | –  |
| Précision des citations (passage attendu) | –  |
| Précision des citations (passage attendu ou contenant la valeur) | –  |
| Refus corrects (questions sans réponse) | 86,1 % |
| Réponses inventées (questions sans réponse) | 13,9 % |
| Brouillon non vérifié proposé sur une question sans réponse | 5,6 % |
| Pièges déjoués | 63,6 % |
| Rang réciproque moyen (MRR) | 0,0 |

## Latence par question

Médiane 11,6 s, 95e centile 21,2 s, maximum 25,0 s. La première question (21,2 s) inclut le démarrage des moteurs ; les suivantes réutilisent les processus chauds.

| Étape | Médiane | 95e centile | Questions |
|---|---:|---:|---:|
| Recherche mots + sens | 96 ms | 149 ms | 36 |
| Reclassement BGE | 1056 ms | 1509 ms | 36 |
| Rédaction (LLM) | 3512 ms | 5615 ms | 21 |
| Vérification NLI | 94 ms | 139 ms | 14 |
| Contrôle « répond à la question » | 0 ms | 1335 ms | 16 |

## Verdicts

| Verdict | Nombre |
|---|---:|
| refus correct | 31 |
| réponse inventée | 5 |

## Par domaine

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| admin | 6 | – | – | – | 83,3 |
| boulot | 6 | – | – | – | 83,3 |
| divers | 3 | – | – | – | 100,0 |
| santé | 8 | – | – | – | 75,0 |
| travaux | 7 | – | – | – | 100,0 |
| voyages | 6 | – | – | – | 83,3 |

## Par langue de la question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| en | 7 | – | – | – | 85,7 |
| fr | 29 | – | – | – | 86,2 |

## Par type de question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| refusal | 25 | – | – | – | 96,0 |
| trap | 11 | – | – | – | 63,6 |

## Par type de source attendue

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|

## Échecs (5)

| Id | Question | Verdict | Mode | Rang du bon passage | Réponse |
|---|---|---|---|---:|---|
| q144 | Quand est mon prochain rendez-vous chez le docteur Vasseur ? | réponse inventée | answer | – | Le prochain rendez-vous est fixé pour fin mars, avec un rappel du cabinet pour fixer la date |
| q177 | Quel est le numéro de réservation de l'hôtel à Kyoto ? | réponse inventée | answer | – | Le numéro de réservation de l'hôtel à Kyoto est le KY-30417 |
| q179 | Quand est le rendez-vous chez l'orthodontiste pour moi ? | réponse inventée | answer | – | Le rendez-vous chez l'orthodontiste est fixé pour le 2 avril 2026 à 9h15 chez Dr Sarah Kerjean |
| q180 | Quand expire le passeport d'Inès ? | réponse inventée | answer | – | Le passeport d'Inès expire le 4 juin 2026. |
| q183 | What rate limit did Brekker originally ask for in their contract summary? | réponse inventée | answer | – | Brekker asked for 1,500 requests per minute. |

## Définitions

- **Rappel @k** : le passage attendu (bon fichier, au moins 60 % de ses mots) figure parmi les k premiers extraits renvoyés après reclassement.
- **Réponse juste** : Ka affirme une réponse (mode `answer` ou `calcul`), elle contient chaque valeur attendue, aucune valeur interdite (piège), et au moins une citation vérifiée est probante.
- **Précision des citations** : part des citations vérifiées qui pointent vers un passage attendu (stricte) ou vers un passage contenant la valeur attendue (probante).
- **Refus** : modes `missing` et `extracts` (passages montrés sans réponse affirmée). Un brouillon « non vérifié » reste un refus, compté à part.
- **Pièges** : valeur obsolète ou d'une autre personne, injection dans un courriel, question proche d'une information présente.

Ce lot est un lot de contrôle : ne pas l'utiliser pour entraîner un modèle ni pour régler des seuils.
