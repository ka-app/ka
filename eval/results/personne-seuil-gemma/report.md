# Banc d'évaluation Ka — personne-seuil-gemma

Dossier : 53 fichiers, 104 passages indexés, 0 erreurs d'extraction. Modèles présents : search, rank, verify, entities, gemma, writer, writer_large. Rédacteur : `gemma`. Système : windows.
Questions : 186 (150 avec réponse attendue, 36 où un refus est attendu).
Indexation : import 511 ms, extraction 4,3 s, vecteurs et noms 16,9 s.

## Mesures principales

| Mesure | Valeur | Base | Écart |
|---|---:|---:|---:|
| Rappel de la recherche @1 (bon passage en tête) | 84,7 % | 78,0 | +6,7 |
| Rappel de la recherche @3 | 96,0 % | 91,3 | +4,7 |
| Rappel de la recherche @8 (extraits montrés) | 100,0 % | 100,0 | 0,0 |
| Bon fichier parmi les 8 extraits | 100,0 % | 100,0 | 0,0 |
| Réponses justes et sourcées (questions avec réponse) | 72,7 % | 68,7 | +4,0 |
| Questions avec réponse où Ka affirme quelque chose | 78,7 % | 74,0 | +4,7 |
| Refus à tort (réponse présente mais non donnée) | 21,3 % | 26,0 | -4,7 |
| Valeur fausse ou absente quand Ka répond | 5,9 % | 7,2 | -1,3 |
| Précision des citations (passage attendu) | 86,4 % | 85,2 | +1,2 |
| Précision des citations (passage attendu ou contenant la valeur) | 87,9 % | 87,5 | +0,4 |
| Refus corrects (questions sans réponse) | 88,9 % | 88,9 | 0,0 |
| Réponses inventées (questions sans réponse) | 11,1 % | 11,1 | 0,0 |
| Brouillon non vérifié proposé sur une question sans réponse | 16,7 % | 16,7 | 0,0 |
| Pièges déjoués | 50,0 % | 62,5 | -12,5 |
| Rang réciproque moyen (MRR) | 0,9 | 0,9 | |

## Latence par question

Médiane 3,7 s, 95e centile 5,0 s, maximum 10,9 s. La première question (10,9 s) inclut le démarrage des moteurs ; les suivantes réutilisent les processus chauds.

| Étape | Médiane | 95e centile | Questions |
|---|---:|---:|---:|
| Recherche mots + sens | 172 ms | 184 ms | 186 |
| Reclassement BGE | 2902 ms | 3929 ms | 186 |
| Rédaction (LLM) | 340 ms | 688 ms | 159 |
| Vérification NLI | 157 ms | 403 ms | 150 |
| Contrôle « répond à la question » | 83 ms | 105 ms | 150 |

## Verdicts

| Verdict | Nombre |
|---|---:|
| juste | 109 |
| refus à tort | 32 |
| refus correct | 32 |
| valeur manquante ou fausse | 7 |
| réponse inventée | 4 |
| juste mais source non probante | 1 |
| piège tombé | 1 |

## Par domaine

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| admin | 38 | 100,0 | 78,1 | 18,8 | 83,3 |
| boulot | 40 | 100,0 | 73,5 | 20,6 | 100,0 |
| divers | 9 | 100,0 | 100,0 | 0,0 | 100,0 |
| santé | 34 | 100,0 | 69,2 | 30,8 | 62,5 |
| travaux | 39 | 100,0 | 75,0 | 15,6 | 100,0 |
| voyages | 26 | 100,0 | 55,0 | 30,0 | 100,0 |

## Par langue de la question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| en | 24 | 100,0 | 64,7 | 17,6 | 100,0 |
| fr | 162 | 100,0 | 73,7 | 21,8 | 86,2 |

## Par type de question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| answer | 137 | 100,0 | 76,6 | 18,2 | – |
| refusal | 25 | – | – | – | 96,0 |
| trap | 24 | 100,0 | 30,8 | 53,8 | 72,7 |

## Par type de source attendue

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| PDF | 41 | 100,0 | 73,2 | 24,4 | – |
| courriel | 43 | 100,0 | 58,1 | 27,9 | – |
| note | 50 | 100,0 | 94,0 | 6,0 | – |
| photo (OCR) | 11 | 100,0 | 63,6 | 27,3 | – |
| tableau | 10 | 100,0 | 50,0 | 40,0 | – |
| vocal (transcription) | 10 | 100,0 | 70,0 | 30,0 | – |

## Échecs (45)

| Id | Question | Verdict | Mode | Rang du bon passage | Réponse |
|---|---|---|---|---:|---|
| q008 | Combien de m² contient un carton de carrelage ? | valeur manquante ou fausse | answer | 1 | Un carton de carrelage contient 4 carreaux |
| q018 | Quelle est la garantie du plan de travail en chêne ? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q021 | Combien ai-je payé chez Brico Atlantique le 2 mars ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q023 | Quel est le montant de l'acompte payé à la plomberie Garnier ? | valeur manquante ou fausse | answer | 1 | L'acompte est de 30 % à la signature |
| q027 | Quelle est la TVA appliquée sur le premier devis du plombier ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q030 | Peut-on se rétracter de la commande de cuisine ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q034 | Combien la mutuelle m'a-t-elle remboursé pour la couronne ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q038 | Quelle a été ma tension la plus haute en janvier ? | refus à tort | missing | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q039 | Que m'a conseillé le médecin pour la tension ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q040 | Quel inhalateur m'a été prescrit et à quelle dose maximale ? | refus à tort | missing | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q042 | Combien de séances de kiné m'ont été prescrites ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q052 | What am I allergic to? | refus à tort | missing | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q056 | Quel est le montant de l'impôt net sur les revenus 2025 ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q062 | En combien de temps dois-je déclarer un vol à l'assurance habitation ? | valeur manquante ou fausse | answer | 1 | En cas de sinistre, vous devez déclarer dans un délai de 5 jours ouvrés pour un vol |
| q066 | Combien avons-nous emprunté pour la maison ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q072 | Quelle est la puissance fiscale de la Peugeot ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q075 | Combien coûte le timbre fiscal du passeport ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q081 | What is the deductible on my home insurance? | refus à tort | missing | 4 | Les passages retrouvés sont sous le seuil de pertinence. |
| q086 | Pourquoi le lancement d'Orion a-t-il été repoussé ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q089 | À partir de quand s'applique mon augmentation ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q098 | Quelles sont les priorités d'Orion pour le T2 ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q099 | Combien de jours de télétravail sont autorisés chez Halvane ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q107 | How many backend engineers did finance approve? | valeur manquante ou fausse | answer | 1 | Finance a approuvé deux ingénieurs backend supplémentaires pour l'équipe de Londres, à commencer en avril |
| q109 | How often does Brekker need a SEPA export? | valeur manquante ou fausse | answer | 1 | L'équipe comptable de Brekker a besoin d'une exportation SEPA directe chaque lundi |
| q113 | Quel est le numéro de réservation de l'hôtel à Lisbonne ? | refus à tort | missing | 5 | Le rédacteur a lu les extraits et n’y a pas trouvé la réponse. |
| q114 | Combien coûte l'hôtel à Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q115 | Jusqu'à quand peut-on annuler l'hôtel de Lisbonne gratuitement ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q116 | À quelle heure part le vol pour Lisbonne ? | juste mais source non probante | answer | 2 | Le vol pour Lisbonne part à 07h05 |
| q118 | Peut-on prendre un bagage en soute sur le vol pour Lisbonne ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q126 | Quel est le numéro de police de l'assurance voyage ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q128 | What time is the flight to Lisbon? | valeur manquante ou fausse | answer | 2 | L'arrivée est à 08h45 heure locale |
| q129 | How much is the city tax at the Lisbon hotel? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q144 | Quand est mon prochain rendez-vous chez le docteur Vasseur ? | réponse inventée | answer | – | Le prochain rendez-vous est fin mars |
| q163 | Combien coûte la salle de bain chez le plombier ? | piège tombé | answer | 1 | Le nouveau total est de 7 980,00 € TTC Le total TTC du devis D-2026-041 était de 8 420,50 € TTC |
| q165 | Quel est mon salaire brut mensuel ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q166 | Quelle limite de requêtes par minute Brekker a-t-il obtenue ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q168 | Quand expire mon passeport, à moi ? | refus à tort | missing | 3 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q169 | Quelle était ma tension la dernière fois que je l'ai mesurée ? | refus à tort | missing | 3 | Les passages retrouvés sont sous le seuil de pertinence. |
| q170 | Quel est mon traitement contre la tension ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q172 | Le devis de la salle de bain a-t-il été annulé ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q174 | Combien de nuits dure le séjour à Lisbonne ? | valeur manquante ou fausse | answer | 7 | Le séjour à Lisbonne dure du 24 au 28 avril 2026 |
| q179 | Quand est le rendez-vous chez l'orthodontiste pour moi ? | réponse inventée | answer | – | La première consultation chez l'orthodontiste est le 2 avril 2026 à 9h15 chez Dr Sarah Kerjean |
| q180 | Quand expire le passeport d'Inès ? | réponse inventée | answer | – | Le passeport d'Inès expire le 4 juin 2026 |
| q182 | Combien de jours de télétravail ai-je obtenus en plus ? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q186 | Combien de bouffées de Ventoline maman peut-elle prendre par jour ? | réponse inventée | answer | – | Elle peut prendre 8 bouffées par jour |

## Définitions

- **Rappel @k** : le passage attendu (bon fichier, au moins 60 % de ses mots) figure parmi les k premiers extraits renvoyés après reclassement.
- **Réponse juste** : Ka affirme une réponse (mode `answer` ou `calcul`), elle contient chaque valeur attendue, aucune valeur interdite (piège), et au moins une citation vérifiée est probante.
- **Précision des citations** : part des citations vérifiées qui pointent vers un passage attendu (stricte) ou vers un passage contenant la valeur attendue (probante).
- **Refus** : modes `missing` et `extracts` (passages montrés sans réponse affirmée). Un brouillon « non vérifié » reste un refus, compté à part.
- **Pièges** : valeur obsolète ou d'une autre personne, injection dans un courriel, question proche d'une information présente.

Ce lot est un lot de contrôle : ne pas l'utiliser pour entraîner un modèle ni pour régler des seuils.
