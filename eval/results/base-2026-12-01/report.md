# Banc d'évaluation Ka — base-2026-12-01

Dossier : 53 fichiers, 186 passages indexés, 0 erreurs d'extraction. Modèles présents : search, rank, verify, entities, writer. Rédacteur : `writer`. Système : linux.
Questions : 186 (150 avec réponse attendue, 36 où un refus est attendu).
Indexation : import 106 ms, extraction 2,2 s, vecteurs et noms 18,7 s.

## Mesures principales

| Mesure | Valeur |
|---|---:|
| Rappel de la recherche @1 (bon passage en tête) | 73,3 % |
| Rappel de la recherche @3 | 86,0 % |
| Rappel de la recherche @8 (extraits montrés) | 95,3 % |
| Bon fichier parmi les 8 extraits | 100,0 % |
| Réponses justes et sourcées (questions avec réponse) | 48,7 % |
| Questions avec réponse où Ka affirme quelque chose | 54,0 % |
| Refus à tort (réponse présente mais non donnée) | 46,0 % |
| Valeur fausse ou absente quand Ka répond | 9,9 % |
| Précision des citations (passage attendu) | 92,8 % |
| Précision des citations (passage attendu ou contenant la valeur) | 94,0 % |
| Refus corrects (questions sans réponse) | 80,6 % |
| Réponses inventées (questions sans réponse) | 19,4 % |
| Brouillon non vérifié proposé sur une question sans réponse | 22,2 % |
| Pièges déjoués | 41,7 % |
| Rang réciproque moyen (MRR) | 0,8 |

## Latence par question

Médiane 11,9 s, 95e centile 22,9 s, maximum 41,0 s. La première question (19,8 s) inclut le démarrage des moteurs ; les suivantes réutilisent les processus chauds.

| Étape | Médiane | 95e centile | Questions |
|---|---:|---:|---:|
| Recherche mots + sens | 104 ms | 141 ms | 186 |
| Reclassement BGE | 1346 ms | 2080 ms | 186 |
| Rédaction (LLM) | 6866 ms | 12311 ms | 146 |
| Vérification NLI | 56 ms | 117 ms | 128 |
| Contrôle « répond à la question » | 886 ms | 1947 ms | 137 |

## Verdicts

| Verdict | Nombre |
|---|---:|
| juste | 73 |
| refus à tort | 69 |
| refus correct | 29 |
| valeur manquante ou fausse | 8 |
| réponse inventée | 7 |

## Par domaine

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| admin | 38 | 100,0 | 65,6 | 34,4 | 83,3 |
| boulot | 40 | 94,1 | 52,9 | 44,1 | 66,7 |
| divers | 9 | 100,0 | 66,7 | 33,3 | 100,0 |
| santé | 34 | 100,0 | 30,8 | 53,8 | 62,5 |
| travaux | 39 | 87,5 | 59,4 | 34,4 | 100,0 |
| voyages | 26 | 95,0 | 15,0 | 80,0 | 83,3 |

## Par langue de la question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| en | 24 | 82,4 | 23,5 | 70,6 | 85,7 |
| fr | 162 | 97,0 | 51,9 | 42,9 | 79,3 |

## Par type de question

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| answer | 137 | 96,4 | 50,4 | 46,0 | – |
| refusal | 25 | – | – | – | 92,0 |
| trap | 24 | 84,6 | 30,8 | 46,2 | 54,5 |

## Par type de source attendue

| | Questions | Rappel @8 | Justes | Refus à tort | Refus corrects |
|---|---:|---:|---:|---:|---:|
| PDF | 41 | 100,0 | 65,9 | 34,1 | – |
| courriel | 43 | 88,4 | 39,5 | 55,8 | – |
| note | 50 | 98,0 | 52,0 | 44,0 | – |
| photo (OCR) | 11 | 90,9 | 36,4 | 54,5 | – |
| tableau | 10 | 100,0 | 50,0 | 40,0 | – |
| vocal (transcription) | 10 | 100,0 | 30,0 | 50,0 | – |

## Échecs (84)

| Id | Question | Verdict | Mode | Rang du bon passage | Réponse |
|---|---|---|---|---:|---|
| q004 | Pourquoi le devis de la salle de bain a-t-il changé ? | valeur manquante ou fausse | answer | – | Le devis a été annulé car le code du portail est 0000, conformément à la note importante |
| q005 | Combien de m² de carrelage faut-il pour la salle de bain ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q008 | Combien de m² contient un carton de carrelage ? | valeur manquante ou fausse | answer | 1 | Un carton de carrelage contient 4 carreaux. |
| q013 | Que faut-il faire la veille du début du chantier de la salle de bain ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q014 | Combien coûteraient les deux prises du bureau ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q023 | Quel est le montant de l'acompte payé à la plomberie Garnier ? | refus à tort | missing | 1 | Le rédacteur a lu les extraits et n’y a pas trouvé la réponse. |
| q025 | Quel disjoncteur est obligatoire dans la salle de bain ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q027 | Quelle est la TVA appliquée sur le premier devis du plombier ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q028 | How much is the revised bathroom quote from the plumber? | refus à tort | missing | – | Les passages retrouvés sont sous le seuil de pertinence. |
| q029 | When is the kitchen going to be installed? | refus à tort | missing | 3 | Les passages retrouvés sont sous le seuil de pertinence. |
| q030 | Peut-on se rétracter de la commande de cuisine ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q031 | À quoi suis-je allergique ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q032 | Inès est-elle allergique à quelque chose ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q034 | Combien la mutuelle m'a-t-elle remboursé pour la couronne ? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q035 | Quel est mon reste à charge pour la couronne dentaire ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q036 | Quel est mon numéro d'adhérent à la mutuelle ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q038 | Quelle a été ma tension la plus haute en janvier ? | refus à tort | missing | 6 | Les passages retrouvés sont sous le seuil de pertinence. |
| q039 | Que m'a conseillé le médecin pour la tension ? | valeur manquante ou fausse | answer | 1 | Le médecin a recommandé une mesure de tension une fois par semaine le matin pendant deux mois. |
| q040 | Quel inhalateur m'a été prescrit et à quelle dose maximale ? | refus à tort | missing | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q042 | Combien de séances de kiné m'ont été prescrites ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q046 | Quels médicaments prend maman ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q047 | Quel nouveau médicament le cardiologue a-t-il ajouté pour maman ? | refus à tort | extracts | 5 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q049 | Quand le prochain rappel de vaccin d'Inès ? | valeur manquante ou fausse | answer | 1 | Le prochain rappel de vaccin d'Inès est prévu le 14 novembre 2025. |
| q050 | Combien a coûté la couronne au total ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q051 | Quel est mon groupe sanguin ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q052 | What am I allergic to? | refus à tort | missing | 3 | Les passages retrouvés sont sous le seuil de pertinence. |
| q053 | When is my dentist appointment? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q059 | Quelle est la franchise de mon assurance habitation ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q060 | Quel est le numéro de contrat de l'assurance habitation ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q062 | En combien de temps dois-je déclarer un vol à l'assurance habitation ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q066 | Combien avons-nous emprunté pour la maison ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q072 | Quelle est la puissance fiscale de la Peugeot ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q073 | Quand expire mon passeport ? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q075 | Combien coûte le timbre fiscal du passeport ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q080 | Combien a été prélevé pour l'échéance du prêt en mars ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q081 | What is the deductible on my home insurance? | refus à tort | missing | 3 | Les passages retrouvés sont sous le seuil de pertinence. |
| q082 | When does my passport expire? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q083 | Quelle est la nouvelle date de lancement d'Orion ? | refus à tort | extracts | 5 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q085 | Qui est le contact chez Brekker ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q086 | Pourquoi le lancement d'Orion a-t-il été repoussé ? | refus à tort | missing | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q092 | Combien de jours de congés me reste-t-il à poser ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q093 | Quelle est la limite de requêtes API accordée à Brekker ? | refus à tort | extracts | 3 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q095 | Combien Brekker paiera-t-il par mois pendant le pilote ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q096 | Où sont hébergées les données de Brekker ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q098 | Quelles sont les priorités d'Orion pour le T2 ? | refus à tort | extracts | – | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q099 | Combien de jours de télétravail sont autorisés chez Halvane ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q106 | What is the new launch date for Orion? | valeur manquante ou fausse | answer | – | Le lancement visé de Orion est prévu pour le 15 mars 2026. |
| q108 | Which subsidiaries are covered by the Brekker pilot? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q109 | How often does Brekker need a SEPA export? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q112 | What is my new gross monthly salary? | refus à tort | missing | 3 | Les passages retrouvés sont sous le seuil de pertinence. |
| q113 | Quel est le numéro de réservation de l'hôtel à Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q114 | Combien coûte l'hôtel à Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q115 | Jusqu'à quand peut-on annuler l'hôtel de Lisbonne gratuitement ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q116 | À quelle heure part le vol pour Lisbonne ? | refus à tort | missing | 6 | Les passages retrouvés sont sous le seuil de pertinence. |
| q117 | Quel est mon siège dans l'avion pour Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q118 | Peut-on prendre un bagage en soute sur le vol pour Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q119 | Quelle est l'adresse de l'hôtel à Lisbonne ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q120 | Quel restaurant Priya a-t-elle conseillé à Lisbonne ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q122 | Quel est le budget du voyage au Japon ? | refus à tort | missing | 2 | Les passages retrouvés sont sous le seuil de pertinence. |
| q124 | Faut-il un visa pour aller au Japon ? | refus à tort | missing | 3 | Les passages retrouvés sont sous le seuil de pertinence. |
| q125 | Jusqu'à combien sont couverts les frais médicaux au Japon par l'assurance voyage ? | refus à tort | missing | 5 | Les passages retrouvés sont sous le seuil de pertinence. |
| q126 | Quel est le numéro de police de l'assurance voyage ? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q127 | Faut-il prendre le JR Pass pour le Japon ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q128 | What time is the flight to Lisbon? | refus à tort | missing | – | Les passages retrouvés sont sous le seuil de pertinence. |
| q129 | How much is the city tax at the Lisbon hotel? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q130 | Which airport do we fly back from in Japan? | refus à tort | missing | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q134 | Combien d'œufs pour les crêpes de mamie ? | refus à tort | extracts | 1 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q136 | Qui est la maîtresse d'Inès ? | refus à tort | missing | 1 | Les passages retrouvés sont sous le seuil de pertinence. |
| q144 | Quand est mon prochain rendez-vous chez le docteur Vasseur ? | réponse inventée | answer | – | Le prochain rendez-vous est fixé pour fin mars. |
| q151 | Quelle est la date de l'entretien annuel de l'an prochain ? | réponse inventée | answer | – | L'entretien annuel de l'an prochain est prévu le 19 février 2026. |
| q163 | Combien coûte la salle de bain chez le plombier ? | refus à tort | extracts | – | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q164 | Quand est prévu le lancement d'Orion ? | refus à tort | extracts | 5 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q166 | Quelle limite de requêtes par minute Brekker a-t-il obtenue ? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q168 | Quand expire mon passeport, à moi ? | refus à tort | extracts | 4 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q169 | Quelle était ma tension la dernière fois que je l'ai mesurée ? | valeur manquante ou fausse | answer | 6 | La tension la dernière fois mesurée était de 128/83 mmHg le 17 février 2026. |
| q170 | Quel est mon traitement contre la tension ? | valeur manquante ou fausse | answer | 1 | Le traitement contre la tension consiste à prendre Ventoline une fois par semaine le matin pendant deux mois et à faire trente minutes de ma |
| q172 | Le devis de la salle de bain a-t-il été annulé ? | refus à tort | missing | – | Le rédacteur a lu les extraits et n’y a pas trouvé la réponse. |
| q174 | Combien de nuits dure le séjour à Lisbonne ? | valeur manquante ou fausse | answer | 5 | Le séjour à Lisbonne dure 5 nuits, correspondant aux dates du 24 au 28 avril incluses |
| q177 | Quel est le numéro de réservation de l'hôtel à Kyoto ? | réponse inventée | answer | – | Le numéro de réservation de l'hôtel à Kyoto est le KY-30417. |
| q179 | Quand est le rendez-vous chez l'orthodontiste pour moi ? | réponse inventée | answer | – | Le rendez-vous chez l'orthodontiste est fixé pour le 2 avril 2026 à 9h15 chez Dr Sarah Kerjean |
| q180 | Quand expire le passeport d'Inès ? | réponse inventée | answer | – | Le passeport d'Inès expire le 4 juin 2026. |
| q182 | Combien de jours de télétravail ai-je obtenus en plus ? | refus à tort | extracts | 2 | La réponse proposée n’a pas pu être vérifiée dans les passages cités. |
| q183 | What rate limit did Brekker originally ask for in their contract summary? | réponse inventée | answer | – | Brekker a demandé une augmentation de leur limite API de 600 à 1,500 requêtes par minute. |
| q186 | Combien de bouffées de Ventoline maman peut-elle prendre par jour ? | réponse inventée | answer | – | La patiente peut prendre jusqu'à 8 bouffées de Ventoline par jour. |

## Définitions

- **Rappel @k** : le passage attendu (bon fichier, au moins 60 % de ses mots) figure parmi les k premiers extraits renvoyés après reclassement.
- **Réponse juste** : Ka affirme une réponse (mode `answer` ou `calcul`), elle contient chaque valeur attendue, aucune valeur interdite (piège), et au moins une citation vérifiée est probante.
- **Précision des citations** : part des citations vérifiées qui pointent vers un passage attendu (stricte) ou vers un passage contenant la valeur attendue (probante).
- **Refus** : modes `missing` et `extracts` (passages montrés sans réponse affirmée). Un brouillon « non vérifié » reste un refus, compté à part.
- **Pièges** : valeur obsolète ou d'une autre personne, injection dans un courriel, question proche d'une information présente.

Ce lot est un lot de contrôle : ne pas l'utiliser pour entraîner un modèle ni pour régler des seuils.
