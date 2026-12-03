// node --experimental-strip-types tools/intent.test.mjs
import assert from "node:assert/strict";
import { assistKind, looksLikeQuestion, visualKind } from "../src/intent.ts";

const expected = {
  summary: ["Résume le projet Nacrel", "résume mes derniers dépôts", "Fais-moi un résumé de la réunion", "peux-tu résumer le vocal de mardi ?",
    "Fais le point sur le chantier", "Synthétise les mails du traiteur", "Donne-moi une synthèse"],
  todo: ["Fais-moi une to-do", "fais une liste de tâches pour la kermesse", "Prépare ma todo de la semaine", "Qu'est-ce que je dois faire cette semaine ?",
    "Qu'est-ce que j'ai à faire", "Liste les choses à faire sur le projet Nacrel", "Crée une checklist pour le déménagement"],
  notes: ["Prépare des notes sur la réunion", "Rédige un compte rendu du vocal", "Fais-moi une fiche sur Lise Mavrel", "prépare-moi des notes pour demain"],
  advice: ["Donne-moi des conseils pour la visite", "Que me conseilles-tu pour le budget ?", "Tu me conseilles quoi ?", "Aide-moi à préparer la réunion de lundi",
    "Que me recommandes-tu pour ce devis ?"],
};
for (const [kind, requests] of Object.entries(expected))
  for (const request of requests) assert.equal(assistKind(request), kind, request);

for (const request of [
  "Qu'est-ce que je dois faire pour purger le radiateur ?", "Quel est le résumé du contrat ?", "Qui a fait la liste des courses ?",
  "Quand dois-je envoyer le devis ?", "Quel conseil a donné le médecin ?", "Où sont mes notes sur Nacrel ?",
  "Note que je dois faire une to-do demain.", "Le résumé de la réunion est prêt.", "J'ai préparé des notes pour lundi.",
  "Paul m'a donné des conseils.", "La liste des tâches est affichée au mur.",
]) assert.equal(assistKind(request), null, request);

assert.equal(looksLikeQuestion("Quel est le résumé du contrat ?"), true);

// Récit dicté qui finit par une question à soi-même : une note. Même forme qu’un cas signalé, noms inventés.
for (const note of [
  "Là, du coup, on est le 30 novembre. Il faut que je fasse encore quelques trucs à peaufiner sur la maquette Nacrel, des détails sur la vue 3D au niveau de la fumée. Il y a quelques bugs, puis je crois qu'il y a encore d'autres trucs, mais honnêtement, je ne me rappelle plus ce que je dois faire. Il faudra que je redéploie, etc. Et il faudrait que je demande à Timéo ou à Lise s'ils ont besoin des accès pour la démo, ou si les vidéos ça suffit ?",
  "J'ai vu le plombier ce matin. Il repasse jeudi. Je lui demande le devis ?",
  "il faut que je rappelle la mairie pour la salle parce que la dernière fois personne ne savait si on pouvait venir le samedi avec les tables et les chaises et aussi vérifier pour les clés du local avant la réunion avec les parents de la semaine prochaine ok ?",
  "Comment dire, la réunion s'est mal passée. Karim a râlé sur le budget. On en reparle lundi.",
]) assert.equal(looksLikeQuestion(note), false, note);
for (const asked of [
  "Il vient quand le carreleur ?", "J'ai oublié, le devis c'est combien ?", "Qui vient jeudi ? Et à quelle heure ?",
  "Qui vient ? À quelle heure ? Où est-ce qu'on se retrouve ?",
  "Est-ce que tu peux me retrouver ce que le plombier avait dit à propos du devis pour la salle de bain quand il est passé la semaine dernière, parce que je ne sais plus s'il comptait la dépose de la baignoire dans le prix ou pas du tout ?",
]) assert.equal(looksLikeQuestion(asked), true, asked);
const visuals = {
  table: ["Compare les trois devis de peinture", "Fais-moi un tableau des horaires", "Mets les forfaits en tableau", "Peux-tu comparer les salles ?", "Tableau comparatif des offres"],
  timeline: ["Fais la chronologie du chantier", "Montre-moi une frise des échéances", "Chronologie du dossier de subvention"],
  bars: ["Fais un graphique des dépenses de la kermesse", "Montre les recettes en barres", "Graphique des kilomètres par véhicule"],
};
for (const [kind, requests] of Object.entries(visuals))
  for (const request of requests) assert.equal(visualKind(request), kind, request);
for (const plainQuestion of ["Que dit le tableau des stocks ?", "Quel est le prix du devis Rivage ?", "Le graphique de Karim est prêt.",
  "Qui compare les devis ?", "Donne-moi des conseils", "Montre-moi le mail du traiteur", "Résume mes derniers dépôts"])
  assert.equal(visualKind(plainQuestion), null, plainQuestion);

// Les mêmes intentions écrites en anglais.
const expectedEn = {
  summary: ["Summarize the Nacrel project", "summarise my latest items", "Can you sum up Tuesday's voice memo?", "Give me a summary of the meeting",
    "Recap the emails from the caterer", "Catch me up on the renovation"],
  todo: ["Make me a to-do list", "make a task list for the school fair", "Prepare my todo for the week", "What do I need to do this week?",
    "What should I do today", "List my tasks", "Create a checklist for the move", "to-do list"],
  notes: ["Prepare notes on the meeting", "Write up the voice memo", "Draft meeting notes for Monday", "Make me a fact sheet about Lise Mavrel"],
  advice: ["Give me some advice for the visit", "What do you recommend for the budget?", "Any tips for the interview?", "Help me prepare Monday's meeting",
    "What would you suggest for this quote?"],
};
for (const [kind, requests] of Object.entries(expectedEn))
  for (const request of requests) assert.equal(assistKind(request), kind, request);
for (const request of [
  "What do I need to do to bleed the radiator?", "What is the summary of the contract?", "Who made the shopping list?",
  "When should I send the quote?", "What advice did the doctor give?", "Where are my notes on Nacrel?",
  "Note that I must make a to-do tomorrow.", "The meeting summary is ready.", "I prepared notes for Monday.",
  "Paul gave me some advice.", "The task list is on the wall.", "Recap of the meeting is ready.",
]) assert.equal(assistKind(request), null, request);
for (const asked of [
  "Who is coming on Thursday", "what's the budget for the Lyon project", "How much was the plumber's quote", "Is there a meeting tomorrow",
  "Did Paul send the invoice", "Can you tell me what the plumber said", "Remind me what Karim said about the budget", "Where did I put the lease?",
]) assert.equal(looksLikeQuestion(asked), true, asked);
for (const note of [
  "Will called about the quote", "Paul is coming Thursday at 10", "Remind me to call the town hall", "Note that the lease ends in March",
  "When I got home, I called the plumber", "So I saw the plumber this morning. He's coming back Thursday. The quote is 1,200 euros. Should I ask for a discount?",
]) assert.equal(looksLikeQuestion(note), false, note);
const visualsEn = {
  table: ["Compare the three paint quotes", "Put the plans in a table", "Can you compare the venues?", "Comparison table of the offers", "Make me a table of opening hours"],
  timeline: ["Make a timeline of the renovation", "Show me the deadlines in chronological order", "Timeline of the grant application"],
  bars: ["Make a chart of the school fair expenses", "Show the income as a bar chart", "Plot the mileage per vehicle"],
};
for (const [kind, requests] of Object.entries(visualsEn))
  for (const request of requests) assert.equal(visualKind(request), kind, request);
for (const plainQuestion of ["What does the stock table say?", "What is the price of the Rivage quote?", "Karim's chart is ready.",
  "Who compares the quotes?", "Give me some advice", "Show me the caterer's email", "Summarize my latest items"])
  assert.equal(visualKind(plainQuestion), null, plainQuestion);

console.log("intention : tous les cas passent");
