// Lance la vraie application Ka (binaire Tauri) sous tauri-driver et donne des aides de test.
// Chaque lancement a son propre dossier de données : aucun test ne voit le coffre d'un autre.
import { spawn } from "node:child_process";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { Session, Keys } from "./webdriver.mjs";

export const root = path.resolve(import.meta.dirname, "../..");
export const binary =
  process.env.KA_E2E_BINARY ?? path.join(root, "src-tauri/target/debug", process.platform === "win32" ? "ka.exe" : "ka");
export const artifacts = path.join(root, ".build/e2e");
export const PASSWORD = "ka-test-0042";
export { Keys };

const freePort = () =>
  new Promise((resolve, reject) => {
    const server = net.createServer();
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
    server.on("error", reject);
  });

export async function waitUntil(check, { timeout = 30_000, interval = 150, message = "condition" } = {}) {
  const end = Date.now() + timeout;
  let last;
  for (;;) {
    try {
      const value = await check();
      if (value) return value;
    } catch (e) {
      last = e;
    }
    if (Date.now() > end) throw new Error(`Délai dépassé (${timeout} ms) : ${message}${last ? ` · ${last.message}` : ""}`);
    await new Promise((r) => setTimeout(r, interval));
  }
}

// Remplace les fenêtres natives (choix de fichier ou de dossier) par des réponses préparées,
// et retient le jeton de session renvoyé par le cœur pour les appels de préparation.
// `__TAURI_INTERNALS__.invoke` n'est pas modifiable : on s'insère au niveau du transport IPC
// (requêtes fetch vers ipc://localhost/<commande>), sans toucher au code de l'application.
const INSTALL = `
  if (!window.__TAURI_INTERNALS__) return false;
  if (window.__e2e) return true;
  const original = window.fetch.bind(window);
  const state = { dialogs: [], asked: [], session: "", stubs: {}, ops: [] };
  window.__e2e = state;
  const reply = (value, ok = true) =>
    new Response(JSON.stringify(value === undefined ? null : value), {
      headers: { "Tauri-Response": ok ? "ok" : "error", "content-type": "application/json" },
    });
  window.fetch = async (input, init) => {
    const url = typeof input === "string" ? input : input.url;
    const prefix = ["ipc://localhost/", "http://ipc.localhost/"].find((p) => url.startsWith(p));
    if (!prefix) return original(input, init);
    const cmd = decodeURIComponent(url.slice(prefix.length).split("?")[0]);
    let args = null;
    try { args = typeof init?.body === "string" ? JSON.parse(init.body) : null; } catch {}
    if (cmd === "plugin:dialog|open" || cmd === "plugin:dialog|save") {
      state.asked.push({ cmd, options: args && args.options });
      if (!state.dialogs.length) return reply("Fenêtre native inattendue : " + cmd, false);
      return reply(state.dialogs.shift());
    }
    if (cmd === "action" && args) {
      state.ops.push(args.op);
      const stub = state.stubs[args.op];
      if (stub !== undefined) return stub && stub.__error ? reply(stub.__error, false) : reply(stub);
    }
    const response = await original(input, init);
    if (cmd === "action" && args) {
      if (args.op === "lock") state.session = "";
      if (["create", "unlock", "restore", "keychain", "reset_confirm"].includes(args.op) && response.headers.get("Tauri-Response") === "ok") {
        const result = await response.clone().json().catch(() => null);
        if (result && typeof result.session === "string") state.session = result.session;
      }
    }
    return response;
  };
  return true;
`;

// Cherche un élément visible par son texte ou son nom accessible (aria-label, title, label associé).
const FIND = `
  const [selector, wanted, exact, within] = arguments;
  const norm = (s) => (s || "").replace(/\\s+/g, " ").trim();
  const scope = within ? document.querySelector(within) : document;
  if (!scope) return null;
  const visible = (el) => !!(el.offsetWidth || el.offsetHeight || el.getClientRects().length) && getComputedStyle(el).visibility !== "hidden";
  const names = (el) => {
    const out = [norm(el.getAttribute("aria-label")), norm(el.innerText ?? el.textContent), norm(el.getAttribute("title")), norm(el.getAttribute("placeholder"))];
    if (el.id) for (const l of document.querySelectorAll('label[for="' + el.id + '"]')) out.push(norm(l.innerText));
    const label = el.closest("label");
    if (label) out.push(norm(label.innerText));
    return out.filter(Boolean);
  };
  const match = (n) => (wanted instanceof Object ? new RegExp(wanted.source, wanted.flags).test(n) : exact ? n === wanted : n.includes(wanted));
  for (const el of scope.querySelectorAll(selector)) if (visible(el) && names(el).some(match)) return el;
  return null;
`;

// Les libellés des parcours courants, dans les deux langues de l'interface (src/locales/app.ts).
const UI = {
  fr: { create: "Créer ton coffre", createButton: "Créer le coffre", openButton: "Ouvrir le coffre", open: "Ouvrir ton coffre", unlock: "Déverrouiller", field: "Dépose ou demande" },
  en: { create: "Create your vault", createButton: "Create the vault", openButton: "Open the vault", open: "Open your vault", unlock: "Unlock", field: "Drop or ask" },
};

export class App {
  constructor({ name, data }) {
    this.name = name;
    this.data = data;
  }

  /** Démarre tauri-driver puis l'application. `data` : dossier de données (réutilisable pour relancer).
   *  `locale` : langue de l'interface (les scénarios historiques sont écrits en français).
   *  `guide` : laisser le guide d'accueil s'ouvrir sur un coffre vide (fermé d'office sinon). */
  static async launch(name, { data, env = {}, locale = "fr", guide = false } = {}) {
    if (!fs.existsSync(binary)) throw new Error(`Binaire introuvable : ${binary}. Lance d'abord « npm run e2e:build ».`);
    const app = new App({ name, data: data ?? fs.mkdtempSync(path.join(os.tmpdir(), `ka-e2e-${name}-`)) });
    // Profil de machine déjà choisi : l'écran de premier lancement (téléchargement des modèles) ne s'ouvre pas.
    const profile = path.join(app.data, "profil.json");
    if (!fs.existsSync(profile)) fs.writeFileSync(profile, JSON.stringify({ tier: "minimal", updates: false }));
    fs.mkdirSync(artifacts, { recursive: true });
    const port = await freePort();
    const nativePort = await freePort();
    const log = fs.openSync(path.join(artifacts, `${name}-driver.log`), "a");
    app.driver = spawn(process.env.TAURI_DRIVER ?? "tauri-driver", ["--port", String(port), "--native-port", String(nativePort)], {
      env: {
        ...process.env,
        COFFRE_DATA_DIR: app.data,
        COFFRE_OFFLINE: "1",
        // WebKitGTK sans GPU dans la CI.
        WEBKIT_DISABLE_COMPOSITING_MODE: "1",
        WEBKIT_DISABLE_DMABUF_RENDERER: "1",
        ...env,
      },
      stdio: ["ignore", log, log],
    });
    const base = `http://127.0.0.1:${port}`;
    await waitUntil(() => fetch(base + "/status").then((r) => r.ok), { timeout: 20_000, message: "tauri-driver prêt" });
    app.session = await Session.create(base, { "tauri:options": { application: binary } });
    await waitUntil(() => app.session.execute(`return !!document.querySelector("#app > *")`), {
      timeout: 60_000,
      message: "interface chargée",
    });
    await app.setLocale(locale, { guide });
    await app.install();
    return app;
  }

  /** Fixe la langue de l'interface (stockée comme le choix fait dans les Réglages) et recharge si elle change. */
  async setLocale(locale, { guide = false } = {}) {
    const changed = await this.session.execute(
      `const before = document.documentElement.lang;
       try {
         localStorage.setItem("ka-locale", arguments[0]);
         if (arguments[1]) localStorage.removeItem("ka-guide-done"); else localStorage.setItem("ka-guide-done", "1");
       } catch (e) {}
       return before !== arguments[0];`,
      locale,
      guide,
    );
    if (changed) {
      await this.session.refresh();
      await waitUntil(() => this.session.execute(`return !!document.querySelector("#app > *") && document.documentElement.lang === arguments[0]`, locale), {
        message: "interface dans la langue " + locale,
      });
    }
    this.locale = locale;
  }

  async install() {
    await waitUntil(() => this.session.execute(INSTALL), { message: "pont IPC disponible" });
  }

  async quit() {
    try {
      await this.session?.execute(`window.__TAURI_INTERNALS__.invoke("action", {op: "quit", args: {}}).catch(() => {}); return true;`);
    } catch {}
    await this.session?.delete();
    this.driver?.kill();
    await new Promise((r) => setTimeout(r, 300));
  }

  /** Recharge l'interface (le cœur Rust garde son état, comme après un rechargement de la vue). */
  async reload() {
    await this.session.refresh();
    await waitUntil(() => this.session.execute(`return !!document.querySelector("#app > *")`), { message: "interface rechargée" });
    await this.install();
  }

  async shot(label) {
    try {
      const file = path.join(artifacts, `${this.name}-${label.replace(/[^\w-]+/g, "_")}.png`);
      fs.writeFileSync(file, await this.session.screenshot());
      return file;
    } catch {
      return null;
    }
  }

  // ---- Recherche d'éléments ----

  find(selector, text, { exact = false, within, timeout = 20_000 } = {}) {
    const wanted = text instanceof RegExp ? { source: text.source, flags: text.flags } : text;
    return waitUntil(() => this.session.execute(FIND, selector, wanted, exact, within ?? null), {
      timeout,
      message: `${selector} « ${text} »`,
    });
  }

  async absent(selector, text, { within, timeout = 10_000 } = {}) {
    const wanted = text instanceof RegExp ? { source: text.source, flags: text.flags } : text;
    await waitUntil(async () => !(await this.session.execute(FIND, selector, wanted, false, within ?? null)), {
      timeout,
      message: `disparition de ${selector} « ${text} »`,
    });
  }

  button(name, options = {}) {
    return this.find("button, [role=button], [role=menuitem], summary", name, { exact: true, ...options });
  }

  async click(name, options = {}) {
    const el = await this.button(name, options);
    await this.clickElement(el);
    return el;
  }

  /** Clic réel WebDriver ; attend la fin d'un voile d'animation puis repli événements pointeur (Reka UI). */
  async clickElement(el) {
    try {
      await el.click();
    } catch (e) {
      if (!/intercepted|not interactable/i.test(e.message)) throw e;
      await new Promise((r) => setTimeout(r, 350));
      try {
        await el.click();
      } catch (e2) {
        if (!/intercepted|not interactable/i.test(e2.message)) throw e2;
        await this.session.execute(
          `const el = arguments[0];
           el.scrollIntoView({block: "center"});
           const p = { bubbles: true, cancelable: true, button: 0, pointerType: "mouse", isPrimary: true };
           el.dispatchEvent(new PointerEvent("pointerdown", p));
           el.dispatchEvent(new MouseEvent("mousedown", p));
           el.dispatchEvent(new PointerEvent("pointerup", p));
           el.dispatchEvent(new MouseEvent("mouseup", p));
           el.dispatchEvent(new MouseEvent("click", p));`,
          el,
        );
      }
    }
  }

  async fill(selector, value) {
    const el = await waitUntil(() => this.session.find(selector), { message: selector });
    await el.clear();
    await this.session.execute(
      `const el = arguments[0];
       if (el.value) {
         const proto = el.tagName === "TEXTAREA" ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
         Object.getOwnPropertyDescriptor(proto, "value").set.call(el, "");
         el.dispatchEvent(new Event("input", { bubbles: true }));
       }`,
      el,
    );
    if (value) await el.type(value);
    return el;
  }

  /** Attend un texte n'importe où dans la page (ou dans `within`). */
  async text(wanted, { within = "body", timeout = 20_000 } = {}) {
    return waitUntil(
      async () => {
        const content = await this.session.execute(`const el = document.querySelector(arguments[0]); return el ? el.innerText : "";`, within);
        return (wanted instanceof RegExp ? wanted.test(content) : content.includes(wanted)) && content;
      },
      { timeout, message: `texte « ${wanted} » dans ${within}` },
    );
  }

  inner(selector) {
    return this.session.execute(`const el = document.querySelector(arguments[0]); return el ? el.innerText : null;`, selector);
  }

  count(selector) {
    return this.session.execute(`return document.querySelectorAll(arguments[0]).length;`, selector);
  }

  // ---- Pont avec le cœur ----

  /** Réponses à donner aux prochaines fenêtres natives (chemins, ou null pour « Annuler »). */
  dialogs(...answers) {
    return this.session.execute(`window.__e2e.dialogs.push(...arguments[0]); return true;`, answers);
  }

  asked() {
    return this.session.execute(`return window.__e2e.asked;`);
  }

  /** Remplace la réponse d'une opération du cœur (pour les écrans qui exigent les modèles). */
  stub(op, value) {
    return this.session.execute(`if (arguments[1] === null) delete window.__e2e.stubs[arguments[0]]; else window.__e2e.stubs[arguments[0]] = arguments[1]; return true;`, op, value);
  }

  /** Appel direct au cœur Rust avec la session ouverte, pour préparer un état. */
  async call(op, args = {}) {
    const out = await this.session.executeAsync(
      `const [op, args, done] = arguments;
       window.__TAURI_INTERNALS__.invoke("action", { op, args: { session: window.__e2e.session, ...args } })
         .then((value) => done({ value }), (error) => done({ error: String(error) }));`,
      op,
      args,
    );
    if (out.error !== undefined) throw new Error(`${op} : ${out.error}`);
    return out.value;
  }

  /** Attend que la file d'indexation soit vide (les dépôts passent en « ready » ou « error »). */
  async settle(timeout = 60_000) {
    await waitUntil(
      async () => {
        const items = await this.call("list");
        return items.every((i) => i.status !== "pending");
      },
      { timeout, interval: 400, message: "indexation terminée" },
    );
  }

  // ---- Parcours courants ----

  async submitEntry() {
    const slider = await waitUntil(() => this.session.find(".vault-slider[role=slider]"), {
      message: "slider de déverrouillage",
    });
    await this.session.execute(
      `arguments[0].dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true })); return true;`,
      slider,
    );
  }

  async entryReady() {
    return this.session.execute(
      `const s = document.querySelector(".vault-slider[role=slider]"); return !!s && s.getAttribute("aria-disabled") !== "true";`,
    );
  }

  async pickSelect(ariaLabel, optionText, { within } = {}) {
    const trigger = await this.find("button.fluid-select-trigger", ariaLabel, { exact: true, within });
    await this.clickElement(trigger);
    try {
      await waitUntil(() => this.session.execute(`return !!document.querySelector(".fluid-select-menu")`), {
        timeout: 2_000,
        message: "menu ouvert",
      });
    } catch {
      await this.session.execute(
        `arguments[0].focus(); arguments[0].dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true })); return true;`,
        trigger,
      );
    }
    const item = await this.find(".fluid-select-menu [role=menuitem]", optionText, { exact: false });
    await this.clickElement(item);
  }

  async createVault(password = PASSWORD) {
    const ui = UI[this.locale ?? "fr"];
    await this.find("h1", ui.create);
    await this.fill("#secret", password);
    await this.submitEntry();
    const phrase = await waitUntil(() => this.inner(".phrase"), { message: "phrase de récupération" });
    await this.clickElement(await waitUntil(() => this.session.find("label.check input[type=checkbox]")));
    await this.click(ui.openButton);
    await this.field();
    return phrase.trim();
  }

  async unlock(password = PASSWORD) {
    const ui = UI[this.locale ?? "fr"];
    await this.find("h1", ui.open);
    await this.fill("#secret", password);
    await this.submitEntry();
    return this.field();
  }

  async field() {
    const el = await this.find("textarea", UI[this.locale ?? "fr"].field, { exact: true, timeout: 30_000 });
    await waitUntil(() => this.session.execute(`return !document.querySelector(".entry-stage")`), {
      timeout: 10_000,
      message: "transition d'ouverture terminée",
    });
    return el;
  }

  /** Écrit dans la barre du bas puis valide avec Entrée. */
  async submit(value) {
    const field = await this.field();
    await field.clear();
    await field.type(value + Keys.ENTER);
  }
}

/** Un scénario `node:test` qui capture l'écran en cas d'échec. */
export function scenario(test, getApp) {
  return (name, fn) =>
    test(name, async (t) => {
      try {
        await fn(t);
      } catch (e) {
        const file = await getApp()?.shot(name);
        if (file) e.message += `\nCapture : ${path.relative(root, file)}`;
        throw e;
      }
    });
}
