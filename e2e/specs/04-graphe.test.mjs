// Graphe : la carte se dessine, un nœud se cherche, un lien proposé se confirme ou se rejette,
// chaque lien ouvre sa preuve, et un Espace isolé reste hors de la carte de « Tout le coffre ».
// Sans modèle d'entités, les dates, montants, rôles et projets sont repérés par règles ; la personne est
// classée à la main comme le ferait l'utilisateur depuis le document.
import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import path from "node:path";
import { App, root, scenario, waitUntil } from "../lib/app.mjs";

let app;
const it = scenario(test, () => app);
const NOTE = "Marine Aubry, qui est Service Line Manager, signe le 5 décembre un budget de 900 euros pour Atlas.";
const relation = (text) => app.find(".graph-relation .relation-label", text, { exact: true });
// Les dates, montants et contacts sont masqués par défaut sur la grande carte : un clic sur la légende les montre.
const showAmounts = async () => {
  const toggle = await app.find(".legend button", "Montant");
  if ((await app.session.execute(`return arguments[0].getAttribute("aria-pressed")`, toggle)) !== "true") await app.clickElement(toggle);
};
const edge = async (source, kind, target) =>
  (await app.call("graph")).edges.find((e) => e.source === source && e.kind === kind && e.target === target);

before(async () => {
  app = await App.launch("graphe");
  await app.createVault();
  await app.call("import", { paths: [path.join(root, "e2e/fixtures/Réunion Sillage.md")] });
  const note = await app.call("note", { text: NOTE });
  await app.call("document_tag", { id: note, name: "Marine Aubry", label: "PER" });
  const secret = await app.call("space_create", { name: "Privé", isolated: true });
  await app.call("note", { text: "Le projet Orque coûte 4200 euros.", space: secret });
  await app.settle();
  await app.reload();
  await app.unlock();
});
after(() => app?.quit());

it("la carte se dessine avec ses nœuds et ses relations", async () => {
  await app.click("Liens");
  await app.find("h1", "Graphe");
  const caption = await app.text(/\d+ nœuds · \d+ relations/, { within: ".map-caption" });
  const [, nodes, links] = /(\d+) nœuds · (\d+) relations/.exec(caption).map(Number);
  assert.ok(nodes >= 3 && links >= 3, caption);
  // Les montants sont masqués par défaut ; la légende les remet sur la carte.
  assert.doesNotMatch(await app.inner(".graph-inspector"), /900 euros/);
  await showAmounts();
  await app.text("900 euros", { within: ".graph-inspector" });
  // La carte est un SVG (un point par nœud relié) ou, selon la version, un canevas : on vérifie le dessin.
  const drawn = await waitUntil(
    () =>
      app.session.execute(`
        const svg = document.querySelector(".graph-canvas svg");
        if (svg && svg.getBoundingClientRect().width > 200 && svg.querySelectorAll("circle").length >= 5) return "svg";
        const canvas = document.querySelector(".graph-canvas canvas");
        return canvas && canvas.width > 200 && canvas.height > 100 ? "canvas" : false;`),
    { message: "carte dessinée" },
  );
  if (drawn === "svg") await app.text("Marine Aubry", { within: ".graph-canvas" });
  // L'Espace isolé ne fuit pas dans la carte de tout le coffre.
  const all = await app.inner(".graph-inspector");
  assert.doesNotMatch(all, /Orque|4200/);
});

it("chercher un nœud, confirmer le lien proposé et ouvrir sa preuve", async () => {
  await app.fill("input[aria-label='Chercher un nœud']", "Marine");
  await app.clickElement(await app.find(".node-result", "Marine Aubry"));
  await app.find(".node-title", "Marine Aubry");
  await app.text("Personne", { within: ".node-type" });
  const holds = await relation("Marine Aubry a pour rôle Service Line Manager");
  const card = await app.session.execute(`return arguments[0].closest(".graph-relation")`, holds);
  assert.match(await card.text(), /proposé/);
  await app.click("Confirmer", { within: ".graph-relation .link-actions" });
  await waitUntil(async () => (await edge("PER:marine aubry", "holds", "ROLE:service line manager"))?.status === "confirmé", {
    message: "lien confirmé enregistré",
  });
  await app.text("confirmé", { within: ".graph-relation .link-actions" });
  // La preuve du lien rouvre le passage du document.
  await app.click(/^1 occurrence$/, { exact: false, within: ".graph-relation" });
  await app.click(/^Marine Aubry, qui est Service Line Manager/, { exact: false, within: ".graph-proof" });
  await app.text("Service Line Manager", { within: "main.reading" });
  await app.click("Retour");
  await app.find("h1", "Graphe");
});

it("ajouter un lien à la main puis le supprimer ; rejeter un lien le retire", async () => {
  await app.fill("input[aria-label='Chercher un nœud']", "Sillage");
  await app.clickElement(await app.find(".node-result", "Sillage"));
  await app.find(".node-title", "Sillage");
  await app.fill("input[aria-label='Nature du lien']", "est piloté par");
  await app.session.execute(
    `const s = document.querySelector("select[aria-label='Vers']"); s.value = arguments[0]; s.dispatchEvent(new Event("change", { bubbles: true }));`,
    "PER:marine aubry",
  );
  await app.click("Ajouter", { within: ".link-form" });
  await relation("Sillage est piloté par Marine Aubry");
  assert.equal((await edge("PROJECT:sillage", "est piloté par", "PER:marine aubry"))?.status, "ajouté");
  await app.text("ajouté par toi", { within: ".graph-inspector" });
  await app.click("Supprimer", { within: ".link-actions" });
  await app.absent(".graph-relation .relation-label", "Sillage est piloté par Marine Aubry");
  assert.equal(await edge("PROJECT:sillage", "est piloté par", "PER:marine aubry"), undefined);
  // Rejeter un lien lu dans un texte le retire de la carte, et le choix survit au rechargement.
  await app.click("← Tous les nœuds");
  await app.clickElement(await app.find(".node-result", "Marine Aubry"));
  await relation("Marine Aubry a pour rôle Service Line Manager");
  await app.click("Rejeter", { within: ".graph-relation .link-actions" });
  await app.absent(".graph-relation .relation-label", "Marine Aubry a pour rôle Service Line Manager");
  assert.equal(await edge("PER:marine aubry", "holds", "ROLE:service line manager"), undefined);
  await app.click("Accueil");
  await app.click("Liens");
  await showAmounts();
  await app.fill("input[aria-label='Chercher un nœud']", "Marine");
  await app.clickElement(await app.find(".node-result", "Marine Aubry"));
  await relation("Marine Aubry cité avec 900 euros");
  assert.doesNotMatch(await app.inner(".graph-inspector"), /a pour rôle/);
});

it("onglets Ontologie et Faits sourcés", async () => {
  await app.click("Ontologie", { within: "nav[aria-label='Vue des connexions']" });
  await app.find("h2, h1", "Ontologie du coffre");
  await app.click("Faits sourcés", { within: "nav[aria-label='Vue des connexions']" });
  await waitUntil(async () => !(await app.inner("main"))?.includes("Lecture des connexions…"), { message: "faits chargés" });
  await app.click("Graphe", { within: "nav[aria-label='Vue des connexions']" });
  await app.find(".graph-canvas", /nœuds/);
});

it("dans l'Espace isolé, la carte ne montre que ses propres nœuds", async () => {
  await app.click("Privé, isolé", { exact: false });
  await app.find("h1", "Graphe");
  await showAmounts();
  await app.text("4200 euros", { within: ".graph-inspector" });
  const inside = await app.inner(".graph-inspector");
  assert.doesNotMatch(inside, /Marine Aubry|Sillage/);
});
