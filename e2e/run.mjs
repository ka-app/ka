// Lance les scénarios de bout en bout l'un après l'autre (une seule fenêtre à la fois).
// Usage : node e2e/run.mjs [motif]   ex. node e2e/run.mjs graphe
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { binary, root, artifacts } from "./lib/app.mjs";

if (!fs.existsSync(binary)) {
  console.error(`Binaire absent : ${binary}\nConstruire d'abord : npm run e2e:build`);
  process.exit(1);
}
const worker = path.join(path.dirname(binary), "resources/ka-worker/ka-worker");
if (!fs.existsSync(worker)) console.warn(`Attention : worker absent (${worker}). Les PDF resteront en erreur. Voir e2e/setup-worker.sh.`);

fs.rmSync(artifacts, { recursive: true, force: true });
fs.mkdirSync(artifacts, { recursive: true });
const filter = process.argv[2];
const specs = fs
  .readdirSync(path.join(root, "e2e/specs"))
  .filter((f) => f.endsWith(".test.mjs") && (!filter || f.includes(filter)))
  .sort()
  .map((f) => path.join("e2e/specs", f));
if (!specs.length) {
  console.error("Aucun scénario ne correspond.");
  process.exit(1);
}
const reporter = process.env.CI ? ["--test-reporter=spec", "--test-reporter-destination=stdout", "--test-reporter=junit", `--test-reporter-destination=${path.join(artifacts, "junit.xml")}`] : [];
const run = spawnSync(process.execPath, ["--test", "--test-concurrency=1", "--test-timeout=300000", ...reporter, ...specs], {
  cwd: root,
  stdio: "inherit",
});
process.exit(run.status ?? 1);
