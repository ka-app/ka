// Création, verrouillage et réouverture d'un coffre, avec mot de passe puis phrase de récupération.
import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import { App, PASSWORD, scenario, waitUntil } from "../lib/app.mjs";

let app;
const it = scenario(test, () => app);
let phrase;

before(async () => {
  app = await App.launch("coffre");
});
after(() => app?.quit());

it("premier lancement : créer le coffre et noter la phrase de récupération", async () => {
  await app.find("h1", "Créer ton coffre");
  await app.text("Première ouverture");
  await app.fill("#secret", PASSWORD);
  await app.click("Créer le coffre");
  await app.find("h1", "Garde ces 12 mots.");
  phrase = (await app.inner(".phrase")).trim();
  assert.equal(phrase.split(/\s+/).length, 12, `phrase : ${phrase}`);
  const open = await app.button("Ouvrir le coffre");
  assert.equal(await open.enabled(), false, "le bouton attend la case cochée");
  await app.clickElement(await app.session.find("label.check input[type=checkbox]"));
  await waitUntil(() => open.enabled(), { message: "bouton actif" });
  await app.clickElement(open);
  await app.field();
  await app.text("Ton coffre est vide");
  await app.text("Tout le coffre");
});

it("verrouiller depuis les réglages puis refuser un mauvais mot de passe", async () => {
  await app.click("Réglages");
  await app.click(/Verrouiller/, { exact: false });
  await app.find("h1", "Ouvrir ton coffre");
  await app.text("Coffre chiffré");
  await app.fill("#secret", "pas le bon mot de passe");
  await app.click("Déverrouiller");
  await app.find("h1", "Ouvrir ton coffre");
  // Le message d'erreur reste sur l'écran d'ouverture, sans ouvrir le coffre.
  await waitUntil(async () => (await app.count("textarea")) === 0 && (await app.button("Déverrouiller")).enabled(), {
    message: "reste verrouillé",
  });
  await app.text(/mot de passe|déchiffr|incorrect|invalide/i);
});

it("rouvrir avec le bon mot de passe garde le contenu", async () => {
  await app.unlock();
  await app.submit("Le code du portail est 4521.");
  await app.text("Le code du portail est 4521.", { within: ".recent" });
  await app.click("Réglages");
  await app.click(/Verrouiller/, { exact: false });
  await app.unlock();
  await app.text("Le code du portail est 4521.", { within: ".recent" });
});

it("mot de passe oublié : la phrase de récupération ouvre le coffre", async () => {
  await app.click("Réglages");
  await app.click(/Verrouiller/, { exact: false });
  await app.find("h1", "Ouvrir ton coffre");
  await app.click("Mot de passe oublié");
  await app.find("label", "Phrase de récupération");
  await app.fill("#secret", phrase);
  await app.click("Déverrouiller");
  await app.field();
  await app.text("Le code du portail est 4521.", { within: ".recent" });
});

it("après un rechargement de l'interface (F5, plantage du moteur web), le coffre se rouvre", async () => {
  // Le cœur garde le coffre ouvert, l'interface a perdu sa session : elle redemande le mot de passe.
  await app.reload();
  await app.find("h1", "Ouvrir ton coffre");
  await app.unlock();
  await app.text("Le code du portail est 4521.", { within: ".recent" });
  // L'ancienne session ne donne plus accès à rien.
  const stale = await app.session.executeAsync(
    `const done = arguments[0];
     window.__TAURI_INTERNALS__.invoke("action", { op: "list", args: { session: "session-perdue" } }).then(() => done("ouvert"), (e) => done(String(e)));`,
  );
  assert.equal(stale, "Cette session est fermée.");
});

it("le coffre survit à un redémarrage complet de l'application", async () => {
  const data = app.data;
  await app.quit();
  app = await App.launch("coffre-relance", { data });
  await app.find("h1", "Ouvrir ton coffre");
  await app.unlock();
  await app.text("Le code du portail est 4521.", { within: ".recent" });
});
