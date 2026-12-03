// node --experimental-strip-types tools/forceGraph.test.mjs
import assert from "node:assert/strict";
import { between, centerOn, countKinds, fitView, hit, labelled, neighbourhood, radiusOf, toWorld, zoomAt } from "../src/forceGraph.ts";

// Taille : un nœud important grossit, sans dépasser le maximum ; un dépôt reste petit.
assert.equal(radiusOf("DOC", 1, 50), 3.5);
assert.ok(radiusOf("PER", 1) > radiusOf("PER", 0.1));
assert.ok(radiusOf("PER", 5) <= 13.5 + 1e-9);
assert.ok(radiusOf("PER", 0, 25) > radiusOf("PER", 0, 1), "le degré compte quand le rang manque");

// Cadrage : tous les points tiennent dans la zone, au centre.
const pts = [{ x: -100, y: -50 }, { x: 100, y: 50 }];
const v = fitView(pts, 800, 600, 40);
for (const p of pts) {
  const sx = p.x * v.k + v.x, sy = p.y * v.k + v.y;
  assert.ok(sx >= 39 && sx <= 761 && sy >= 39 && sy <= 561, `${sx},${sy}`);
}
assert.deepEqual(fitView([], 800, 600), { k: 1, x: 400, y: 300 });
assert.ok(fitView([{ x: 0, y: 0 }], 800, 600).k <= 2, "un point seul ne zoome pas à l'infini");

// Zoom autour du curseur : le point visé reste sous le curseur.
const before = { k: 1, x: 100, y: 50 };
const after = zoomAt(before, 300, 200, 2);
const a = toWorld(before, 300, 200), b = toWorld(after, 300, 200);
assert.ok(Math.abs(a.x - b.x) < 1e-9 && Math.abs(a.y - b.y) < 1e-9);
assert.equal(zoomAt(before, 0, 0, 1000).k, 6);
assert.equal(zoomAt(before, 0, 0, 0.0001).k, 0.05);

// Point visé : le plus proche dans le rayon, avec une marge qui suit le zoom.
const placed = [
  { id: "a", x: 0, y: 0, r: 5, rank: 0.2 },
  { id: "b", x: 12, y: 0, r: 5, rank: 0.9 },
];
const flat = { k: 1, x: 0, y: 0 };
assert.equal(hit(placed, flat, 1, 0)?.id, "a");
assert.equal(hit(placed, flat, 10, 0)?.id, "b");
assert.equal(hit(placed, flat, 40, 40), undefined);

// Noms : de loin, les plus importants seulement ; de près, tous ; le point choisi toujours.
const many = Array.from({ length: 300 }, (_, i) => ({ id: "n" + i, x: i, y: 0, r: 5, rank: i / 300 }));
const far = labelled(many, 0.3, new Set(["n0"]));
assert.ok(far.size < 30 && far.has("n299") && far.has("n0") && !far.has("n1"));
assert.equal(labelled(many, 2).size, 300);
assert.ok(labelled(many, 0.6).size > far.size);

// Caméra : départ et arrivée exacts, échelle intermédiaire entre les deux.
const from = { k: 0.5, x: 0, y: 0 }, to = { k: 2, x: 100, y: -40 };
assert.deepEqual(between(from, to, 0), from);
const end = between(from, to, 1);
assert.ok(Math.abs(end.k - 2) < 1e-9 && Math.abs(end.x - 100) < 1e-9);
const mid = between(from, to, 0.5);
assert.ok(mid.k > 0.5 && mid.k < 2);
const centred = centerOn({ k: 0.3, x: 0, y: 0 }, { x: 10, y: 20 }, 800, 600);
assert.equal(centred.k, 0.8);
assert.equal(10 * centred.k + centred.x, 400);

// Voisinage et légende.
const near = neighbourhood([{ source: "a", target: "b" }, { source: "b", target: "c" }]);
assert.deepEqual([...near.get("b")].sort(), ["a", "c"]);
assert.deepEqual(countKinds([{ kind: "PER" }, { kind: "ORG" }, { kind: "PER" }]), [["PER", 2], ["ORG", 1]]);
console.log("forceGraph : ok");

// Étiquettes : la plus importante passe, celle qui la chevauche cède, une étiquette éloignée reste.
import { declutter } from "../src/forceGraph.ts";
const kept = declutter([
  { id: "a", x: 0, y: 0, w: 60, h: 15 },
  { id: "b", x: 30, y: 5, w: 60, h: 15 },
  { id: "c", x: 200, y: 0, w: 60, h: 15 },
  { id: "d", x: 61, y: 0, w: 20, h: 15 },
]);
assert.deepEqual([...kept].sort(), ["a", "c", "d"]);
console.log("étiquettes : ok");
