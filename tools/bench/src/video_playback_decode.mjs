// The AC24 decode instrument: counting the folder producer's actual
// VideoDecoder work from outside it.
//
// The seek bound of AC24 is not the median of fifty cached show commands.
// It is the median time of a fresh video producer decoding one whole group
// of pictures from its random access point, proved from the decoder's own
// traffic: the 30 pictures in the group and the next key frame to drain
// reordered output, exactly 30 closed group frames and visible identity 29.
// This module instruments the real
// producer by patching `VideoDecoder.prototype` and `VideoFrame.prototype`
// inside each worker the folder route starts, as that worker begins. No
// substitute decoder algorithm, no fake producer and no cached show command
// can produce the proof. Incomplete traffic reports an unavailable result.
//
// Patch coverage is not assumed. A worker that had already decoded before
// its patch landed records incomplete traffic and the repetition refuses. The probe
// never runs during ordinary subject trials. It is armed only for the
// cold-seek repetitions, and only while a run owns the browser.

export const COLD_SEEK_TARGET = 29;
const GROUP_PICTURES = COLD_SEEK_TARGET + 1;
// The production BrowserDecoder stamps the presentation index in seconds.
const TIMESTAMP_MICROSECONDS_PER_PICTURE = 1_000_000;

/** The script installed into each attached worker scope as it starts. It is
 * an invoked expression: `worker.evaluate` runs a string as an expression,
 * so the installation must execute here and answer with its own result. An
 * un-invoked function source would evaluate to a function and install
 * nothing. */
export const DECODE_PROBE_SCRIPT = `(() => {
  if (typeof VideoDecoder !== "function" || typeof VideoFrame !== "function" || self.__decodeProbe) {
    return self.__decodeProbe ? "already" : "absent";
  }
  const probe = { configured: 0, decode_calls: [], closed_outputs: 0, close_calls: 0, output_timestamps: [] };
  self.__decodeProbe = probe;
  const configure = VideoDecoder.prototype.configure;
  VideoDecoder.prototype.configure = function (config) {
    probe.configured += 1;
    return configure.call(this, config);
  };
  const decode = VideoDecoder.prototype.decode;
  VideoDecoder.prototype.decode = function (chunk) {
    probe.decode_calls.push({ type: String(chunk.type), at: performance.now(), timestamp: chunk.timestamp });
    return decode.call(this, chunk);
  };
  const frameClose = VideoFrame.prototype.close;
  const closedFrames = new WeakSet();
  VideoFrame.prototype.close = function () {
    probe.close_calls += 1;
    if (closedFrames.has(this)) return frameClose.call(this);
    closedFrames.add(this);
    let timestamp = null;
    try {
      if (this.format !== null || this.codedWidth > 0) timestamp = this.timestamp;
    } catch {
      // The frame was detached before the probe observed it.
    }
    const result = frameClose.call(this);
    if (timestamp !== null) {
      probe.closed_outputs += 1;
      probe.output_timestamps.push(timestamp);
    }
    return result;
  };
  return "installed";
})()`;

/** The read of one installed probe's counts. Copies the recorded arrays, so
 * a later worker-local mutation cannot change an already-read figure. */
const DECODE_COUNTS_READ_SCRIPT = `(() => {
  const probe = self.__decodeProbe;
  if (!probe) return null;
  return {
    configured: probe.configured,
    decode_calls: probe.decode_calls.slice(),
    closed_outputs: probe.closed_outputs,
    close_calls: probe.close_calls,
    output_timestamps: probe.output_timestamps.slice(),
  };
})()`;

/**
 * Arm the probe over one page: every worker the page starts is patched as
 * its execution begins, in attach order. Each scope keeps the actual Worker
 * object it was handed, never a position in the page's live worker array,
 * which reindexes when a worker closes: a closed scope reads its own last
 * counts and reports itself dead, and can never read another worker's
 * counters. Returns a per-scope reader so a repetition attributes its counts
 * to the fresh producer's own worker and never to a previous one, and a
 * dispose that removes the probe's own listeners.
 */
export async function attachDecodeProbe(page) {
  const scopes = [];
  const failures = [];
  const onWorker = (worker) => {
    const scope = {
      index: scopes.length,
      worker,
      counts: null,
      installed: false,
      dead: false,
      onClose: () => {
        scope.dead = true;
      },
    };
    scopes.push(scope);
    if (typeof worker.on === "function") worker.on("close", scope.onClose);
    worker.evaluate(DECODE_PROBE_SCRIPT).then((reply) => {
      scope.installed = reply === "installed" || reply === "already";
    }).catch((error) => {
      failures.push(`worker ${scope.index}: ${String(error?.message ?? error)}`);
    });
  };
  page.on("worker", onWorker);
  return {
    /**
     * The counts per worker scope, in the order the page started them. A
     * scope whose patch never reported installed is carried as null and
     * can never contribute counts. A dead scope carries its own last read,
     * or null when it never had one, with dead true.
     */
    async countsByScope() {
      const resolved = [];
      for (const scope of scopes) {
        if (!scope.installed) {
          resolved.push({ index: scope.index, counts: scope.counts, dead: scope.dead });
          continue;
        }
        if (!scope.dead) {
          try {
            scope.counts = await scope.worker.evaluate(DECODE_COUNTS_READ_SCRIPT);
          } catch (error) {
            scope.counts = null;
            failures.push(`worker ${scope.index} read failed: ${String(error?.message ?? error)}`);
          }
        }
        resolved.push({ index: scope.index, counts: scope.counts, dead: scope.dead });
      }
      return { scopes: resolved, failures: [...failures] };
    },
    /** Remove the probe's own page and per-worker listeners. */
    dispose() {
      if (typeof page.off === "function") page.off("worker", onWorker);
      for (const scope of scopes) {
        if (typeof scope.worker.off === "function") scope.worker.off("close", scope.onClose);
      }
    },
  };
}

/**
 * The AC24 trial's verdict over its repetitions. The median exists only
 * when every repetition proved the exact count, and the first failing
 * repetition's cause is carried when it does not.
 */
export function foldDecode30Trial(repetitions) {
  if (!Array.isArray(repetitions) || repetitions.length === 0) {
    return { status: "unavailable", reason: "no decode-30 repetition ran", median_ms: null };
  }
  const unproven = repetitions.find((repetition) => repetition.fold?.status !== "observed");
  if (unproven !== undefined) {
    return {
      status: "unavailable",
      reason: unproven.fold?.reason ?? "a repetition produced no verdict",
      median_ms: null,
      repetitions: repetitions.length,
    };
  }
  const sorted = repetitions.map((repetition) => repetition.fold.elapsed_ms).sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  const medianMs = sorted.length % 2 === 1 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
  return { status: "observed", median_ms: medianMs, repetitions: repetitions.length };
}

/** Every presentation identity in the first group must appear once, in
 * any order. The codec bridge stamps chunks with their presentation index.
 */
function completeGroup(timestamps) {
  return timestamps.length === GROUP_PICTURES && new Set(timestamps).size === GROUP_PICTURES &&
    timestamps.every((stamp) => {
      const picture = stamp / TIMESTAMP_MICROSECONDS_PER_PICTURE;
      return Number.isSafeInteger(stamp) && Number.isInteger(picture) && picture >= 0 && picture < GROUP_PICTURES;
    });
}

/** Accept the measured production cold seek only with fresh worker and
 * canvas evidence. The first configure opens the source and the second
 * follows the cold seek's decoder reset. The final key drains the target
 * group's outstanding output without consuming a second group.
 */
export function foldDecode30({ counts, presentedIdentity, elapsedMs, freshScope = false, newCommit = false }) {
  if (!freshScope) {
    return {
      status: "unavailable",
      reason: "the repetition did not bind its decode counts to a fresh worker scope, so they cannot be attributed to the producer that served it",
      inputs: null, outputs: null,
    };
  }
  if (!newCommit) {
    return {
      status: "unavailable",
      reason: "the presented frame was not a new physical commit, so a retained frame from the previous producer cannot be ruled out",
      inputs: null, outputs: null,
    };
  }
  if (counts === null) {
    return {
      status: "unavailable",
      reason: "the fresh producer's worker was never instrumented, so its decode counts are unknown",
      inputs: null, outputs: null,
    };
  }
  const inputs = counts.decode_calls.length;
  const outputs = counts.closed_outputs;
  const refuse = (reason) => ({ status: "unavailable", reason, inputs, outputs });
  if (counts.configured !== 2) {
    return refuse(`expected two decoder configurations for the cold seek, observed ${counts.configured}`);
  }
  if (inputs !== GROUP_PICTURES + 1 || outputs !== GROUP_PICTURES) {
    return refuse(`the fresh producer decoded ${inputs} inputs and closed ${outputs} output frames, expected ${GROUP_PICTURES + 1} and ${GROUP_PICTURES}`);
  }
  const first = counts.decode_calls[0], drain = counts.decode_calls[GROUP_PICTURES];
  if (first.type !== "key" || first.timestamp !== 0) {
    return refuse("the cold seek's first input must be the group key frame at identity 0");
  }
  if (drain.type !== "key" || drain.timestamp !== GROUP_PICTURES * TIMESTAMP_MICROSECONDS_PER_PICTURE) {
    return refuse("the reorder drain must be the next key frame at identity 30");
  }
  const group = counts.decode_calls.slice(0, GROUP_PICTURES);
  if (group.slice(1).some(({ type }) => type !== "delta") ||
      !completeGroup(group.map(({ timestamp }) => timestamp)) || !completeGroup(counts.output_timestamps)) {
    return refuse("the input and closed output frames did not prove the complete group identities");
  }
  if (presentedIdentity !== COLD_SEEK_TARGET) {
    return {
      status: "unavailable",
      reason: `the presented frame read identity ${presentedIdentity}, not ${COLD_SEEK_TARGET}`,
      inputs, outputs,
    };
  }
  if (!Number.isFinite(elapsedMs) || elapsedMs < 0) {
    return {
      status: "unavailable",
      reason: "the decode-30 elapsed time was not a finite observation",
      inputs, outputs,
    };
  }
  return { status: "observed", elapsed_ms: elapsedMs, inputs, outputs };
}
