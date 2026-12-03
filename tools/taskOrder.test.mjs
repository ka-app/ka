// node --experimental-strip-types tools/taskOrder.test.mjs
import assert from "node:assert/strict";
import { horizon, sortReminders, sortTodos } from "../src/taskOrder.ts";

const today = "2026-11-30";
assert.deepEqual(["2026-11-01", "2026-11-30T23:00", "2026-12-01", "2026-12-07T08:00", "2026-12-08"].map((d) => horizon(d, today)), [0, 0, 1, 1, 2]);

const item = (name, due, priority = "") => ({ name, due, priority });
const names = (list) => list.map((t) => t.name);
// Ce qui presse reste en haut, même face à un urgent plus lointain ; l'importance départage dans un groupe.
assert.deepEqual(
  names(sortReminders([
    item("loin urgent", "2027-01-15", "urgent"),
    item("semaine sans", "2026-12-02"),
    item("semaine urgent", "2026-12-06", "urgent"),
    item("retard faible", "2026-11-28", "low"),
    item("jour élevé", "2026-11-30", "high"),
    item("semaine élevé tard", "2026-12-05", "high"),
    item("semaine élevé tôt", "2026-12-03", "high"),
    item("loin sans", "2026-12-20"),
  ], today)),
  ["jour élevé", "retard faible", "semaine urgent", "semaine élevé tôt", "semaine élevé tard", "semaine sans", "loin urgent", "loin sans"],
);
assert.deepEqual(names(sortTodos([item("a", ""), item("b", "", "low"), item("c", "", "urgent"), item("d", ""), item("e", "", "high")])), ["c", "e", "a", "d", "b"]);
// Marquer « Faible » ne fait jamais passer devant une tâche sans importance.
assert.deepEqual(names(sortReminders([item("faible", "2026-12-04", "low"), item("sans", "2026-12-05")], today)), ["sans", "faible"]);
console.log("ordre des tâches : tous les cas passent");
