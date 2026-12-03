// node --experimental-strip-types tools/entity.test.mjs
import assert from "node:assert/strict";
import { byMonth, highlight, overview, splitRelations } from "../src/entity.ts";

const moment = (date, type, text = "") => ({ date, type, text, label: "", sort: Number(date.replaceAll("-", "")), source: { item: "i", cid: 1, title: "t", kind: "note" } });
// Chronologie : par mois, dans l'ordre, une date lue passe avant un dépôt du même jour.
const groups = byMonth([moment("2026-01-12", "dépôt"), moment("2025-12-05", "date"), moment("2026-01-12", "date"), moment("2026-01-03", "date")]);
assert.deepEqual(groups.map((g) => g.key), ["2025-12", "2026-01"]);
assert.equal(groups[0].month, "Décembre 2025");
assert.deepEqual(groups[1].moments.map((m) => m.date + m.type), ["2026-01-03date", "2026-01-12date", "2026-01-12dépôt"]);

// Passage mis en avant : le nom est trouvé malgré les accents et la casse.
const parts = highlight("Réunion avec Hélène Roy et HELENE ROY.", ["Helene Roy"]);
assert.deepEqual(parts.filter((p) => p.hit).map((p) => p.text), ["Hélène Roy", "HELENE ROY"]);
assert.equal(parts.map((p) => p.text).join(""), "Réunion avec Hélène Roy et HELENE ROY.");
assert.deepEqual(highlight("Rien ici.", ["Karim"]), [{ text: "Rien ici.", hit: false }]);
assert.deepEqual(highlight("A", ["A"]), [{ text: "A", hit: false }], "un nom d'une lettre n'est pas surligné");

// Relations écrites d'un côté, co-citations de l'autre, les plus fréquentes d'abord.
const rel = (kind, count) => ({ source: "a", target: "b" + count, kind, status: "", count, proofs: [], other: { id: "b", label: "B", kind: "PER", rank: 0 } });
const { written, together } = splitRelations([rel("together", 1), rel("works", 2), rel("together", 5)]);
assert.equal(written.length, 1);
assert.deepEqual(together.map((r) => r.count), [5, 1]);

// Résumé d'en-tête.
const page = { documents: [{}, {}], relations: [rel("works", 1), rel("together", 3)], timeline: [moment("2025-12-05", "date"), moment("2026-03-01", "dépôt")] };
assert.equal(overview(page), "2 dépôts · 1 relation · de décembre 2025 à mars 2026");
assert.equal(overview({ documents: [{}], relations: [], timeline: [] }), "1 dépôt");
console.log("entity : ok");
