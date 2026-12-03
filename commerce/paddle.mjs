import { createServer } from "node:http";
import {
  createHmac,
  createPrivateKey,
  sign,
  timingSafeEqual,
} from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { pathToFileURL } from "node:url";

export function validSignature(
  header,
  body,
  secret,
  seconds = Math.floor(Date.now() / 1000),
) {
  const fields = String(header ?? "")
    .split(";")
    .map((s) => s.trim().split("="));
  const ts = fields.find(([k]) => k === "ts")?.[1];
  if (!ts || !/^\d+$/.test(ts) || Math.abs(seconds - Number(ts)) > 300)
    return false;
  const expected = createHmac("sha256", secret)
    .update(ts + ":")
    .update(body)
    .digest();
  return fields.some(
    ([k, h]) =>
      k === "h1" &&
      /^[a-f0-9]{64}$/i.test(h) &&
      timingSafeEqual(expected, Buffer.from(h, "hex")),
  );
}
export function service(config, send) {
  const key = createPrivateKey(config.signingKey);
  if (key.asymmetricKeyType !== "ed25519") throw Error("Clé Ed25519 requise");
  const db = new DatabaseSync(config.database);
  db.exec(
    "PRAGMA journal_mode=WAL; CREATE TABLE IF NOT EXISTS issued(txn TEXT PRIMARY KEY, customer TEXT NOT NULL, token TEXT NOT NULL, sent INTEGER NOT NULL DEFAULT 0)",
  );
  return async function handle(header, body) {
    if (!validSignature(header, body, config.secret)) return 401;
    let event;
    try {
      event = JSON.parse(body);
    } catch {
      return 400;
    }
    if (event.event_type !== "transaction.completed") return 204;
    const tx = event.data;
    if (
      tx?.status !== "completed" ||
      !tx.items?.some((i) => i.price?.id === config.price && i.quantity >= 1)
    )
      return 204;
    if (
      !/^txn_[a-zA-Z0-9]+$/.test(tx.id) ||
      !/^ctm_[a-zA-Z0-9]+$/.test(tx.customer_id)
    )
      return 400;
    const issued = Math.floor(Date.parse(event.occurred_at) / 1000);
    if (!Number.isFinite(issued)) return 400;
    const raw = Buffer.from(
      JSON.stringify({
        product: "coffre-desktop",
        version: 1,
        transaction: tx.id,
        issued,
        updatesUntil: issued + 365 * 86400,
      }),
    );
    const token =
      raw.toString("base64url") +
      "." +
      sign(null, raw, key).toString("base64url");
    db.prepare(
      "INSERT OR IGNORE INTO issued(txn,customer,token) VALUES(?,?,?)",
    ).run(tx.id, tx.customer_id, token);
    const saved = db.prepare("SELECT * FROM issued WHERE txn=?").get(tx.id);
    if (!saved.sent) {
      await send(saved);
      db.prepare("UPDATE issued SET sent=1 WHERE txn=?").run(tx.id);
    }
    return 204;
  };
}
if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(process.argv[1]).href
) {
  const env = process.env;
  for (const name of [
    "PADDLE_WEBHOOK_SECRET",
    "PADDLE_PRICE_ID",
    "COFFRE_ISSUER_PKCS8_B64",
    "PADDLE_API_KEY",
    "RESEND_API_KEY",
    "LICENSE_FROM",
    "LICENSE_DB",
  ])
    if (!env[name]) throw Error("Configuration absente : " + name);
  const handle = service(
    {
      secret: env.PADDLE_WEBHOOK_SECRET,
      price: env.PADDLE_PRICE_ID,
      database: env.LICENSE_DB,
      signingKey: {
        key: Buffer.from(env.COFFRE_ISSUER_PKCS8_B64, "base64"),
        format: "der",
        type: "pkcs8",
      },
    },
    async (row) => {
      const api =
        env.PADDLE_SANDBOX === "1"
          ? "https://sandbox-api.paddle.com"
          : "https://api.paddle.com";
      const customer = await fetch(api + "/customers/" + row.customer, {
        headers: { Authorization: "Bearer " + env.PADDLE_API_KEY },
        signal: AbortSignal.timeout(8000),
      });
      if (!customer.ok) throw Error("Client Paddle indisponible");
      const email = (await customer.json()).data.email;
      const delivery = await fetch("https://api.resend.com/emails", {
        method: "POST",
        headers: {
          Authorization: "Bearer " + env.RESEND_API_KEY,
          "Content-Type": "application/json",
          "Idempotency-Key": "coffre-" + row.txn,
        },
        signal: AbortSignal.timeout(8000),
        body: JSON.stringify({
          from: env.LICENSE_FROM,
          to: [email],
          subject: "Ta licence Ka",
          text:
            "Dans Ka, ouvre Réglages → Coffre → Licence et colle ce code pour activer ton achat hors ligne.\n\n" +
            row.token,
        }),
      });
      if (!delivery.ok) throw Error("Livraison à réessayer");
    },
  );
  createServer(async (req, res) => {
    if (req.method !== "POST" || req.url !== "/webhooks/paddle") {
      res.writeHead(404).end();
      return;
    }
    try {
      const chunks = [];
      let size = 0;
      for await (const chunk of req) {
        size += chunk.length;
        if (size > 1048576) {
          res.writeHead(413).end();
          return;
        }
        chunks.push(chunk);
      }
      res
        .writeHead(
          await handle(req.headers["paddle-signature"], Buffer.concat(chunks)),
        )
        .end();
    } catch {
      res.writeHead(503).end();
    }
  }).listen(Number(env.PORT ?? 8787), "127.0.0.1");
}
