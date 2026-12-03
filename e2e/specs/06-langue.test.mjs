// Langue : Ka en anglais de bout en bout (guide d'accueil, accueil, réponse, refus, graphe, page d'entité),
// passage au français depuis les Réglages, et le cœur prévenu de la langue dans laquelle l'IA doit rédiger.
import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import path from "node:path";
import { App, Keys, root, scenario, waitUntil } from "../lib/app.mjs";

let app;
const it = scenario(test, () => app);
// Restes de français qui trahiraient un texte non traduit dans l'interface anglaise.
const FRENCH = /\b(Accueil|Réglages|Déposer|Dépose|Chercher|Aucun|Ouvrir|Rejeter|Confirmer|Annuler|dépôts?|Voir la source)\b/;

before(async () => {
  app = await App.launch("langue", { locale: "en", guide: true });
  await app.createVault();
});
after(() => app?.quit());

it("le guide d'accueil s'ouvre en anglais sur un coffre vide, puis se ferme", async () => {
  await app.find("#guide-title", "Welcome to Ka");
  await app.text("Interface language", { within: "[aria-labelledby='guide-title'], .guide, body" });
  // Le profil de la machine est déjà choisi (écran de premier lancement) : le guide saute l'étape du modèle.
  await app.text("Step 1 of 3", { within: "body" });
  await app.click("Next");
  await app.text("Step 2 of 3", { within: "body" });
  assert.doesNotMatch(await app.inner("body"), /Choose how Ka writes/);
  await app.click("Back");
  await app.find("#guide-title", "Welcome to Ka");
  await app.click("Skip the guide");
  await app.absent("#guide-title", "Welcome to Ka");
  const stored = await app.session.execute(`return localStorage.getItem("ka-guide-done")`);
  assert.equal(stored, "1", "le guide ne revient pas au prochain lancement");
});

it("l'accueil, la réponse par extraits et le refus sont en anglais", async () => {
  await app.call("import", { paths: [path.join(root, "e2e/fixtures/Réunion Sillage.md")] });
  await app.settle();
  await app.reload();
  await app.unlock();
  assert.equal(await app.session.execute(`return document.documentElement.lang`), "en");
  // Une question dont la réponse est dans le document français : les passages s'affichent, l'interface reste en anglais.
  await app.submit("Quel jour a lieu la réunion du projet Sillage ?");
  await app.click(/^See the passages \(\d+\)$/, { exact: false, timeout: 30_000 });
  assert.match(await app.inner("main blockquote"), /jeudi/);
  // Le refus vient du cœur en français : il est traduit à l'affichage.
  await app.session.keys(Keys.CONTROL + "k");
  await app.submit("What is the orbital speed of the Kepler-9 station?");
  await app.text("I found no passage that answers this question", { within: "main", timeout: 30_000 });
  assert.doesNotMatch(await app.inner("main"), /Je n’ai trouvé/);
});

it("le graphe, sa légende et la page d'entité sont en anglais", async () => {
  await app.click("Links");
  await app.find("h1", "Graph");
  await app.find(".legend button", /Project|Person|Role|Date|Amount/);
  const inspector = await app.inner(".graph-inspector");
  assert.doesNotMatch(inspector, FRENCH, inspector);
  await app.clickElement(await app.find(".node-result", "Sillage"));
  await app.click("Open the page");
  await app.find(".entity-page h1", "Sillage");
  await app.text("What your items say", { within: ".entity-page" });
  const page = await app.inner(".entity-page");
  assert.doesNotMatch(page, FRENCH, page);
  await app.click("Graph", { within: ".entity-page" });
});

it("passer au français depuis les Réglages change l'interface et prévient le cœur", async () => {
  await app.session.execute(`window.__e2e.ops.length = 0; return true;`);
  await app.click("Settings");
  await app.find("h2, h1", "Settings");
  const select = await app.find("select", "Language", { within: "[role=dialog], .settings, body" });
  await app.session.execute(
    `arguments[0].value = "fr"; arguments[0].dispatchEvent(new Event("change", { bubbles: true })); return true;`,
    select,
  );
  await app.find("h2, h1", "Réglages");
  await waitUntil(() => app.session.execute(`return window.__e2e.ops.includes("locale_set")`), {
    message: "langue transmise au cœur",
  });
  assert.equal(await app.session.execute(`return localStorage.getItem("ka-locale")`), "fr");
  assert.equal(await app.session.execute(`return document.documentElement.lang`), "fr");
});
