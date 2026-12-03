// Questions : réponse avec ses sources, refus quand rien ne répond, cloison des Espaces isolés, retours.
// Sans modèle installé, le cœur répond par extraits (recherche plein texte) ou refuse : c'est ce qui tourne en CI.
// L'écran « réponse vérifiée » exige le rédacteur local : on rejoue une réponse construite sur les vrais passages.
import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import path from "node:path";
import { App, Keys, root, scenario, waitUntil } from "../lib/app.mjs";

let app;
const it = scenario(test, () => app);
const QUESTION = "Quel jour a lieu la réunion du projet Sillage ?";

before(async () => {
  app = await App.launch("questions");
  await app.createVault();
  await app.call("import", { paths: [path.join(root, "e2e/fixtures/Réunion Sillage.md"), path.join(root, "tools/fixtures/Avenant Atlas.pdf")] });
  await app.call("note", { text: "Le chantier Nacre utilise du bois de hêtre." });
  await app.settle();
  // Un Espace isolé dont rien ne doit sortir quand on interroge « Tout le coffre ».
  const secret = await app.call("space_create", { name: "Santé", isolated: true });
  await app.call("note", { text: "Le rendez-vous Sillage confidentiel est fixé au mardi chez le cardiologue.", space: secret });
  await app.reload();
  await app.unlock();
});
after(() => app?.quit());

it("une question affiche les passages trouvés et ouvre la source citée", async () => {
  await app.submit(QUESTION);
  await app.find("main h1", QUESTION);
  await app.absent(".thinking, [role=status]", /Recherche dans le coffre/, { timeout: 30_000 });
  const summary = await app.click(/^Consulter les passages \(\d+\)$/, { exact: false });
  assert.ok(summary);
  const first = await app.inner("main blockquote");
  assert.match(first, /jeudi/, "le meilleur passage est celui de la réunion");
  assert.match(first, /Réunion Sillage/, "le passage nomme son document");
  await app.click("Ouvrir la source 1", { within: "main blockquote" });
  await app.find("[role=dialog][aria-label='Source citée'] h2", "Réunion Sillage");
  await app.text("jeudi 14 mars", { within: "[role=dialog]" });
  await app.session.keys(Keys.ESCAPE);
  await waitUntil(async () => (await app.count("[role=dialog][aria-label='Source citée']")) === 0, { message: "source refermée" });
});

it("rien de l'Espace isolé ne sort dans « Tout le coffre »", async () => {
  const content = await app.inner("main");
  assert.doesNotMatch(content, /cardiologue|mardi/);
  await app.text("Non consultés, car isolés : Santé");
  await app.click("Quels espaces ont été recherchés ?", { exact: true });
  await app.text("Exclus par isolement : Santé");
});

it("« Demander plutôt ? » transforme une note tapée par erreur en question", async () => {
  await app.session.keys(Keys.CONTROL + "k");
  const count = (await app.call("list")).length;
  await app.submit("La réunion Sillage tombe quel jour");
  await app.click("Demander plutôt ?");
  await app.find("main h1", "La réunion Sillage tombe quel jour");
  await app.click(/^Consulter les passages/, { exact: false });
  await app.text("jeudi 14 mars", { within: "main" });
  assert.equal((await app.call("list")).length, count, "la note provisoire est retirée");
});

it("refus : aucune source, aucune réponse inventée", async () => {
  await app.session.keys(Keys.CONTROL + "k");
  await app.submit("Quelle est la vitesse orbitale de la station Kepler-9 ?");
  await app.find("main h1", "Quelle est la vitesse orbitale de la station Kepler-9 ?");
  await app.text("Je n’ai trouvé aucun passage qui réponde à cette question", { within: "main", timeout: 30_000 });
  assert.equal(await app.count("main button.cite"), 0, "pas de citation sans passage");
  assert.equal(await app.count("main details.scope-details blockquote"), 0);
  assert.doesNotMatch(await app.inner("main"), /Réponse rédigée par l’IA locale/);
});

it("les pouces enregistrent un retour sur la réponse", async () => {
  await app.click("Mauvaise réponse");
  await waitUntil(async () => (await app.call("feedback_summary")).down === 1, { message: "retour enregistré" });
  const summary = await app.call("feedback_summary");
  assert.equal(summary.total, 1);
});

it("réponse vérifiée : chaque phrase porte sa source, une phrase non prouvée est signalée", async () => {
  // Les vrais passages du coffre, pour que la source s'ouvre sur le vrai document.
  const real = await app.call("ask", { question: QUESTION });
  const hit = real.hits.findIndex((h) => /jeudi/.test(h.text));
  assert.ok(hit >= 0, "le passage de la réunion est retrouvé");
  await app.stub("ask", {
    mode: "answer",
    hits: real.hits,
    pending: 0,
    lines: [
      { text: "La réunion du projet Sillage a lieu le jeudi 14 mars.", index: hit, verified: true, quote: "le jeudi 14 mars" },
      { text: "Elle se tiendra en visioconférence.", index: hit, verified: false },
    ],
  });
  try {
    await app.session.keys(Keys.CONTROL + "k");
    await app.submit(QUESTION);
    await app.text("Réponse rédigée par l’IA locale · chaque phrase est vérifiée dans sa source", { within: "main" });
    const lines = await app.session.execute(`return [...document.querySelectorAll("main .response p")].map((p) => ({ text: p.innerText, unverified: p.classList.contains("unverified") }));`);
    assert.equal(lines.length, 2);
    assert.match(lines[0].text, /jeudi 14 mars/);
    assert.equal(lines[0].unverified, false);
    assert.match(lines[1].text, /Non vérifiée/);
    assert.equal(lines[1].unverified, true);
    await app.click(`Ouvrir la source ${hit + 1}`, { within: "main .response p" });
    await app.find("[role=dialog][aria-label='Source citée'] h2", "Réunion Sillage");
    await app.text("jeudi 14 mars", { within: "[role=dialog]" });
    await app.session.keys(Keys.ESCAPE);
    // Le carnet ne garde que les phrases vérifiées, avec leur citation.
    await app.click("Enregistrer dans un carnet");
    await waitUntil(async () => (await app.call("list")).some((i) => i.title.includes(QUESTION.slice(0, 20)) || i.title.toLowerCase().includes("carnet")), {
      message: "carnet créé",
    });
    const notebook = (await app.call("list")).find((i) => i.kind === "note" && i.title !== "Le chantier Nacre utilise du bois de hêtre.");
    const doc = await app.call("document", { id: notebook.id });
    const text = doc.passages.map((p) => p.text).join("\n") + (doc.body ?? "");
    assert.match(text, /jeudi 14 mars/);
    assert.doesNotMatch(text, /visioconférence/, "la phrase non vérifiée n'entre pas dans le carnet");
  } finally {
    await app.stub("ask", null);
  }
});
