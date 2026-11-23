// The AC24 decode instrument: counting the folder producer's actual
// VideoDecoder work from outside it.
//
// The seek bound of AC24 is not the median of fifty cached show commands.
// It is the median time of a fresh video producer decoding one whole group
// of pictures from its random access point, proved from the decoder's own
// traffic: exactly 30 `decode` inputs, exactly 30 closed output frames, and
// the presented frame reading identity 29. This module instruments the real
// producer by patching `VideoDecoder.prototype` and `VideoFrame.prototype`
// inside each worker the folder route starts, as that worker begins. No
// substitute decoder algorithm, no fake producer and no cached show command
// can produce the proof, and a count that is not exactly 30 and 30 is
// reported unavailable rather than turned into a figure.
//
// Patch coverage is not assumed. A worker that had already decoded before
// its patch landed simply records fewer calls, the exact-count proof then
// fails, and the repetition reports unavailable with its cause. The probe
// never runs during ordinary subject trials. It is armed only for the
// decode-30 repetitions, and only while a run owns the browser.

/** The decoder counts one attached worker scope reports. */
export function emptyDecodeCounts() {
  return { configured: 0, decode_calls: [], closed_outputs: 0, close_calls: 0 };
}

/** The script installed into each attached worker scope as it starts. It is
 * an invoked expression: `worker.evaluate` runs a string as an expression,
 * so the installation must execute here and answer with its own result. An
 * un-invoked function source would evaluate to a function and install
 * nothing. */
export const DECODE_PROBE_SCRIPT = `(() => {
  if (typeof VideoDecoder !== "function" || typeof VideoFrame !== "function" || self.__decodeProbe) {
    return self.__decodeProbe ? "already" : "absent";
  }
  const probe = { configured: 0, decode_calls: [], closed_outputs: 0, close_calls: 0 };
  self.__decodeProbe = probe;
  const configure = VideoDecoder.prototype.configure;
  VideoDecoder.prototype.configure = function (config) {
    probe.configured += 1;
    return configure.call(this, config);
  };
  const decode = VideoDecoder.prototype.decode;
  VideoDecoder.prototype.decode = function (chunk) {
    probe.decode_calls.push({ type: String(chunk.type), at: performance.now() });
    return decode.call(this, chunk);
  };
  const frameClose = VideoFrame.prototype.close;
  VideoFrame.prototype.close = function () {
    probe.close_calls += 1;
    const format = this.format;
    const coded = this.codedWidth;
    const result = frameClose.call(this);
    // A frame closed while its format was still readable is a produced
    // output frame. A second close of the same frame does not count again.
    if (format !== null || coded > 0) probe.closed_outputs += 1;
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

/**
 * The AC24 verdict for one decode-30 repetition, from the fresh producer's
 * own counts and the presented identity. The counts are accepted only when
 * the repetition bound them to a worker scope started after its release,
 * and the presented frame only when it was a new physical commit past that
 * release's watermark, so a retained frame from the previous producer can
 * never become the figure. The fresh source must start from a key chunk at
 * its random access point and configure its decoder once: those are the
 * probe's obtained observations about this producer, not source flags. A
 * proof that misses is a named refusal, never a figure.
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
  if (counts.configured !== 1) {
    return {
      status: "unavailable",
      reason: `the fresh producer configured its decoder ${counts.configured} times, not once`,
      inputs: counts.decode_calls.length, outputs: counts.closed_outputs,
    };
  }
  if (counts.decode_calls[0]?.type !== "key") {
    return {
      status: "unavailable",
      reason: `the fresh producer's first decode input was ${JSON.stringify(counts.decode_calls[0]?.type ?? null)}, not a key chunk at its random access point`,
      inputs: counts.decode_calls.length, outputs: counts.closed_outputs,
    };
  }
  const inputs = counts.decode_calls.length;
  const outputs = counts.closed_outputs;
  if (inputs !== 30 || outputs !== 30) {
    return {
      status: "unavailable",
      reason: `the fresh producer decoded ${inputs} inputs and closed ${outputs} output frames, not exactly 30 and 30`,
      inputs, outputs,
    };
  }
  if (presentedIdentity !== 29) {
    return {
      status: "unavailable",
      reason: `the presented frame read identity ${presentedIdentity}, not 29`,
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
