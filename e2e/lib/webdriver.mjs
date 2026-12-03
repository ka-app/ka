// Client WebDriver W3C minimal : juste ce que les tests de bout en bout utilisent.
// Pas de dépendance npm : fetch suffit pour parler à tauri-driver.

const ELEMENT = "element-6066-11e4-a52e-4f735466cecf";

export class WebDriverError extends Error {
  constructor(status, body) {
    super(`${body?.value?.error ?? status} : ${body?.value?.message ?? JSON.stringify(body)}`);
    this.code = body?.value?.error;
  }
}

export class Session {
  constructor(base, id) {
    this.base = base;
    this.id = id;
  }

  static async create(base, capabilities, timeout = 60_000) {
    const body = await request(base, "POST", "/session", { capabilities: { alwaysMatch: capabilities } }, timeout);
    return new Session(base, body.value.sessionId);
  }

  cmd(method, path, payload) {
    return request(this.base, method, `/session/${this.id}${path}`, payload).then((b) => b.value);
  }

  delete() {
    return request(this.base, "DELETE", `/session/${this.id}`).catch(() => {});
  }

  /** Exécute du JavaScript dans la page. Les éléments renvoyés deviennent des `Element`. */
  async execute(script, ...args) {
    const value = await this.cmd("POST", "/execute/sync", { script, args: args.map(wire) });
    return revive(this, value);
  }

  /** Script asynchrone : le dernier argument reçu est le rappel `done`. */
  async executeAsync(script, ...args) {
    const value = await this.cmd("POST", "/execute/async", { script, args: args.map(wire) });
    return revive(this, value);
  }

  async find(css) {
    try {
      return new Element(this, (await this.cmd("POST", "/element", { using: "css selector", value: css }))[ELEMENT]);
    } catch (e) {
      if (e.code === "no such element") return null;
      throw e;
    }
  }

  async findAll(css) {
    const list = await this.cmd("POST", "/elements", { using: "css selector", value: css });
    return list.map((r) => new Element(this, r[ELEMENT]));
  }

  async keys(text) {
    // Actions clavier globales (ex. Échap, Ctrl+K) envoyées à l'élément actif.
    const actions = [];
    for (const ch of text) actions.push({ type: "keyDown", value: ch });
    for (const ch of [...text].reverse()) actions.push({ type: "keyUp", value: ch });
    await this.cmd("POST", "/actions", { actions: [{ type: "key", id: "clavier", actions }] });
    await this.cmd("DELETE", "/actions");
  }

  async screenshot() {
    return Buffer.from(await this.cmd("GET", "/screenshot"), "base64");
  }

  async title() {
    return this.cmd("GET", "/title");
  }

  async refresh() {
    return this.cmd("POST", "/refresh", {});
  }
}

export class Element {
  constructor(session, id) {
    this.session = session;
    this.id = id;
  }
  cmd(method, path, payload) {
    return this.session.cmd(method, `/element/${this.id}${path}`, payload);
  }
  click() {
    return this.cmd("POST", "/click", {});
  }
  clear() {
    return this.cmd("POST", "/clear", {});
  }
  type(text) {
    return this.cmd("POST", "/value", { text });
  }
  text() {
    return this.cmd("GET", "/text");
  }
  enabled() {
    return this.cmd("GET", "/enabled");
  }
  property(name) {
    return this.cmd("GET", `/property/${name}`);
  }
}

export const Keys = { ENTER: "", ESCAPE: "", CONTROL: "", TAB: "" };

function wire(arg) {
  return arg instanceof Element ? { [ELEMENT]: arg.id } : arg;
}

function revive(session, value) {
  if (Array.isArray(value)) return value.map((v) => revive(session, v));
  if (value && typeof value === "object") {
    if (ELEMENT in value) return new Element(session, value[ELEMENT]);
    return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, revive(session, v)]));
  }
  return value;
}

async function request(base, method, path, payload, timeout = 120_000) {
  const response = await fetch(base + path, {
    method,
    headers: payload ? { "content-type": "application/json; charset=utf-8" } : undefined,
    body: payload ? JSON.stringify(payload) : undefined,
    signal: AbortSignal.timeout(timeout),
  });
  const body = await response.json().catch(() => ({}));
  if (!response.ok || body?.value?.error) throw new WebDriverError(response.status, body);
  return body;
}
