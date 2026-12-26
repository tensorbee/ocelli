import type { DisplayPresentation, DisplaySessionTicket } from "./display-session.js";

export type RoomChannel = {
  onmessage: ((event: MessageEvent) => void) | null;
  postMessage(message: unknown): boolean | void;
  replay?(messages: Iterable<Record<string, unknown>>): void;
  close(): void;
};
export type RoomChannelFactory = (name: string) => RoomChannel;
export const localRoomChannel: RoomChannelFactory = (name) => new BroadcastChannel(name);

type Topic = "display" | "annotations" | "presence";
type Envelope = { topic: Topic; message: Record<string, unknown> };

type Seed = { state: string; presentation: DisplayPresentation };
type Invite = { code: string; expires: number };
type Grant = { id: string; seed: Seed; credential: string; invite: Invite | undefined };
const MSGS_PER_EXCHANGE = 4;
const MAX_OUTBOX = 256;
const MAX_SOURCE_BYTES = 1024 * 1024 * 1024;
const MAX_FILE_BYTES = 64 * 1024 * 1024;
const MAX_FILES = 1024;
const TOPICS: readonly Topic[] = ["display", "annotations", "presence"];
const HEX = /^[0-9a-f]{64}$/u;

function object(value: unknown): value is Record<string, unknown> {
  return Boolean(value && typeof value === "object" && !Array.isArray(value));
}

async function post(origin: string, path: string, value: object, credential?: string, signal?: AbortSignal) {
  const response = await fetch(origin + path, {
    method: "POST",
    headers: { "Content-Type": "application/json", ...(credential ? { Authorization: "Bearer " + credential } : {}) },
    body: JSON.stringify(value),
    credentials: "omit",
    redirect: "error",
    cache: "no-store",
    signal: signal ?? null,
  });
  if (response.status === 401) throw new Error("The invitation or room membership has expired.");
  if (response.status === 409) throw new Error("The room rejected the source or reached its capacity.");
  if (!response.ok) throw new Error("The room service declined the request.");
  return response.json() as Promise<unknown>;
}

function invite(value: unknown): Invite {
  if (!object(value) || typeof value.code !== "string" || !/^[0-9a-f]{32}$/u.test(value.code) ||
      typeof value.expires !== "number" || !Number.isFinite(value.expires)) {
    throw new Error("The room service returned an invalid invitation.");
  }
  return { code: value.code, expires: value.expires };
}

function grant(value: unknown): Grant {
  if (!object(value) || typeof value.id !== "string" || !/^[0-9a-f-]{36}$/u.test(value.id) ||
      typeof value.credential !== "string" || !HEX.test(value.credential) ||
      !object(value.seed) || typeof value.seed.state !== "string" || !object(value.seed.presentation)) {
    throw new Error("The room service returned invalid membership.");
  }
  return { id: value.id, seed: value.seed as Seed, credential: value.credential,
    invite: value.invite === undefined ? undefined : invite(value.invite) };
}

/** Fingerprint the exact ordered source without uploading file data. */
export async function canonicalRoomSource(files: readonly File[], current: () => boolean) {
  if (!files.length || files.length > MAX_FILES || files.some((file) => file.size > MAX_FILE_BYTES) ||
      files.reduce((total, file) => total + file.size, 0) > MAX_SOURCE_BYTES) {
    throw new Error("This local stack exceeds the remote room source limit.");
  }
  const order: { file: File; digest: string }[] = [];
  for (const file of files) {
    if (!current()) throw new Error("The local source changed while preparing the room.");
    const hash = await crypto.subtle.digest("SHA-256", await file.arrayBuffer());
    order.push({ file, digest: Array.from(new Uint8Array(hash), (byte) => byte.toString(16).padStart(2, "0")).join("") });
  }
  order.sort((a, b) => a.digest.localeCompare(b.digest, "en"));
  if (order.some(({ digest }, index) => index > 0 && order[index - 1]?.digest === digest)) {
    throw new Error("The local source contains duplicate files.");
  }
  const manifest = new TextEncoder().encode(order.map(({ digest }) => digest).join("\n"));
  const digest = await crypto.subtle.digest("SHA-256", manifest);
  return { files: order.map(({ file }) => file),
    source: Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("") };
}

export async function connectRemoteRoom(origin: string, request: { source: string; seed: Seed } | { source: string; code: string },
  retired: (reason: string) => void) {
  const created = "seed" in request;
  const membership = grant(await post(origin, created ? "/create" : "/join", request, undefined, AbortSignal.timeout(10_000)));
  const abort = new AbortController();
  const outbox: Envelope[] = [];
  const ports = new Map<Topic, { port: RoomChannel; epoch: number }>();
  const replays = new Map<Topic, Iterator<Record<string, unknown>>>();
  let closed = false;
  let topicEpoch = 0;
  let exchanging = false;
  let timer: ReturnType<typeof setTimeout> | undefined;

  function close() {
    if (closed) return;
    closed = true;
    clearTimeout(timer);
    abort.abort();
    ports.clear();
    replays.clear();
    outbox.length = 0;
    void fetch(origin + "/leave", { method: "POST", credentials: "omit", redirect: "error", keepalive: true,
      body: "{}", headers: { "Content-Type": "application/json", Authorization: "Bearer " + membership.credential } })
      .catch(() => {});
  }

  function stop(reason: unknown) {
    if (closed) return;
    close();
    retired(reason instanceof Error ? reason.message : "The room connection ended.");
  }

  function schedule(delay: number) {
    if (closed || exchanging) return;
    clearTimeout(timer);
    timer = setTimeout(() => { void exchange(); }, delay);
  }

  async function exchange() {
    exchanging = true;
    let nextDelay = 200;
    try {
      const messages = outbox.splice(0, MSGS_PER_EXCHANGE);
      if (messages.length < MSGS_PER_EXCHANGE) {
        for (const [topic, replay] of replays) {
          const next = replay.next();
          if (next.done) replays.delete(topic);
          else messages.push({ topic, message: next.value });
          if (messages.length === MSGS_PER_EXCHANGE) break;
        }
      }
      const subscribed = new Map(ports);
      const topics = Object.fromEntries([...subscribed].map(([topic, { epoch }]) => [topic, epoch]));
      const payload = await post(origin, "/exchange", { messages, topics },
        membership.credential, AbortSignal.any([abort.signal, AbortSignal.timeout(10_000)]));
      if (closed) return;
      if (!object(payload) || !Array.isArray(payload.messages) || payload.messages.length > MSGS_PER_EXCHANGE) {
        throw new Error("The room service returned an invalid update.");
      }
      if (payload.messages.length === MSGS_PER_EXCHANGE) nextDelay = 0;
      for (const item of payload.messages) {
        if (!object(item) || !TOPICS.includes(item.topic as Topic) || !object(item.message)) continue;
        const topic = item.topic as Topic;
        const prior = subscribed.get(topic);
        if (prior && ports.get(topic) === prior && !closed) {
          prior.port.onmessage?.(new MessageEvent("message", { data: item.message }));
        }
      }
    } catch (reason) {
      stop(reason);
    } finally {
      exchanging = false;
      schedule(outbox.length ? 0 : nextDelay);
    }
  }

  const channel: RoomChannelFactory = (name) => {
    const topic = TOPICS.find((key) => name === "ocelli." + key + "." + membership.id);
    if (closed || !topic || ports.has(topic)) throw new Error("The room channel is unavailable.");
    const port: RoomChannel = {
      onmessage: null,
      postMessage(message: unknown) {
        if (closed || ports.get(topic)?.port !== port || !object(message)) return false;
        if (topic === "presence" && message.kind === "state") {
          // Only the newest cursor snapshot matters before transmission.
          const pending = outbox.findIndex((item) => item.topic === topic && item.message.kind === "state" &&
            item.message.id === message.id);
          if (pending >= 0) outbox.splice(pending, 1);
        }
        if (outbox.length >= MAX_OUTBOX) {
          void Promise.resolve().then(() => stop(new Error("The room could not keep up with outgoing updates.")));
          return false;
        }
        outbox.push({ topic, message });
        schedule(0);
        return true;
      },
      replay(messages) {
        if (!closed && ports.get(topic)?.port === port) {
          replays.set(topic, messages[Symbol.iterator]());
          schedule(0);
        }
      },
      close() {
        if (ports.get(topic)?.port !== port) return;
        ports.delete(topic);
        replays.delete(topic);
        for (let index = outbox.length - 1; index >= 0; index -= 1) {
          if (outbox[index]?.topic === topic) outbox.splice(index, 1);
        }
        schedule(0);
      },
    };
    ports.set(topic, { port, epoch: ++topicEpoch });
    return port;
  };

  return {
    ticket: { ...membership.seed, room: membership.id } satisfies DisplaySessionTicket,
    channel,
    created,
    initialInvite: membership.invite,
    issueInvite: async () => invite(await post(origin, "/invite", {}, membership.credential,
      AbortSignal.any([abort.signal, AbortSignal.timeout(10_000)]))),
    close,
  };
}
