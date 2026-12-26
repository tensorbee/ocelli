import { localRoomChannel, type RoomChannelFactory } from "./remote-room.js";
import { samePresentation, type DisplayPresentation } from "./display-session.js";

export type PresenceCursor = {
  readonly file: number;
  readonly frame: number;
  readonly x: number;
  readonly y: number;
};

export type DisplayParticipant = {
  readonly id: string;
  readonly presentation: DisplayPresentation;
  readonly cursor: PresenceCursor | null;
};

const VERSION = 1;
const HEARTBEAT_MS = 2000;
const EXPIRE_MS = 8000;
const MAX_PEERS = 24;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/u;

type Snapshot = Pick<DisplayParticipant, "presentation" | "cursor">;
type Peer = { participant: DisplayParticipant; sequence: number; expires: number };

function object(value: unknown): Record<string, unknown> | null {
  return value && typeof value === "object" && !Array.isArray(value) ? value as Record<string, unknown> : null;
}

function identity(value: unknown): value is string {
  return typeof value === "string" && UUID.test(value);
}

function uint(value: unknown): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= 0 && value <= 0xffffffff;
}

function finite(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

function snapshot(data: Record<string, unknown>): Snapshot | null {
  const view = object(data.presentation);
  const series = object(view?.series);
  const cursor = object(data.cursor);
  if (!view || !series || !uint(view.file) || !uint(view.frame) || !uint(series.file) || !uint(series.frame) ||
      !finite(view.center) || !finite(view.width) || view.width <= 0 || typeof view.invert !== "boolean" ||
      (view.fn !== "LINEAR" && view.fn !== "LINEAR_EXACT" && view.fn !== "SIGMOID")) return null;
  // Use the same scalar domain the presentation replica and native preview accept.
  const center = Math.fround(view.center);
  const width = Math.fround(view.width);
  if (!finite(center) || !finite(width) || width <= 0 || (view.fn === "LINEAR" && width < 1)) return null;
  let point: PresenceCursor | null = null;
  if (data.cursor !== null) {
    if (!cursor || !uint(cursor.file) || !uint(cursor.frame) ||
        !finite(cursor.x) || !finite(cursor.y) || cursor.x < 0 || cursor.y < 0) return null;
    point = { file: cursor.file, frame: cursor.frame, x: cursor.x, y: cursor.y };
  }
  return {
    presentation: { file: view.file, frame: view.frame, series: { file: series.file, frame: series.frame },
      center: view.center, width: view.width, invert: view.invert, fn: view.fn },
    cursor: point,
  };
}

function sameCursor(left: PresenceCursor | null, right: PresenceCursor | null): boolean {
  return left === right || Boolean(left && right && left.file === right.file && left.frame === right.frame &&
    left.x === right.x && left.y === right.y);
}

/** A fresh challenge admits a live peer. Snapshots alone cannot resurrect a departed peer. */
export function connectDisplayPresence(
  room: string,
  initial: DisplayPresentation,
  admit: (snapshot: Snapshot) => Snapshot | null,
  changed: (participants: readonly DisplayParticipant[]) => void,
  openChannel: RoomChannelFactory = localRoomChannel,
) {
  const id = crypto.randomUUID();
  const channel = openChannel("ocelli.presence." + room);
  const peers = new Map<string, Peer>();
  const pending = new Map<string, { nonce: string; expires: number }>();
  let presentation = initial;
  let cursor: PresenceCursor | null = null;
  let sequence = 0;
  let closed = false;

  const publish = (kind = "state", recipient?: string, nonce?: string) => {
    channel.postMessage({ version: VERSION, kind, id, sequence: ++sequence, presentation, cursor, recipient, nonce });
  };
  const notify = () => changed(Array.from(peers.values(), (peer) => peer.participant));
  channel.onmessage = ({ data: payload }) => {
    const data = object(payload);
    if (closed || !data || data.version !== VERSION || !identity(data.id) || data.id === id) return;
    const sender = data.id;
    if (data.kind === "probe") {
      if (data.recipient === id && identity(data.nonce)) publish("reply", sender, data.nonce);
      return;
    }
    if (typeof data.sequence !== "number" || !Number.isSafeInteger(data.sequence) || data.sequence <= 0) return;
    const now = performance.now();
    let peer = peers.get(sender);
    if (peer && peer.expires <= now) {
      peers.delete(sender);
      peer = undefined;
      notify();
    }
    if (data.kind === "leave") {
      pending.delete(sender);
      if (peer && data.sequence > peer.sequence && peers.delete(sender)) notify();
      return;
    }
    let request = pending.get(sender);
    if (request && request.expires <= now) {
      pending.delete(sender);
      request = undefined;
    }
    if (data.kind === "reply") {
      if (data.recipient !== id || !request || request.nonce !== data.nonce) return;
    } else if (data.kind !== "state") return;
    if (peer && peer.sequence >= data.sequence) return;
    const parsed = snapshot(data);
    const state = parsed && admit(parsed);
    if (!state) return;
    if (!peer && data.kind === "state") {
      if (request || peers.size + pending.size >= MAX_PEERS) return;
      const nonce = crypto.randomUUID();
      pending.set(sender, { nonce, expires: now + EXPIRE_MS });
      channel.postMessage({ version: VERSION, kind: "probe", id, recipient: sender, nonce });
      return;
    }
    pending.delete(sender);
    if (peer && samePresentation(peer.participant.presentation, state.presentation) &&
        sameCursor(peer.participant.cursor, state.cursor)) {
      peer.sequence = data.sequence;
      peer.expires = now + EXPIRE_MS;
      return;
    }
    const view = peer && samePresentation(peer.participant.presentation, state.presentation)
      ? peer.participant.presentation : state.presentation;
    peers.set(sender, { participant: { id: sender, presentation: view, cursor: state.cursor },
      sequence: data.sequence, expires: now + EXPIRE_MS });
    if (!peer) publish();
    notify();
  };

  const timer = setInterval(() => {
    const now = performance.now();
    for (const [peer, request] of pending) if (request.expires <= now) pending.delete(peer);
    let removed = false;
    for (const [id, peer] of peers) if (peer.expires <= now) removed = peers.delete(id) || removed;
    if (removed) notify();
    publish();
  }, HEARTBEAT_MS);
  publish();
  return {
    setPresentation(next: DisplayPresentation): void {
      if (closed || samePresentation(presentation, next)) return;
      presentation = next;
      publish();
    },
    setCursor(next: PresenceCursor | null): void {
      if (closed || sameCursor(cursor, next)) return;
      cursor = next;
      publish();
    },
    close(): void {
      if (closed) return;
      closed = true;
      clearInterval(timer);
      publish("leave");
      channel.close();
      peers.clear();
      pending.clear();
    },
  };
}
