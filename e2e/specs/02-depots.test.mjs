// Dépôts : note tapée, fichiers choisis, dossier entier, glisser-déposer, doublon, format refusé, suppression.
import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { App, Keys, root, scenario, waitUntil } from "../lib/app.mjs";

const fixtures = path.join(root, "e2e/fixtures");
const file = (name) => path.join(fixtures, name);
const pdf = path.join(root, "tools/fixtures/Avenant Atlas.pdf");

let app;
const it = scenario(test, () => app);

before(async () => {
  app = await App.launch("depots");
  await app.createVault();
});
after(() => app?.quit());

it("une phrase tapée devient une note", async () => {
  await app.submit("Le chantier Nacre utilise du bois de hêtre.");
  await app.text("Note déposée.");
  await app.button("Demander plutôt ?");
  await app.text("Le chantier Nacre utilise du bois de hêtre.", { within: ".recent" });
  const items = await app.call("list");
  assert.equal(items.length, 1);
  assert.equal(items[0].kind, "note");
});

it("déposer des fichiers : texte, PDF, courriel et tableau sont lus, le format inconnu est signalé", async () => {
  await app.dialogs([file("Réunion Sillage.md"), pdf, file("Livraison des plans.eml"), file("Devis Nacre.csv"), file("archive.xyz")]);
  await app.click("Déposer un fichier");
  await app.text("Fichiers ignorés : archive.xyz · format ignoré");
  const [asked] = await app.asked();
  assert.equal(asked.cmd, "plugin:dialog|open");
  assert.equal(asked.options.multiple, true);
  await app.settle();
  const items = await app.call("list");
  const byKind = Object.fromEntries(items.map((i) => [i.kind, i]));
  assert.deepEqual(Object.keys(byKind).sort(), ["courriel", "note", "pdf", "tableau", "texte"]);
  for (const item of items) assert.equal(item.status, "ready", `${item.title} : ${item.status} ${item.error}`);
  // L'accueil ne montre que les trois derniers ; le reste s'ouvre à la demande.
  await app.click("Voir les 5 dépôts");
  for (const title of ["Réunion Sillage", "Avenant Atlas", "Livraison des plans", "Devis Nacre"])
    await app.text(title, { within: ".recent" });
  await app.click("Réduire", { within: ".recent" });
  await app.button("Voir les 5 dépôts");
});

it("Ctrl+O ouvre le choix de fichiers ; annuler ne dépose rien", async () => {
  const before = (await app.asked()).length;
  await app.dialogs(null);
  await (await app.field()).click();
  await app.session.keys(Keys.CONTROL + "o");
  await waitUntil(async () => (await app.asked()).length === before + 1, { message: "fenêtre de choix ouverte" });
  assert.equal((await app.asked()).at(-1).options.multiple, true);
  assert.equal((await app.call("list")).length, 5);
});

it("un fichier déjà présent n'est pas dupliqué", async () => {
  await app.dialogs([file("Réunion Sillage.md")]);
  await app.click("Déposer un fichier");
  await app.text("1 déjà présent(s).");
  assert.equal((await app.call("list")).length, 5);
});

it("ouvrir un PDF montre ses pages et son texte", async () => {
  await app.clickElement(await app.find(".deposit-open", "Avenant Atlas"));
  await app.find("h2", "Avenant Atlas");
  await app.text(/Page 1 \/ 2/);
  await waitUntil(() => app.session.execute(`const img = document.querySelector(".page-image img"); return img && img.complete && img.naturalWidth > 100;`), {
    message: "rendu de la page 1",
  });
  await app.click("Suivante");
  await app.text(/Page 2 \/ 2/);
  await app.text("Atlas", { within: ".document" });
  await app.click("Retour");
  await app.field();
});

it("importer un dossier entier", async () => {
  await app.dialogs(path.join(fixtures, "Dossier Markdown"));
  await app.click("Importer un dossier");
  await waitUntil(async () => (await app.call("list")).length === 7, { message: "7 dépôts" });
  const [, asked] = (await app.asked()).slice(-2);
  assert.equal(asked.options.directory, true);
  await app.text("Recette", { within: ".recent" });
  await app.text("Voyage", { within: ".recent" });
});

it("glisser-déposer un fichier depuis le bureau", async () => {
  const dropped = path.join(fs.mkdtempSync(path.join(os.tmpdir(), "ka-drop-")), "Glissé.md");
  fs.writeFileSync(dropped, "# Glissé\n\nCe fichier arrive par glisser-déposer.\n");
  // Le système envoie l'évènement natif de Tauri ; on le rejoue tel quel.
  await app.session.executeAsync(
    `const [paths, done] = arguments;
     const emit = (type, extra) => window.__TAURI_INTERNALS__.invoke("plugin:event|emit", { event: "tauri://drag-" + type, payload: { position: { x: 300, y: 300 }, ...extra } });
     emit("enter", { paths }).then(() => emit("drop", { paths })).then(() => done(true), (e) => done(String(e)));`,
    [dropped],
  );
  await waitUntil(async () => (await app.call("list")).some((i) => i.title.startsWith("Glissé")), { message: "dépôt glissé" });
  await app.text("Glissé", { within: ".recent" });
  assert.equal(await app.count(".drop-target"), 0, "le voile de dépôt disparaît");
});

it("supprimer un dépôt depuis son menu, après confirmation", async () => {
  await app.click("Actions pour Recette", { exact: false });
  await app.click("Supprimer…", { within: "[role=menu]" });
  await app.find("[role=alertdialog] h2", "Supprimer ce dépôt ?");
  // Annuler ne touche à rien.
  await app.click("Annuler", { within: "[role=alertdialog]" });
  assert.ok((await app.call("list")).some((i) => i.title.startsWith("Recette")));
  await app.click("Actions pour Recette", { exact: false });
  await app.click("Supprimer…", { within: "[role=menu]" });
  await app.click("Supprimer", { within: "[role=alertdialog]" });
  await waitUntil(async () => !(await app.call("list")).some((i) => i.title.startsWith("Recette")), { message: "dépôt supprimé" });
  await app.absent(".deposit-open", "Recette");
});
