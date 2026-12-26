import { Buffer } from "node:buffer";
import { log } from "node:console";
import { randomBytes, randomUUID } from "node:crypto";
import { createServer } from "node:http";
import process from "node:process";
import { clearInterval, setInterval } from "node:timers";
import { URL, pathToFileURL } from "node:url";

const MEMBER_MS = 30_000;
const ROOM_MS = 4 * 60 * 60_000;
const INVITE_MS = 5 * 60_000;
const MAX_ROOMS = 8;
const MAX_MEMBERS = 8;
const MAX_QUEUE = 256;
const MAX_BATCH = 4;
const MAX_MESSAGE_BYTES = 96 * 1024;
const MAX_BODY_BYTES = MAX_BATCH * MAX_MESSAGE_BYTES + 1024;
const MAX_QUEUE_BYTES = 1024 * 1024;
const DIGEST = /^[0-9a-f]{64}$/u;
const INVITE = /^[\da-f]{32}$/u;
const TOKEN = /^[\da-f]{64}$/u;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/u;
const TOPICS = new Set(["display", "annotations", "presence"]);

function object(value) {
  return value && typeof value === "object" && !Array.isArray(value);
}

export function roomOrigin(value) {
  const url = new URL(value);
  const loopback = url.hostname === "127.0.0.1" || url.hostname === "localhost" || url.hostname === "[::1]";
  if (url.origin !== value || (url.protocol !== "https:" && !(loopback && url.protocol === "http:"))) {
    throw new Error("Use an exact HTTPS origin or a loopback HTTP origin.");
  }
  return url.origin;
}

async function readJson(request) {
  if (request.headers["content-type"] !== "application/json" ||
      Number(request.headers["content-length"]) > MAX_BODY_BYTES) return null;
  const chunks = [];
  let size = 0;
  for await (const chunk of request) {
    size += chunk.length;
    if (size > MAX_BODY_BYTES) return null;
    chunks.push(chunk);
  }
  try {
    const value = JSON.parse(Buffer.concat(chunks).toString("utf8"));
    return object(value) ? value : null;
  } catch {
    return null;
  }
}

function messageBatch(messages) {
  if (!Array.isArray(messages) || messages.length > MAX_BATCH) return null;
  const batch = [];
  for (const item of messages) {
    if (!object(item) || !TOPICS.has(item.topic) || !object(item.message)) return null;
    const entry = { topic: item.topic, message: item.message };
    const size = Buffer.byteLength(JSON.stringify(entry), "utf8");
    if (size > MAX_MESSAGE_BYTES) return null;
    batch.push({ entry, size });
  }
  return batch;
}

function seedPacket(seed) {
  return object(seed) && typeof seed.state === "string" && seed.state.length <= 4096 &&
    object(seed.presentation) && Buffer.byteLength(JSON.stringify(seed)) <= 8192;
}

function identity(value) {
  return typeof value === "string" && UUID.test(value);
}

function boundPresence(member, topics, batch) {
  let participant = topics.get("presence") === member.topics.get("presence") ? member.presence : null;
  for (const { entry } of batch) {
    if (entry.topic !== "presence") continue;
    const { version, kind, id, sequence, recipient, nonce } = entry.message;
    if (version !== 1 || !identity(id) || (participant && participant.id !== id)) return undefined;
    if (!participant && [...member.room.members].some((peer) => peer !== member && peer.presence?.id === id)) {
      return undefined;
    }
    const challenge = kind === "probe" || kind === "reply";
    if (challenge && (!identity(recipient) || !identity(nonce))) return undefined;
    if (kind === "probe") {
      participant ??= { id, sequence: 0 };
      continue;
    }
    if ((kind !== "state" && kind !== "reply" && kind !== "leave") ||
        !Number.isSafeInteger(sequence) || sequence <= 0 || sequence >= Number.MAX_SAFE_INTEGER) return undefined;
    participant = { id, sequence: Math.max(sequence, participant?.sequence ?? 0) };
  }
  return participant;
}

/** Optional metadata-only room service. A trusted HTTPS proxy fronts the loopback listener. */
export function createRoomServer({ origins, now = Date.now }) {
  const allowed = new Set(origins.map(roomOrigin));
  if (!allowed.size) throw new Error("Configure at least one viewer origin.");
  const rooms = new Map();
  const memberships = new Map();
  const invites = new Map();

  function remove(member) {
    memberships.delete(member.credential);
    member.room.members.delete(member);
    for (const peer of member.room.members) {
      discard(peer, (record) => record.sender === member);
    }
    retirePresence(member);
  }

  function discard(member, matches) {
    member.queue = member.queue.filter((record) => {
      if (!matches(record)) return true;
      member.queued -= record.size;
      return false;
    });
  }

  function retirePresence(member) {
    if (!member.presence) return;
    const { id, sequence } = member.presence;
    member.presence = null;
    const entry = { topic: "presence", message: { version: 1, kind: "leave", id, sequence: sequence + 1 } };
    const size = Buffer.byteLength(JSON.stringify(entry));
    for (const peer of member.room.members) {
      if (peer === member || !peer.topics.has("presence")) continue;
      discard(peer, ({ sender, entry: item }) => sender === member && item.topic === "presence");
      if (peer.queue.length < MAX_QUEUE && peer.queued + size <= MAX_QUEUE_BYTES) {
        peer.queue.push({ entry, size, sender: null });
        peer.queued += size;
      }
    }
  }

  function removeRoom(room) {
    rooms.delete(room.id);
    for (const member of room.members) remove(member);
    if (room.invite) invites.delete(room.invite.code);
  }

  function sweep(at) {
    for (const room of rooms.values()) {
      if (room.expires <= at || room.owner.expires <= at) {
        removeRoom(room);
        continue;
      }
      if (room.invite?.expires <= at) {
        invites.delete(room.invite.code);
        room.invite = null;
      }
      for (const member of room.members) if (member.expires <= at) remove(member);
    }
  }

  function admit(room, origin, at) {
    const member = { credential: randomBytes(32).toString("hex"), room, origin, expires: at + MEMBER_MS,
      queue: [], queued: 0, topics: new Map(), presence: null };
    room.members.add(member);
    memberships.set(member.credential, member);
    return member;
  }

  function invitation(room, at) {
    if (room.invite) invites.delete(room.invite.code);
    const invite = { code: randomBytes(16).toString("hex"), expires: Math.min(at + INVITE_MS, room.expires) };
    room.invite = invite;
    invites.set(invite.code, room);
    return invite;
  }

  const server = createServer({ requestTimeout: 15_000, headersTimeout: 10_000 }, async (request, response) => {
    response.setHeader("Cache-Control", "no-store");
    response.setHeader("Vary", "Origin");
    response.setHeader("X-Content-Type-Options", "nosniff");
    const origin = request.headers.origin;
    function send(status, data = {}) {
      response.writeHead(status, { "Content-Type": "application/json" });
      response.end(JSON.stringify(data));
    }
    if (!allowed.has(origin)) return send(403);
    response.setHeader("Access-Control-Allow-Origin", origin);
    if (request.method === "OPTIONS") {
      response.writeHead(204, { "Access-Control-Allow-Methods": "POST",
        "Access-Control-Allow-Headers": "Authorization, Content-Type", "Access-Control-Max-Age": "600" });
      response.end();
      return;
    }
    if (request.method !== "POST") return send(405);
    try {
      const body = await readJson(request);
      if (!body) return send(400);
      const at = now();
      sweep(at);
      if (request.url === "/create") {
        if (typeof body.source !== "string" || !DIGEST.test(body.source) || !seedPacket(body.seed)) return send(400);
        if (rooms.size >= MAX_ROOMS) return send(409);
        const room = { id: randomUUID(), source: body.source, seed: body.seed, expires: at + ROOM_MS,
          invite: null, owner: null, members: new Set() };
        const owner = admit(room, origin, at);
        room.owner = owner;
        rooms.set(room.id, room);
        return send(201, { id: room.id, credential: owner.credential, seed: room.seed, invite: invitation(room, at) });
      }
      if (request.url === "/join") {
        if (typeof body.code !== "string" || !INVITE.test(body.code) ||
            typeof body.source !== "string" || !DIGEST.test(body.source)) return send(400);
        const room = invites.get(body.code);
        if (!room) return send(401);
        if (room.source !== body.source) return send(409, { reason: "source" });
        if (room.members.size >= MAX_MEMBERS) return send(409);
        invites.delete(body.code);
        room.invite = null;
        const member = admit(room, origin, at);
        return send(201, { id: room.id, credential: member.credential, seed: room.seed });
      }
      const auth = request.headers.authorization;
      const credential = auth?.startsWith("Bearer ") ? auth.slice(7) : undefined;
      const member = credential && TOKEN.test(credential) && memberships.get(credential);
      if (!member || member.origin !== origin) return send(401);
      const { room } = member;
      if (request.url === "/invite") {
        if (room.owner !== member) return send(403);
        return send(200, invitation(room, at));
      }
      if (request.url === "/leave") {
        if (room.owner === member) removeRoom(room);
        else remove(member);
        return send(200);
      }
      if (request.url !== "/exchange") return send(404);
      const batch = messageBatch(body.messages);
      if (!batch || !object(body.topics)) return send(400);
      const topics = new Map(Object.entries(body.topics));
      if (topics.size > TOPICS.size || [...topics].some(([topic, epoch]) =>
        !TOPICS.has(topic) || !Number.isSafeInteger(epoch) || epoch <= 0)) return send(400);
      if (batch.some(({ entry }) => !topics.has(entry.topic))) return send(400);
      const participant = boundPresence(member, topics, batch);
      if (participant === undefined) return send(400);
      member.expires = Math.min(at + MEMBER_MS, room.expires);
      discard(member, ({ entry }) => topics.get(entry.topic) !== member.topics.get(entry.topic));
      if (topics.get("presence") !== member.topics.get("presence")) retirePresence(member);
      member.topics = topics;
      member.presence = participant;
      for (const peer of room.members) {
        if (peer === member) continue;
        for (const record of batch) {
          const { topic, message } = record.entry;
          if (!peer.topics.has(topic)) continue;
          if (topic === "presence" && message.kind === "state") {
            // The live snapshot supersedes queued cursor and presentation state.
            discard(peer, ({ sender, entry }) => sender === member && entry.topic === topic &&
              entry.message.kind === "state" && entry.message.id === message.id);
          }
          if (peer.queue.length === MAX_QUEUE || peer.queued + record.size > MAX_QUEUE_BYTES) {
            if (peer === room.owner) {
              removeRoom(room);
              return send(409);
            }
            remove(peer);
            break;
          }
          peer.queue.push({ ...record, sender: member });
          peer.queued += record.size;
        }
      }
      const next = member.queue.splice(0, MAX_BATCH);
      for (const record of next) member.queued -= record.size;
      return send(200, { messages: next.map(({ entry }) => entry) });
    } catch {
      if (request.destroyed && !request.complete) return;
      if (!response.headersSent) send(400);
      else response.destroy();
    }
  }).setTimeout(10_000);
  const expiration = setInterval(() => sweep(now()), 5_000).unref();
  server.once("close", () => clearInterval(expiration));
  return server;
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  const origins = (process.env.OCELLI_ROOM_VIEWER_ORIGINS || "").split(",").map((item) => item.trim()).filter(Boolean);
  const port = Number(process.env.OCELLI_ROOM_PORT ?? "4317");
  if (!Number.isInteger(port) || port < 1 || port > 65535) throw new Error("Choose a room service port from 1 to 65535.");
  const server = createRoomServer({ origins });
  server.maxConnections = 64;
  server.listen(port, "127.0.0.1", () => log("Ocelli room service is listening on loopback port " + port + "."));
}
