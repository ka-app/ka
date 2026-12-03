// Sortir ses données : export d'un dépôt en clair, sauvegarde chiffrée, export complet, restauration.
import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { App, PASSWORD, root, scenario, waitUntil } from "../lib/app.mjs";

const markdown = path.join(root, "e2e/fixtures/Réunion Sillage.md");
const pdf = path.join(root, "tools/fixtures/Avenant Atlas.pdf");
const NOTE = "Le code du portail est 4521.";
let app, out, vaultDir, backup;
const it = scenario(test, () => app);
const settings = async () => {
  await app.click("Réglages");
  await app.find(".settings", /Sauvegarder le coffre/);
};
const closeSettings = () => app.click("Fermer", { within: ".settings" });

before(async () => {
  out = fs.mkdtempSync(path.join(os.tmpdir(), "ka-e2e-sortie-"));
  app = await App.launch("export");
  await app.createVault();
  await app.call("import", { paths: [markdown, pdf] });
  await app.call("note", { text: NOTE });
  await app.settle();
  vaultDir = (await app.call("inspect")).path;
  await app.reload();
  await app.unlock();
});
after(async () => {
  await app?.quit();
  fs.rmSync(out, { recursive: true, force: true });
});

it("exporter un dépôt en clair depuis son menu", async () => {
  const target = path.join(out, "Réunion exportée.md");
  await app.dialogs(target);
  await app.click("Actions pour Réunion Sillage", { exact: false });
  await app.click("Exporter en clair", { within: "[role=menu]" });
  await waitUntil(() => fs.existsSync(target), { message: "fichier exporté" });
  assert.deepEqual(fs.readFileSync(target), fs.readFileSync(markdown), "octet pour octet");
  const [asked] = await app.asked();
  assert.equal(asked.cmd, "plugin:dialog|save");
  assert.equal(asked.options.defaultPath, "Réunion Sillage.md");
});

it("une note s'exporte en Markdown sous son titre", async () => {
  const target = path.join(out, "note.md");
  await app.dialogs(target);
  await app.click(`Actions pour ${NOTE}`, { exact: false });
  await app.click("Exporter en clair", { within: "[role=menu]" });
  await waitUntil(() => fs.existsSync(target), { message: "note exportée" });
  assert.match(fs.readFileSync(target, "utf8"), /4521/);
  assert.equal((await app.asked()).at(-1).options.defaultPath, `${NOTE}.md`);
});

it("l'export en clair refuse d'écrire dans le dossier chiffré", async () => {
  const inside = path.join(vaultDir, "fuite.md");
  await app.dialogs(inside);
  await app.click("Actions pour Réunion Sillage", { exact: false });
  await app.click("Exporter en clair", { within: "[role=menu]" });
  await app.text("Choisis un emplacement hors du coffre pour l’export en clair.");
  assert.equal(fs.existsSync(inside), false);
});

it("sauvegarder le coffre : copie chiffrée et vérifiée", async () => {
  await settings();
  await app.dialogs(out);
  await app.click(/^Sauvegarder le coffre/, { exact: false, within: ".settings" });
  const text = await app.text(/Sauvegarde vérifiée dans .+/, { within: ".settings" });
  backup = /Sauvegarde vérifiée dans (.+)/.exec(text)[1].split("\n")[0].trim();
  assert.ok(fs.existsSync(path.join(backup, "coffre.json")), backup);
  assert.ok(fs.existsSync(path.join(backup, "vault.db")));
  const blobs = fs.readdirSync(path.join(backup, "blobs"));
  assert.equal(blobs.length, 2, "un blob par fichier déposé");
  // Rien n'est lisible en clair dans la sauvegarde.
  for (const name of ["vault.db", ...blobs.map((b) => path.join("blobs", b))]) {
    const bytes = fs.readFileSync(path.join(backup, name));
    assert.equal(bytes.includes("jeudi 14 mars"), false, name);
    assert.equal(bytes.includes("4521"), false, name);
    assert.equal(bytes.subarray(0, 15).toString(), bytes.subarray(0, 15).toString().replace("SQLite format", "x"), `${name} n'est pas une base SQLite en clair`);
  }
});

it("exporter tout le coffre en clair", async () => {
  await app.dialogs(out);
  await app.click(/^Exporter en clair/, { exact: false, within: ".settings" });
  const text = await app.text(/Export en clair dans .+/, { within: ".settings" });
  const folder = /Export en clair dans (.+)/.exec(text)[1].split("\n")[0].trim();
  const files = fs.readdirSync(folder);
  assert.equal(files.length, 3, files.join(", "));
  const find = (suffix) => path.join(folder, files.find((f) => f.endsWith(suffix)));
  assert.deepEqual(fs.readFileSync(find("-Réunion Sillage.md")), fs.readFileSync(markdown));
  assert.deepEqual(fs.readFileSync(find("-Avenant Atlas.pdf")), fs.readFileSync(pdf));
  assert.match(fs.readFileSync(find("-note.md"), "utf8"), /4521/);
  await closeSettings();
});

it("restaurer la sauvegarde dans un nouveau dossier", async () => {
  assert.ok(backup, "la sauvegarde précédente existe");
  await settings();
  await app.click(/Verrouiller/, { exact: false });
  await app.find("h1", "Ouvrir ton coffre");
  const parent = fs.mkdtempSync(path.join(out, "restauration-"));
  await app.dialogs(backup, parent);
  await app.click("Restaurer une sauvegarde");
  await app.find("h1", "Restaurer le coffre");
  await app.fill("#secret", PASSWORD);
  await app.click("Restaurer");
  await app.field();
  const restored = (await app.call("inspect")).path;
  assert.ok(restored.startsWith(parent), restored);
  assert.notEqual(restored, vaultDir);
  const items = await app.call("list");
  assert.equal(items.length, 3);
  await app.text(NOTE, { within: ".recent" });
  // La sauvegarde d'origine reste intacte et ne s'ouvre jamais en place.
  assert.ok(fs.existsSync(path.join(backup, "coffre.json")));
});
