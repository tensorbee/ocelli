import { localRoomChannel, type RoomChannel, type RoomChannelFactory } from "./remote-room.js";

export type AnnotationFrame = { readonly file: number; readonly frame: number };
export type AnnotationOperation = AnnotationFrame & {
  readonly id: string;
  readonly group: string | null;
};

type Replica = {
  publish(file: number, frame: number, id: string, group?: string): string | undefined;
  merge(encoded: string): boolean;
  free(): void;
};
export type AnnotationFactory = (actor: string) => Replica | undefined;

const VERSION = 1;
const MAX_OPERATION_CHARS = 32 * 1024;

function decode(encoded: unknown): AnnotationOperation | null {
  if (typeof encoded !== "string" || encoded.length > MAX_OPERATION_CHARS) return null;
  try {
    const record = JSON.parse(encoded) as Partial<AnnotationOperation> | null;
    return record && Number.isInteger(record.file) && Number.isInteger(record.frame) &&
      typeof record.id === "string" && (record.group === null || typeof record.group === "string")
      ? record as AnnotationOperation : null;
  } catch {
    return null;
  }
}

/** Attach an annotation subscriber only after the window opts in. */
export function connectSharedAnnotations(
  create: AnnotationFactory,
  room: string,
  admit: (record: AnnotationOperation) => boolean,
  apply: (record: AnnotationOperation) => void,
  openChannel: RoomChannelFactory = localRoomChannel,
) {
  const replica = create(crypto.randomUUID());
  if (!replica) return null;
  let channel: RoomChannel;
  try {
    channel = openChannel("ocelli.annotations." + room);
  } catch (error) {
    replica.free();
    throw error;
  }
  const wire = new Map<string, string>();
  let closed = false;
  function packet(operation: string) {
    return { version: VERSION, kind: "operation", operation };
  }
  function* replay() {
    for (const operation of wire.values()) yield packet(operation);
  }
  channel.onmessage = ({ data }) => {
    if (closed || data?.version !== VERSION) return;
    if (data.kind === "join") {
      if (channel.replay) channel.replay(replay());
      else for (const message of replay()) channel.postMessage(message);
    } else if (data.kind === "operation") {
      const record = decode(data.operation);
      if (!record || !admit(record) || !replica.merge(data.operation as string)) return;
      wire.set(record.id, data.operation as string);
      apply(record);
    }
  };
  channel.postMessage({ version: VERSION, kind: "join" });
  return {
    publish(record: AnnotationOperation): boolean {
      if (closed) return false;
      const encoded = replica.publish(record.file, record.frame, record.id, record.group ?? undefined);
      if (encoded === undefined || channel.postMessage(packet(encoded)) === false) return false;
      wire.set(record.id, encoded);
      return true;
    },
    close(): void {
      if (closed) return;
      closed = true;
      channel.close();
      replica.free();
      wire.clear();
    },
  };
}
