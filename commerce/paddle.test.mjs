import test from "node:test";
import assert from "node:assert/strict";
import { createHmac, generateKeyPairSync, verify } from "node:crypto";
import { service } from "./paddle.mjs";
test("signature, produit, livraison réessayée et doublons", async () => {
  const { privateKey, publicKey } = generateKeyPairSync("ed25519");
  const secret = "test";
  let attempts = 0,
    token;
  const handle = service(
    {
      secret,
      price: "pri_test",
      database: ":memory:",
      signingKey: privateKey.export({ type: "pkcs8", format: "pem" }),
    },
    async (row) => {
      if (++attempts === 1) throw Error("offline");
      token = row.token;
    },
  );
  const data = {
    event_type: "transaction.completed",
    occurred_at: new Date().toISOString(),
    data: {
      id: "txn_test",
      customer_id: "ctm_test",
      status: "completed",
      items: [{ price: { id: "pri_test" }, quantity: 1 }],
    },
  };
  const body = Buffer.from(JSON.stringify(data));
  const ts = Math.floor(Date.now() / 1000);
  const hdr =
    "ts=" +
    ts +
    ";h1=" +
    createHmac("sha256", secret)
      .update(ts + ":")
      .update(body)
      .digest("hex");
  assert.equal(await handle("invalid", body), 401);
  await assert.rejects(handle(hdr, body));
  assert.equal(await handle(hdr, body), 204);
  assert.equal(await handle(hdr, body), 204);
  assert.equal(attempts, 2);
  const [a, b] = token.split(".");
  assert(
    verify(
      null,
      Buffer.from(a, "base64url"),
      publicKey,
      Buffer.from(b, "base64url"),
    ),
  );
});
