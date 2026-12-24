export type DisplayPresentation = {
  readonly file: number;
  readonly frame: number;
  readonly center: number;
  readonly width: number;
  readonly fn: "LINEAR" | "LINEAR_EXACT" | "SIGMOID";
  readonly invert: boolean;
};

type Revision = {
  readonly clock: number;
  readonly actor: string;
  readonly presentation: DisplayPresentation;
};

export type DisplaySessionTicket = {
  readonly room: string;
  readonly revision: Revision;
};

function frameNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
}

function validPresentation(value: unknown): value is DisplayPresentation {
  const state = value as Partial<DisplayPresentation> | null;
  if (!state || !frameNumber(state.file) || !frameNumber(state.frame) ||
      typeof state.center !== "number" || !Number.isFinite(Math.fround(state.center)) ||
      typeof state.width !== "number" || typeof state.invert !== "boolean") return false;
  const width = Math.fround(state.width);
  return Number.isFinite(width) && (state.fn === "LINEAR" ? width >= 1 :
    (state.fn === "LINEAR_EXACT" || state.fn === "SIGMOID") && width > 0);
}

function validRevision(value: unknown): value is Revision {
  const revision = value as Partial<Revision> | null;
  return !!revision && frameNumber(revision.clock) && revision.clock < Number.MAX_SAFE_INTEGER &&
    typeof revision.actor === "string" && /^[a-f0-9-]{36}$/u.test(revision.actor) &&
    validPresentation(revision.presentation);
}

function samePresentation(a: DisplayPresentation, b: DisplayPresentation): boolean {
  return a.file === b.file && a.frame === b.frame && a.center === b.center &&
    a.width === b.width && a.fn === b.fn && a.invert === b.invert;
}

/** The room name goes only through the verified popup handoff. */
export function connectDisplaySession(
  initial: DisplaySessionTicket | DisplayPresentation,
  apply: (presentation: DisplayPresentation) => void,
) {
  const actor = crypto.randomUUID();
  const joining = "room" in initial;
  const room = joining ? initial.room : crypto.randomUUID();
  let latest: Revision = joining ? initial.revision : { clock: 0, actor, presentation: initial };
  const channel = new BroadcastChannel("ocelli.display." + room);
  let closed = false;
  let painted = latest.presentation;
  const send = () => channel.postMessage({ version: 1, kind: "state", revision: latest });
  channel.onmessage = ({ data }) => {
    if (closed || data?.version !== 1) return;
    if (data.kind === "join") {
      send();
      return;
    }
    if (data.kind !== "state" || !validRevision(data.revision)) return;
    const next = data.revision;
    if (next.clock < latest.clock || (next.clock === latest.clock && next.actor <= latest.actor)) return;
    latest = next;
    apply(next.presentation);
  };
  if (joining) channel.postMessage({ version: 1, kind: "join" });

  return {
    ticket: (): DisplaySessionTicket => ({ room, revision: latest }),
    publish(presentation: DisplayPresentation): void {
      if (closed || !validPresentation(presentation) || samePresentation(presentation, painted)) return;
      painted = presentation;
      if (samePresentation(presentation, latest.presentation)) return;
      if (latest.clock >= Number.MAX_SAFE_INTEGER - 1) return;
      latest = { clock: latest.clock + 1, actor, presentation };
      send();
    },
    close(): void {
      closed = true;
      channel.close();
    },
  };
}
