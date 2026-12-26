/* global fetch */
import { test } from "node:test";
import assert from "node:assert/strict";
import { once } from "node:events";
import { createRoomServer, roomOrigin } from "./rooms.mjs";

const ORIGIN = "http://127.0.0.1:8400";
const SOURCE = "1".repeat(64);
const seed = { state: "native-state", presentation: { file: 0, frame: 0 } };
const GUEST = "00000000-0000-4000-8000-000000000001";
const OWNER = "00000000-0000-4000-8000-000000000002";
const NONCE = "00000000-0000-4000-8000-000000000003";
const presence = (message) => ({ topic: "presence", message: { version: 1, ...message } });

async function service(t) {
  let at = 0;
  const server = createRoomServer({ origins: [ORIGIN], now: () => at });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  t.after(() => server.close());
  async function post(path, body, credential, origin = ORIGIN) {
    const headers = { Origin: origin, "Content-Type": "application/json" };
    if (credential) headers.Authorization = "Bearer " + credential;
    if (path === "/exchange") body = { topics: { display: 1, presence: 2, annotations: 3 }, ...body };
    const response = await fetch("http://127.0.0.1:" + server.address().port + path,
      { method: "POST", headers, body: JSON.stringify(body) });
    return { status: response.status, body: await response.json() };
  }
  const owner = await post("/create", { source: SOURCE, seed });
  assert.equal(owner.status, 201);
  return { post, owner: owner.body, advance(ms) { at += ms; } };
}

test("single-use invite shares only within the source-matched room", async (t) => {
  const { post, owner } = await service(t);
  const join = { code: owner.invite.code, source: SOURCE };
  assert.equal((await post("/join", { ...join, source: "2".repeat(64) })).status, 409);
  assert.equal((await post("/join", join, undefined, "http://localhost:9000")).status, 403);
  const guest = await post("/join", join);
  assert.equal(guest.status, 201);
  assert.equal(guest.body.id, owner.id);
  assert.deepEqual(guest.body.seed, seed);
  assert.equal((await post("/join", join)).status, 401);
  assert.equal((await post("/invite", {}, guest.body.credential)).status, 403);
  const packet = presence({ kind: "state", id: OWNER, sequence: 1, cursor: null });
  assert.equal((await post("/exchange", { messages: [] }, guest.body.credential)).status, 200);
  const sent = await post("/exchange", { messages: [packet] }, owner.credential);
  assert.equal(sent.status, 200);
  assert.deepEqual(sent.body.messages, []);
  const received = await post("/exchange", { messages: [] }, guest.body.credential);
  assert.deepEqual(received.body.messages, [packet]);
  assert.equal((await post("/exchange", { messages: [] }, "nobody")).status, 401);
  assert.equal((await post("/exchange", { messages: [{ ...packet, topic: "pixels" }] }, owner.credential)).status, 400);
});

test("leave, stale membership and rejoining use separate credentials", async (t) => {
  const { post, owner, advance } = await service(t);
  const join = (code) => post("/join", { code, source: SOURCE });
  const first = await join(owner.invite.code);
  advance(25_000);
  assert.equal((await post("/exchange", { messages: [] }, owner.credential)).status, 200);
  advance(6000);
  assert.equal((await post("/exchange", { messages: [] }, first.body.credential)).status, 401);
  const invite = await post("/invite", {}, owner.credential);
  const second = await join(invite.body.code);
  assert.equal(second.status, 201);
  assert.notEqual(second.body.credential, first.body.credential);
  assert.equal((await post("/leave", {}, second.body.credential)).status, 200);
  assert.equal((await post("/exchange", { messages: [] }, second.body.credential)).status, 401);
  assert.equal((await post("/leave", {}, owner.credential)).status, 200);
  assert.equal((await post("/invite", {}, owner.credential)).status, 401);
});

test("a new invitation replaces the old one and an unused invitation expires", async (t) => {
  const { post, owner, advance } = await service(t);
  const invite = await post("/invite", {}, owner.credential);
  assert.equal((await post("/join", { code: owner.invite.code, source: SOURCE })).status, 401);
  for (let n = 0; n < 13; n += 1) {
    advance(25_000);
    assert.equal((await post("/exchange", { messages: [] }, owner.credential)).status, 200);
  }
  assert.equal((await post("/join", { code: invite.body.code, source: SOURCE })).status, 401);
  const refreshed = await post("/invite", {}, owner.credential);
  assert.equal((await post("/join", { code: refreshed.body.code, source: SOURCE })).status, 201);
});

test("only exact HTTPS and local development origins are accepted", () => {
  assert.equal(roomOrigin("https://rooms.example"), "https://rooms.example");
  assert.equal(roomOrigin("http://127.0.0.1:4317"), "http://127.0.0.1:4317");
  for (const origin of ["http://rooms.example", "https://rooms.example/path", "https://rooms.example?invite=1", "*"]) {
    assert.throws(() => roomOrigin(origin));
  }
});

test("room queues isolate recipients and retire a member who cannot keep up", async (t) => {
  const { post, owner } = await service(t);
  const join = async (code) => (await post("/join", { code, source: SOURCE })).body;
  const slow = await join(owner.invite.code);
  const next = await post("/invite", {}, owner.credential);
  const reader = await join(next.body.code);
  const other = await post("/create", { source: SOURCE, seed });
  const send = (credential, messages = []) => post("/exchange", { messages }, credential);
  for (const credential of [owner.credential, reader.credential, slow.credential]) await send(credential);
  const record = { topic: "annotations", message: { kind: "record", group: "a".repeat(90 * 1024) } };
  const records = [record, record, record, record];
  for (let i = 0; i < 3; i += 1) {
    assert.equal((await send(owner.credential, records)).status, 200);
    assert.deepEqual((await send(reader.credential)).body.messages, records);
  }
  assert.equal((await send(slow.credential)).status, 401);
  assert.deepEqual((await send(other.body.credential)).body.messages, []);
  assert.equal((await send(owner.credential, [...records, record])).status, 400);
  const tooLarge = { ...record, message: { ...record.message, group: "a".repeat(96 * 1024) } };
  assert.equal((await send(owner.credential, [tooLarge])).status, 400);
  assert.deepEqual((await send(reader.credential)).body.messages, []);
});

test("cursor bursts coalesce, unsubscribed readers get no marks, and departure purges queued updates", async (t) => {
  const { post, owner } = await service(t);
  const guest = (await post("/join", { code: owner.invite.code, source: SOURCE })).body;
  const send = (credential, topics, messages = []) => post("/exchange", { topics, messages }, credential);
  const topics = { display: 1, presence: 2 };
  assert.equal((await send(owner.credential, topics)).status, 200);
  const mark = { topic: "annotations", message: { kind: "operation", operation: "private opt-out check" } };
  const cursor = (x) => presence({ kind: "state", id: GUEST, sequence: x + 1, cursor: { x } });
  for (let i = 0; i < 70; i += 1) {
    assert.equal((await send(guest.credential, { ...topics, annotations: 3 },
      [cursor(i * 4), cursor(i * 4 + 1), cursor(i * 4 + 2), cursor(i * 4 + 3)])).status, 200);
  }
  assert.equal((await send(guest.credential, { ...topics, annotations: 3 }, [mark])).status, 200);
  assert.deepEqual((await send(owner.credential, topics)).body.messages, [cursor(279)]);
  assert.equal((await send(guest.credential, topics, [cursor(280)])).status, 200);
  assert.equal((await post("/leave", {}, guest.credential)).status, 200);
  assert.deepEqual((await send(owner.credential, topics)).body.messages,
    [presence({ kind: "leave", id: GUEST, sequence: 282 })]);
});

test("replacing one subscription drops its old queued records without affecting the display", async (t) => {
  const { post, owner } = await service(t);
  const guest = (await post("/join", { code: owner.invite.code, source: SOURCE })).body;
  const first = { display: 1, annotations: 2 };
  const exchange = (member, topics, messages = []) => post("/exchange", { topics, messages }, member.credential);
  const update = { topic: "display", message: { kind: "state" } };
  const mark = { topic: "annotations", message: { kind: "operation" } };
  await exchange(guest, first);
  assert.equal((await exchange(owner, first, [mark, update])).status, 200);
  const second = { ...first, annotations: 3 };
  assert.deepEqual((await exchange(guest, second)).body.messages, [update]);
  assert.equal((await exchange(owner, first, [mark])).status, 200);
  assert.deepEqual((await exchange(guest, second)).body.messages, [mark]);
});

test("a member cannot change its presence sender or use another member's identity", async (t) => {
  const { post, owner } = await service(t);
  const guest = (await post("/join", { code: owner.invite.code, source: SOURCE })).body;
  const exchange = (member, messages = []) => post("/exchange", { messages }, member.credential);
  const state = (id, sequence) => presence({ kind: "state", id, sequence });
  assert.equal((await exchange(owner, [state(OWNER, 1)])).status, 200);
  assert.equal((await exchange(guest, [state(OWNER, 2)])).status, 400);
  assert.equal((await exchange(guest, [state(GUEST, 1)])).status, 200);
  const probe = presence({ kind: "probe", id: GUEST, recipient: OWNER, nonce: NONCE });
  assert.equal((await exchange(guest, [probe])).status, 200);
  assert.equal((await exchange(guest, [state(NONCE, 2)])).status, 400);
  assert.deepEqual((await exchange(owner)).body.messages, [state(GUEST, 1), probe]);
});
