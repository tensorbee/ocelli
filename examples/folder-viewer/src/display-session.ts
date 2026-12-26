import { localRoomChannel, type RoomChannel, type RoomChannelFactory } from "./remote-room.js";
import type { AnnotationFactory } from "./shared-annotations.js";

type DisplayFrame = {
  readonly file: number;
  readonly frame: number;
};

export type DisplayAdmission = {
  readonly selection: DisplayFrame;
  readonly series: DisplayFrame;
  readonly window_series: DisplayFrame;
  readonly invert_series: DisplayFrame;
};

export type DisplayPresentation = DisplayFrame & {
  readonly series: DisplayFrame;
  readonly center: number;
  readonly width: number;
  readonly fn: "LINEAR" | "LINEAR_EXACT" | "SIGMOID";
  readonly invert: boolean;
};

export type DisplaySessionTicket = {
  readonly room: string;
  readonly state: string;
  readonly presentation: DisplayPresentation;
};

type Replica = {
  admission(record: string): string | undefined;
  state(): string | undefined;
  presentation(): string | undefined;
  merge(record: string): boolean;
  publish(previous: string, next: string): boolean;
  free(): void;
};
export type ReplicaFactory = (actor: string, record: string, join: boolean) => Replica | undefined;

type ReplicaGlue = {
  default(): Promise<unknown>;
  createDisplayReplica: ReplicaFactory;
  createAnnotationReplica: AnnotationFactory;
};

const GLUE_URL = "/lib/ocelli-presentation/ocelli_wasm.js";
const PROTOCOL_VERSION = 2;
const MAX_RECORD_CHARS = 4096;
let loading: Promise<ReplicaGlue> | undefined;

function loadReplicaGlue(): Promise<ReplicaGlue> {
  loading ??= (async () => {
    const glue = await import(/* @vite-ignore */ GLUE_URL) as ReplicaGlue;
    await glue.default();
    return glue;
  })().catch((error: unknown) => {
    loading = undefined;
    throw error;
  });
  return loading;
}

export async function loadDisplayReplica(): Promise<ReplicaFactory> {
  return (await loadReplicaGlue()).createDisplayReplica;
}

export async function loadAnnotationReplica(): Promise<AnnotationFactory> {
  return (await loadReplicaGlue()).createAnnotationReplica;
}

export function samePresentation(a: DisplayPresentation, b: DisplayPresentation): boolean {
  return a.file === b.file && a.frame === b.frame && a.series.file === b.series.file &&
    a.series.frame === b.series.frame && a.center === b.center && a.width === b.width &&
    a.fn === b.fn && a.invert === b.invert;
}

export function displayRoomSeed(create: ReplicaFactory, presentation: DisplayPresentation) {
  const replica = create(crypto.randomUUID(), JSON.stringify(presentation), false);
  if (!replica) return null;
  try {
    const state = replica.state();
    return state !== undefined ? { state, presentation } : null;
  } finally {
    replica.free();
  }
}

/** Bind an admitted local or remote room to its presentation replica. */
export function connectDisplaySession(
  create: ReplicaFactory,
  initial: DisplaySessionTicket | DisplayPresentation,
  admit: (source: DisplayAdmission) => boolean,
  apply: (presentation: DisplayPresentation) => void,
  openChannel: RoomChannelFactory = localRoomChannel,
  initialPaint?: DisplayPresentation,
) {
  const actor = crypto.randomUUID();
  const joining = "room" in initial;
  const room = joining ? initial.room : crypto.randomUUID();
  const replica = create(actor, joining ? initial.state : JSON.stringify(initial), joining);
  if (!replica) return null;
  const admitted = (state: string) => {
    const record = replica.admission(state);
    return record !== undefined && admit(JSON.parse(record) as DisplayAdmission);
  };
  if (joining && !admitted(initial.state)) {
    replica.free();
    return null;
  }
  const read = (): DisplayPresentation => JSON.parse(replica.presentation() ?? "null") as DisplayPresentation;
  let latest = read();
  let painted = initialPaint ?? latest;
  let awaitingPeer = initialPaint !== undefined;
  let channel: RoomChannel;
  try {
    channel = openChannel("ocelli.display." + room);
  } catch (error) {
    replica.free();
    throw error;
  }
  let closed = false;
  const send = () => channel.postMessage({ version: PROTOCOL_VERSION, kind: "state", state: replica.state() });
  const update = () => {
    const next = read();
    if (!samePresentation(next, latest)) latest = next;
    if (!samePresentation(latest, painted)) apply(latest);
  };
  channel.onmessage = ({ data }) => {
    if (closed || data?.version !== PROTOCOL_VERSION) return;
    if (data.kind === "join") {
      send();
      return;
    }
    if (data.kind === "state" && typeof data.state === "string" && data.state.length <= MAX_RECORD_CHARS &&
        admitted(data.state)) {
      if (replica.merge(data.state) || awaitingPeer) update();
      awaitingPeer = false;
    }
  };
  if (joining) channel.postMessage({ version: PROTOCOL_VERSION, kind: "join" });

  return {
    current: (): DisplayPresentation => latest,
    ticket: (): DisplaySessionTicket | false => {
      const state = closed ? undefined : replica.state();
      return state === undefined ? false : { room, state, presentation: latest };
    },
    publish(presentation: DisplayPresentation, fromPeer = false): void {
      if (closed || samePresentation(presentation, painted)) return;
      const previous = painted;
      painted = presentation;
      if (fromPeer || !replica.publish(JSON.stringify(previous), JSON.stringify(presentation))) return;
      send();
      update();
    },
    close(): void {
      if (closed) return;
      closed = true;
      channel.close();
      replica.free();
    },
  };
}
