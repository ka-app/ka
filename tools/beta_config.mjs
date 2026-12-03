// Configuration Tauri de la bêta, écrite à côté du build. Chaque bloc ne s'active que si son secret existe :
// sans secrets, on obtient un installeur non signé, sans canal de mise à jour.
import { writeFileSync, mkdirSync } from "node:fs";

const env = (k) => (process.env[k] ?? "").trim();
const config = { bundle: {} };
if (process.platform === "darwin") {
  // Signature ad hoc par défaut : obligatoire pour lancer un binaire arm64, sans identité Apple.
  config.bundle.macOS = { signingIdentity: env("APPLE_SIGNING_IDENTITY") || "-" };
  // Sans la cible « app », Tauri efface Coffre.app après le DMG : on la garde pour les mesures et l'updater.
  config.bundle.targets = ["app", "dmg"];
}
if (env("TAURI_SIGNING_PRIVATE_KEY") && env("COFFRE_UPDATE_PUBKEY") && env("COFFRE_UPDATE_URL")) {
  config.bundle.createUpdaterArtifacts = true;
  config.plugins = { updater: { pubkey: env("COFFRE_UPDATE_PUBKEY"), endpoints: [env("COFFRE_UPDATE_URL")] } };
}
if (process.platform === "win32" && env("WINDOWS_SIGN_COMMAND")) {
  // Exemple : Azure Trusted Signing ou certificat sur jeton matériel, voir docs/Packaging-beta.md.
  config.bundle.windows = { signCommand: env("WINDOWS_SIGN_COMMAND") };
}
mkdirSync(".build", { recursive: true });
writeFileSync(".build/beta.json", JSON.stringify(config, null, 2));
console.log(JSON.stringify(config, (k, v) => (k === "pubkey" ? "<clé publique>" : v), 2));
