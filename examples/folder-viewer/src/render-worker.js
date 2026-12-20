/**
 * The folder viewer's render worker. F-202 Scope item 2, over the landed
 * render session exports of `crates/ocelli-wasm/src/session.rs` and
 * `canvas.rs`, reached through the leaf library modules and never through
 * `index.js`.
 *
 * The worker owns one OffscreenCanvas for the page lifetime, one lazy wasm
 * instance, one held MessageChannel port, and the F-231 frame cache. It
 * draws through the CPU raster on every tier: it never calls `resolvedTier`,
 * never requests an adapter and never opens a WebGL2 context on the normal
 * route, and it counts both attempts through one named wrapper each
 * (AC14). Samples never touch this file's own views: a transferred frame is
 * accepted by the landed `acceptTransferredFrame`, which builds its one view
 * inside `bulk.ts`. This worker constructs no view over wasm linear memory.
 *
 * ## The message contract, for the later page owner
 *
 * Page to render worker, on the Worker postMessage channel. Every message
 * is an options object whose own keys must be exactly the kind's list,
 * refused the F-230 way (`refuseUnknownOptions`) otherwise. `id` is the
 * page's correlation id, a non-negative safe integer, echoed on every
 * correlatable reply.
 *
 *   stage    { kind, id, canvas?, width?, height?, dpr?, port?,
 *              probeAdapter?, decode?, testTrap? }
 *   commands { kind, id, generation, intent, buffer,
 *              interpolation?, interpolationGeneration?, filter? }
 *   show     { kind, id, generation, frame }
 *   settle   { kind, id, frame, intent, refine? }
 *   ecg-view { kind, id, generation, intent, frame:0, view, readout, caliper }
 *   resize   { kind, id, generation, intent, frame:0, width, height, dpr, view }
 *   status   { kind, id }
 *   release  { kind, id, generation }
 *
 * `commands`, `show` and `release` carry the render `generation` and, for
 * `commands`, the render `intent` captured from the worker's own replies
 * when the page prepared the message. The worker checks them against its
 * current source and intent before anything is applied or retired, so an
 * old source's or an older intent's control cannot mutate a newer one.
 * A batch that also carries F-246's `interpolation` and
 * `interpolationGeneration`, present or absent together, applies its packed
 * buffer, calls the raster's interpolation setter and publishes once through
 * the owned canvas; `publishInterpolationTrial` below owns that trial's
 * commit and recovery.
 * There is no unowned fallback: a message without its captured ownership is
 * refused. `id` is an arbitrary correlation, never an ownership token, and
 * its numeric order is immaterial.
 *
 * `release` extends the plan's eight-kind list by one kind: the plan's own
 * release row ("release_series on the render session") needs an explicit
 * page-to-render signal, and no existing kind carries it. It is disclosed in
 * the slice handoff.
 *
 * `stage` is the explicit bind and replace lifecycle. The first stage with a
 * `canvas` performs the one lazy instance load, binds the canvas exactly
 * once with `bindCpuCanvas`, sets the 128 MiB frame cache budget once, and
 * activates the source phase. `port`, a MessagePort, is allowed only while
 * no port is bound; a port-only bootstrap (a stage with a port and no
 * canvas) binds it and imports nothing. Every later stage without a canvas
 * is the explicit replacement marker: the old source's cached series and
 * kept records drop (`releaseSeries`), publication state clears, and the
 * generation bumps. A stage with a canvas after the bind is refused, because
 * a canvas binds once per spawn and a spawn is the page's replacement path.
 * Every activating stage, the first bind included, carries `decode`: the
 * decode generation the page declares for the source it is activating. An
 * activating stage without it is refused, because port facts could not be
 * validated against any ownership binding. `probeAdapter` is the AC14
 * test-only positive control: a stage message that sets it to true runs
 * `probeAdapterOnce()`, which makes one request through the counted
 * adapter wrapper beside the stage's own handling. No production path
 * sends it.
 *
 * `commands` is the one packed selection transport (HLD 24, F-202 AC12).
 * The page packs at most 64 commands into one ArrayBuffer with the landed
 * `packCommands` for the session's viewport id 1 and sends it, transferred,
 * once per animation-frame batch. The worker never repacks page JSON
 * command objects and builds no semantic validator beside the native one:
 * it reads only the packed record headers, to count the batch, to cap it at
 * the viewport's MAX_COMMANDS, and to check the applied count the core
 * reports, then hands the page's exact bytes to the landed `writeCommands`
 * over the landed `sessionCommandSink`. The core's own command parser
 * stays the only semantic validator, and its apply stays transactional: a
 * batch whose applied count disagrees with the counted batch refuses the
 * message and keeps the drawn frame.
 *
 * A packed batch that arrives before the source's first facts record is
 * admitted only if it owns the current source and intent, and then kept for
 * the replay that runs when the first stack installs. That replay is
 * internal execution of already-admitted same-source history, not receipt
 * of a new envelope, so it does not re-check the historical intent. On the
 * unconfigured viewport a `Scroll`'s selection cannot take effect, while
 * camera and presentation setters are absolute and can: the replay is the
 * explicit exception to one application per batch, and it is idempotent for
 * the absolute setters.
 *
 * `show` is the one routing path's selection step: it first retires the
 * current publication authority and any outstanding miss, then answers
 * residency. A frame whose facts are not kept, or whose cache query misses,
 * is answered with `resident: false` so the page requests the decode from
 * the decode worker, and the miss is recorded as an immutable association
 * (page correlation id, frame, intent, bound decode source). A resident hit
 * is answered from the kept per-frame facts with no second decode and no
 * second commit, and retires any older miss.
 *
 * `settle` is the one publication authorization. It names the shown frame
 * and carries `intent`, the worker-issued intent token the facts relay for
 * that publication carried. The echoed page id and the frame index alone
 * authorize nothing: a settle that does not own the exact current frame,
 * intent and source generation is refused before any publisher export, so
 * a superseded show's settle, or a settle for a frame number a replaced
 * source reused, can never publish and can never apply a stale window as
 * part of a publication. A settle that owns the current publication
 * publishes through the publisher the committed record's kind selects:
 * `publishCpuCanvas` for monochrome, `publishCpuColor(1)` for interleaved
 * RGB. `refine: true` asks for the interaction publish of a monochrome
 * frame (`publishCpuInteraction`); a colour frame has no interaction
 * publisher and still publishes `publishCpuColor(1)`. A settle for any
 * other frame is refused and the drawn frame is kept, so no unwindowed or
 * ambiguous frame is ever published. Publishing retains the publication
 * authority: owned commands plus a matching refine or final settle repaint
 * the shown frame with no new decode and no resident reinstall, until a
 * newer show, a replacement stage or a release retires it.
 *
 * ## Source and intent ownership
 *
 * Two worker-issued tokens bind the handshakes, so a stale page message
 * cannot act on a newer source:
 *
 *   generation  the render source generation, bumped once per activating
 *               stage and carried by every successful status and facts
 *               reply. Every
 *               `commands`, `show` and `release` envelope carries the
 *               generation captured when it was prepared, and the worker
 *               checks it against the current generation before the batch's
 *               first native application or before anything is retired.
 *   intent      the publication intent, bumped once per activating stage
 *               and once per show, carried by every successful status and
 *               facts reply.
 *               The stage status returns it, so the page can own its first
 *               packed batch before any frame has been shown. Every
 *               `commands` envelope carries the intent captured with its
 *               buffer, and the worker checks it against the current intent
 *               before the first native application. `show` creates the
 *               next intent; it carries no intent of its own. Intent values
 *               are never reused and the counter never wraps: exhaustion is
 *               a named refusal. The page echoes the intent on settle.
 *
 * A `commands` batch admitted while it owned the current source and intent
 * stays admitted: a later show may have advanced the intent since, and the
 * pre-stack replay does not re-check that historical intent as if it were
 * new input. Source replacement clears the admitted history.
 *
 * Each show's miss owns an immutable association: the page's correlation
 * id, the frame, the show's intent and the bound decode source. Frame
 * decode requests use the odd decode-channel id `2 * intent + 1`; the page
 * sends it as the decode message's `id` and the decode worker echoes it.
 * Stage, status and the page's other decode RPCs use unique even ids from
 * the page's own allocator, so the two namespaces cannot collide. Before
 * any configure or commit the worker requires a port facts reply to match
 * the current miss's derived id, expected frame and bound decode source. A
 * reply that does not match, including one whose show a newer show or a
 * resident hit has retired, is dropped whole: it commits nothing, touches
 * no current publication and reports no failure as the current page
 * request's. A raw facts envelope qualifies for error routing, before any
 * schema refusal translation, by its own correlation id being exactly the
 * current miss's derived odd id: that qualification authorizes routing a
 * refusal to the miss's stored page show id and nothing else, never a
 * native configure, commit or publication. The paired frame is consumed
 * before strict validation, so a malformed current envelope cannot leave
 * an invalid pair behind, and the miss is preserved for a sound retry. A
 * facts envelope whose raw id is missing, invalid or matches no current
 * miss is silently ignored whole, with the frame that FIFO preceded it: no
 * refusal arrives for it at all. A malformed frame message, or any other
 * unqualified port message, is refused with no id at all, and its refusal
 * retires the FIFO-held buffer: frame messages carry no RPC id by
 * contract, and a raw decode id is never echoed into the page's namespace.
 * Facts relays and current failures map back to the stored page show
 * correlation id, never into the decode id
 * namespace. A decode failure
 * that arrives directly on the decode Worker channel carries no generation
 * and cannot be translated here: the page keeps the channel-local
 * association from the odd id to its show and routes it itself.
 *
 * The decode side has its own independent generation, bumped once per
 * successful decode body stage; a failed decode stage and its retry
 * legitimately desynchronize it from the render generation, so the two are
 * never compared. Instead, each activating stage carries `decode`, the
 * decode generation the page declares for the source it is activating, and
 * the worker validates every port facts record against that binding, as
 * part of the miss match, before any stack configure, commit or relay.
 *
 * The worker serializes every message, page and port, through one operation
 * queue, so the page's batches apply in order and a replacement can never
 * interleave with the old source's work.
 *
 * Render worker to page, always plain data, never an ArrayBuffer and never
 * a transfer list:
 *
 *   status { kind, id, ok, bound, staged, poisoned, generation, intent,
 *            dropped, counters }                  the status and release
 *                                                replies: `intent` is the
 *                                                current worker-issued
 *                                                publication intent, so the
 *                                                activating stage bootstraps
 *                                                the page's first owned
 *                                                batch
 *   status { kind, id, ok, resident: false, frame, intent, generation,
 *            dropped }                    a show miss: decode this frame
 *                                         under the odd id 2 * intent + 1
 *   status { kind, id, ok, published, intent, generation, dropped }
 *                                          a settle that published:
 *                                          `intent` is the retained
 *                                          publication's own intent, never
 *                                          a minted one
 *   status { kind, ok: false, code, id?, generation?,
 *            interpolationGeneration?, previousInterpolation? }
 *                                          a refusal reply, `id` present
 *                                          when the message was well formed
 *                                          enough to correlate. F-246's
 *                                          interpolation trial refusals
 *                                          also carry the current source
 *                                          generation, the failed trial's
 *                                          interpolation generation and,
 *                                          when the trial was terminal and
 *                                          the worker restored it, the
 *                                          previous mode
 *   facts  { kind, id, frame, facts, intent, generation, via }
 *                                          via "decode": relayed only after
 *                                          the render commit succeeded, `id`
 *                                          is the stored page show
 *                                          correlation id; via "resident":
 *                                          the stored record of a resident
 *                                          hit. `intent` is the
 *                                          publication intent token the
 *                                          page echoes on settle.
 *   trap   { kind, code, recorded? }       a wasm trap, permanently
 *                                          poisoned. `recorded` carries the
 *                                          panic record's own location line
 *                                          and is present only when a
 *                                          record was read and the served
 *                                          glue exports
 *                                          panic_probe_trigger, the
 *                                          test-only probe build
 *
 * Only the render worker's `facts` relay authorizes paint: the page settles
 * from it, and the worker publishes only on that settle. The decode
 * worker's own page-channel facts arrive separately and authorize nothing
 * here.
 *
 * Decode worker to render worker, on the bound port, in the landed decode
 * worker's own shapes and FIFO order:
 *
 *   frame { kind, frameId, buffer, meta }  with the transfer list [buffer],
 *                                          the exact landed `FrameMessage`
 *   facts { kind, id, frame, facts, generation }
 *                                          the association for the frame
 *                                          just sent, `id` the odd decode
 *                                          id the page derived
 *
 * The worker pairs each frame with the facts that follow it, once the
 * facts pass the current miss match. The first accepted record of a source
 * phase configures the stack at full width with the landed `writeStack`:
 * one key per frame, the record's series u64, the handoff's numeric
 * instance id, the frame index 0..frames-1. The returned epoch governs
 * every residency query and every commit. A later record that contradicts
 * the installed stack's series or width is refused `attribute`. The commit
 * itself rides `acceptTransferredFrame` with the record's content, extent
 * and the frame's own stack index, so the cached-frame route commits at
 * the selection the page's packed batches applied, with the admitted
 * pre-stack batches replayed first.
 *
 * ## Codes
 *
 * A refusal reply's `code` is one of the landed shell `OcelliErrorCode`
 * values (UnknownOption, InvalidOptions, InvalidValue, AllocationRefused,
 * CommitRefused, LengthMismatch, ExportUnavailable, CoreLoadFailed), one of
 * the stable native codes this worker raises itself (`staged`, a request
 * that needs a source phase with none active, and `attribute`, a facts
 * record that failed its validation), `frame` for a port pairing failure,
 * or the fallback `decode` for an
 * unexpected non-Ocelli failure, the same fallback name the decode worker
 * uses so the page keeps one unknown-failure code across both workers. The
 * one wrapped-worker exhaustion, a publication intent beyond the u32 bound,
 * is refused `AllocationRefused` rather than ever reusing or wrapping a
 * value. No UID, no exception text and no record content is ever echoed.
 *
 * ## The counters
 *
 * `navigator.gpu.requestAdapter` is named only inside
 * `countedRequestAdapter`, and the WebGL2 attempt kind only inside the one
 * counted `getContext` wrapper installed on this realm's OffscreenCanvas
 * prototype. Both counters are this module's own bindings: production runs
 * one module evaluation per worker realm, and the named probe
 * `self.__ocelliWorkerCounters()` returns a plain copy of them (AC14). The
 * normal route calls neither, so both read zero, and the status replies
 * carry them.
 *
 * ## The trap
 *
 * Every wasm export call is wrapped. A `WebAssembly.RuntimeError` reads the
 * panic record through the two integers cached at instantiation, with no
 * further export call, posts the plain numeric trap code, and poisons this
 * worker permanently: every later message, page or port, is answered with
 * the same trap and no export call. No release runs after a trap. Recovery
 * is owner respawn. Under arming only, when the served glue exports
 * `panic_probe_trigger` and a record was read, the reply that reports the
 * trap also carries the record's location line as `recorded`, so a reader
 * can tell a read record from the fallback reply, which posts the same code
 * with nothing read. Every later answer posts the plain code alone.
 * Production glue never exports the probe, so the production reply keeps
 * the plain shape.
 *
 * ## The event ring
 *
 * The ring is drained with the landed `drain_events` copy once per applied
 * batch and on a bounded timer fallback that only drains, never draws. The
 * drained bytes are the glue's own return value; they are read immediately,
 * by index, into the plain unsigned dropped count, the header's own u32, and
 * never stored. `dropped` rides
 * every successful status reply.
 */

const BULK_URL = "/lib/ocelli-core/bulk.js";
const FRAME_CACHE_URL = "/lib/ocelli-core/frame-cache.js";
const COMMANDS_URL = "/lib/ocelli-core/commands.js";
const GENERATED_URL = "/lib/ocelli-core/generated.js";
const LOAD_URL = "/lib/ocelli-core/load.js";
const PANIC_URL = "/lib/ocelli-core/panic.js";
const OPTIONS_URL = "/lib/ocelli-core/options.js";
const ERROR_URL = "/lib/ocelli-core/ocelli-error.js";
// F-265: the native source disposition selects a distinct single-record
// waveform route. The existing FIFO/intent/source tokens still own every
// publication. Only the shared leaf parses/prepares/draws/reads that wire,
// and only plain bounded metadata/results leave for the page.
const WAVEFORM_URL = "/lib/ocelli-core/waveform.js";
const GLUE_URL = "/lib/ocelli-wasm/ocelli_wasm.js";

/** The bind session's viewport id: `new_bind_session` builds
 * `StackViewport::try_identity(1)` for every non-video build. */
const VIEWPORT_ID = 1;
/** The approved frame cache budget, set once at the bind. */
const FRAME_BUDGET_BYTES = 128 * 1024 * 1024;
/** The viewport's own per-batch cap, `commands.rs` MAX_COMMANDS. */
const MAX_BATCH_COMMANDS = 64;
/** `publishCpuColor`'s interleaved-native-RGB photometric code. */
const COLOUR_PHOTOMETRIC = 1;
/** The bounded fallback drain period. The timer only drains. */
const RING_TIMER_MS = 250;

const U32_MAX = 0xffff_ffff;
const U64_MAX = 0xffff_ffff_ffff_ffffn;
/** `writeStack`'s own key-count bound. */
const STACK_KEY_LIMIT = 4194304;
const ICC_KIND_MIN = 1;
const ICC_KIND_MAX = 15;

// Install the receiver before the first top-level await. Messages can
// arrive while the leaf imports are pending. Keep their transferred bodies
// and ports in this FIFO until all module state has been initialized.
let startDispatch;
let tail = new Promise((resolve) => { startDispatch = resolve; });
self.onmessage = (event) => {
  tail = tail.then(() => dispatch(event.data)).catch(() => {});
};

// The leaf modules load at worker start, before dispatch: the refusal
// vocabulary itself is theirs, so an unknown first message must still be
// refused by name. The wasm instance is different, one lazy instance on the
// first canvas stage through the landed `loadCore`.
const [
  bulkModule,
  frameCacheModule,
  commandsModule,
  generatedModule,
  loadModule,
  panicModule,
  optionsModule,
  errorModule,
] = await Promise.all([
  import(/* @vite-ignore */ BULK_URL),
  import(/* @vite-ignore */ FRAME_CACHE_URL),
  import(/* @vite-ignore */ COMMANDS_URL),
  import(/* @vite-ignore */ GENERATED_URL),
  import(/* @vite-ignore */ LOAD_URL),
  import(/* @vite-ignore */ PANIC_URL),
  import(/* @vite-ignore */ OPTIONS_URL),
  import(/* @vite-ignore */ ERROR_URL),
]);

const { COMMAND_ID, COMMAND_PAYLOAD_BYTES } = generatedModule;
const { EVENT_HEADER_BYTES, EVENT_RING_DROPPED_OFFSET } = generatedModule;

/** The per-kind own-key allowlists. Anything else is refused the F-230 way. */
const REQUEST_KEYS = {
  stage: ["kind", "id", "canvas", "width", "height", "dpr", "port", "probeAdapter", "decode", "sourceKind", "testTrap",
    "mask"],
  // F-247. `mask` is the optional flag-only form of the presentation-mask
  // accept, independent of the `interpolation` pair: a batch may carry
  // either, both or neither. A mask-only batch carries an empty command
  // buffer.
  commands: ["kind", "id", "generation", "intent", "frame", "buffer", "interpolation",
    "interpolationGeneration", "mask", "filter"],
  show: ["kind", "id", "generation", "frame"],
  settle: ["kind", "id", "frame", "intent", "refine"],
  capture: ["kind", "id", "generation", "intent", "frame", "revision", "width", "height", "provenance"],
  "cancel-capture": ["kind", "id", "generation"],
  "ecg-view": ["kind", "id", "generation", "intent", "frame", "view", "readout", "caliper"],
  resize: ["kind", "id", "generation", "intent", "frame", "width", "height", "dpr", "view"],
  status: ["kind", "id"],
  release: ["kind", "id", "generation"],
};

/** The landed decode worker's two port message shapes, this worker's input
 * contract. Anything else is refused. F-247: a masked frame carries one
 * more own field, `mask`, the wire buffer the session accepts after the
 * frame commit, and an unmasked frame omits the field whole. F-300: a
 * frame whose facts name a VOI LUT Sequence item (window source 5) carries
 * `voiLut`, the item's wire, the same way. */
const PORT_FRAME_KEYS = ["kind", "frameId", "buffer", "meta", "mask", "voiLut"];
const PORT_FACTS_KEYS = ["kind", "id", "frame", "facts", "aspect", "generation"];
const HANDOFF_META_KEYS = ["series", "instance", "frame", "bytes"];

/** The packed record's payload length by command id, from the generated
 * tables. The worker reads only record headers; the payload bytes stay the
 * native parser's to validate. */
const PACKED_PAYLOAD_BYTES = {};
for (const name of Object.keys(COMMAND_ID)) {
  PACKED_PAYLOAD_BYTES[COMMAND_ID[name]] = COMMAND_PAYLOAD_BYTES[name];
}

/** The glue namespace and the instance exports. Null until the bind. */
let glue = null;
let instanceExports = null;
/** The panic record's two integers, cached once at instantiation. HLD 23. */
let panicPtr = 0;
let panicLen = 0;

/** The landed adapters, built once at instantiation. */
let stackAdapter = null;
let bulkSinkAdapter = null;
let commandSinkAdapter = null;
// One synchronous operation context reused by the one native command sink.
let frameCommandContext = null;
let cacheAdapter = null;

let boundPort = null;
let canvasBound = false;
let boundCanvas = null;
let canvasRevision = 0;
let canvasPublication = null;
let canvasPublicationSettled = false;
let canvasPublicationWidth = 0;
let canvasPublicationHeight = 0;
let pendingCapture = null;
/** F-247. The wasm export that accepts the displayed frame's presentation
 * mask, or null when the loaded glue lacks it. Detected at instantiation
 * like the two cached-frame routes. */
let maskAccept = null;
/** F-300. The guarded VOI LUT accept, or null when the loaded glue lacks
 * it. Detected at instantiation like the mask accept. */
let voiLutAccept = null;
/** F-247. Whether the drawn frame applies its accepted mask. The page's
 * toggle owns the flag, sent on the commands envelope's `mask` field, and
 * the default is the page's own default, on. Each applied flag-only accept
 * assigns it, so a fresh frame's own mask accept carries the flag the page
 * last set, and toggling overlays off keeps a non-resident frame unmasked
 * too (review pass 1, D2). Review pass 2, D1: the activating stage also
 * carries the page's flag, and every remote frame's first replay repeats
 * it, so the record matches the toggle with no press on this pair at all. */
let maskEnabled = true;
let waveformContext = null;
let waveformModule = null;
let sourceKind = null;
let heldWaveform = null;
let waveformTerminal = false;
let sourceActive = false;
let poisoned = false;
// A failed canvas cohort is quiescent, independently from a native Rust trap.
let canvasFaulted = false;
/** Source generation, bumped once per activating or replacing stage. */
let generation = 0;
/** The decode generation this source phase owns, as the page declared it on
 * the activating stage. Port facts validate against it before anything is
 * configured, committed or relayed. Never compared with `generation`: the
 * two counters are independent and a failed decode stage with its retry
 * legitimately desynchronizes them. */
let ownedDecodeGeneration = null;
/** The publication intent, bumped once per activating stage and once per
 * show. Values are never reused. A settle must carry the intent the facts
 * relay carried for the exact pending publication. */
let intent = 0;
/** The outstanding miss association, created by a show that answered
 * `resident: false`: the page's correlation id, the frame, the show's
 * intent and the bound decode source. It is immutable from creation and
 * retired only by a newer show, a resident hit, a replacement stage, a
 * release, a trap, or its own satisfied response. */
let outstandingMiss = null;
/** The installed stack's epoch, width and series identity. */
let sourceReady = false;
let stackEpoch = 0;
let stackSeries = null;
let stackFrames = 0;
/** The kept parsed facts, keyed by frame index, for the source lifetime. */
const keptFrames = new Map();
/** The frame buffer held until its facts message pairs with it. */
let pendingBuffer = null;
/** The current publication authority: the shown frame, its facts, the
 * intent and the source generation that own it. A settle that owns it
 * publishes and retains it, so owned commands plus a matching refine or
 * final settle repaint the shown frame with no new decode and no resident
 * reinstall. Only a newer show, a replacement stage, a release, a trap or
 * a newer publication retires it. */
let publication = null;
/** The last interpolation this worker published successfully, with the
 * envelope generation that carried it, F-246. Null before the first mode
 * batch publishes, where the raster's own default is nearest. A source
 * replacement clears it, because the next source's selection belongs to the
 * page's own first mode batch. */
let interpolationPublished = null;
let activeFilter = 0;
/** The interpolation trial the raster holds but has not published, F-246.
 * A canvas failure leaves it here, so the next publish retries the same
 * trial with the same generation; a terminal refusal cancels it. */
let interpolationTrial = null;
/** Page-packed batches admitted before the first stack install. The native
 * viewport has no stack yet, so a Scroll's selection cannot take effect
 * while camera and presentation setters can; their exact bytes are
 * re-applied once the stack installs. Admission happened under the intent
 * current at receipt: the replay is internal execution of that admitted
 * same-source history, not a new envelope, and re-checks nothing. */
let preStackBatches = [];
/** The ring's cumulative dropped count, read at each drain. */
let droppedEvents = 0;
let ringTimerHandle = null;
let lastTrapCode = 0;

/**
 * The two attempt counters are this module's own bindings. Production runs
 * one module evaluation per worker realm, so no realm state is needed, and
 * the named probe below returns a plain copy (AC14).
 */
let adapterRequests = 0;
let webglContextAttempts = 0;
// AC6's counted cache releases. One increment per completed release_series
// call the worker makes, read in the worker like the adapter counters.
let cacheReleases = 0;

/** One serialized operation queue. A stage, a show, a settle or a port
 * commit runs to completion before the next message is dispatched, so a
 * replacement can never interleave with the old source's work and the
 * page's batches are applied in order. */


function post(message) {
  self.postMessage(message);
}

/**
 * Call one wasm export through the trap guard.
 *
 * A `WebAssembly.RuntimeError` reads the panic record with the cached
 * integers and no further export call, posts the plain code, poisons this
 * worker and rethrows. Every other error propagates to the operation's own
 * refusal handling. The cached integers outlive the trap, because a cached
 * pointer stays correct and only a cached view would detach.
 */
function guarded(name) {
  const fn = glue[name];
  return (...args) => {
    if (canvasFaulted) throw "waveform-record";
    if (poisoned) {
      throw new TrapSignal();
    }
    try {
      return fn(...args);
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) {
        takeTrap();
      }
      throw error;
    }
  };
}

/** A trap marker thrown by the export guard once the instance is poisoned. */
class TrapSignal extends Error {}

/**
 * The required-export read with own-property detection. An absent required
 * export is a named refusal, never an undefined call, and the detection is
 * the read itself: a module namespace that refuses unknown reads is not
 * probed with a broad catch.
 */
function requireExport(name) {
  if (glue === null || !Object.hasOwn(glue, name) || typeof glue[name] !== "function") {
    throw invalid("ExportUnavailable", `the render glue has no ${name} export`);
  }
  return guarded(name);
}

/** Poison the instance. No export is called here, ever. */
function takeTrap() {
  poisoned = true;
  const record =
    instanceExports === null
      ? null
      : panicModule.readPanicRecord(instanceExports, panicPtr, panicLen);
  lastTrapCode =
    record === null ? panicModule.PANIC_FALLBACK_CODE : record.code;
  // The source, its cache entries and its kept records are gone by design
  // with the instance. The bookkeeping is dropped without an export call.
  sourceActive = false;
  sourceReady = false;
  heldWaveform = null;
  waveformTerminal = false;
  sourceKind = null;
  pendingBuffer = null;
  publication = null;
  canvasPublication = null;
  pendingCapture = null;
  outstandingMiss = null;
  preStackBatches = [];
  keptFrames.clear();
  stackEpoch = 0;
  stackSeries = null;
  stackFrames = 0;
  disarmRingTimer();
  // Under arming only, the reply carries what only a read record holds:
  // the record's own location line. The probe build's glue exports
  // panic_probe_trigger and production glue never does, so the production
  // reply keeps its documented shape, and the AC25 and AC26 browser cases
  // can tell a record the worker read from the fallback reply, which posts
  // the same code with nothing read.
  const reply = { kind: "trap", code: lastTrapCode };
  if (record !== null && glue !== null && Object.hasOwn(glue, "panic_probe_trigger")) {
    reply.recorded = record.location;
  }
  post(reply);
}

/**
 * The one lazy wasm instance, on the first canvas stage.
 *
 * `loadCore` keeps one instance per realm and maps a load failure to the
 * shell's `CoreLoadFailed`. The panic hook is installed before anything
 * else, then the record's two integers are cached and never read again, the
 * landed adapters are built over guarded exports, and the approved cache
 * budget is set once.
 */
async function ensureInstance() {
  await loadModule.loadCore(async () => {
    if (glue === null) {
      glue = await import(/* @vite-ignore */ GLUE_URL);
    }
    let exports;
    try {
      exports = await glue.default();
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) {
        takeTrap();
      }
      throw error;
    }
    instanceExports = exports;
    if (Object.hasOwn(glue, "install_panic_hook") && typeof glue.install_panic_hook === "function") {
      guarded("install_panic_hook")();
    }
    panicPtr = guarded("panic_record_ptr")();
    panicLen = guarded("panic_record_len")();
    const alloc = requireExport("alloc");
    const bulkTicket = requireExport("bulk_ticket");
    const releaseBulk = requireExport("release_bulk");
    stackAdapter = {
      memory: instanceExports.memory,
      alloc,
      bulk_ticket: bulkTicket,
      release_bulk: releaseBulk,
      configure_stack: requireExport("configure_stack"),
    };
    const bulkExports = {
      memory: instanceExports.memory,
      alloc,
      bulk_ticket: bulkTicket,
      release_bulk: releaseBulk,
      commit_frame: requireExport("commit_frame"),
    };
    // The two cached-frame routes are own-property detected, so a module
    // without them answers the landed ExportUnavailable refusal from
    // `sessionBulkSink` instead of an undefined call.
    if (Object.hasOwn(glue, "commit_selected_frame") && typeof glue.commit_selected_frame === "function") {
      bulkExports.commit_selected_frame = guarded("commit_selected_frame");
    }
    if (Object.hasOwn(glue, "commit_cached_frame") && typeof glue.commit_cached_frame === "function") {
      bulkExports.commit_cached_frame = guarded("commit_cached_frame");
    }
    // F-247. Own-property detected like the cached-frame routes.
    if (Object.hasOwn(glue, "accept_presentation_mask") && typeof glue.accept_presentation_mask === "function") {
      maskAccept = guarded("accept_presentation_mask");
    }
    // F-300. Own-property detected like the mask accept. A glue without it
    // refuses a window source 5 frame by name and draws nothing.
    if (Object.hasOwn(glue, "accept_voi_lut") && typeof glue.accept_voi_lut === "function") {
      voiLutAccept = guarded("accept_voi_lut");
    }
    bulkSinkAdapter = bulkModule.sessionBulkSink(bulkExports);
    const applySelection = requireExport("apply_commands");
    const applyFrame = Object.hasOwn(glue, "apply_frame_commands_with_aspect")
      && typeof glue.apply_frame_commands_with_aspect === "function"
      ? guarded("apply_frame_commands_with_aspect") : null;
    const releaseSeries = requireExport("release_series");
    commandSinkAdapter = commandsModule.sessionCommandSink({
      memory: instanceExports.memory,
      alloc,
      bulk_ticket: bulkTicket,
      release_bulk: releaseBulk,
      apply_commands: (ticket, len) => {
        const frame = frameCommandContext;
        if (frame === null) return applySelection(ticket, len);
        if (applyFrame === null) throw invalid("ExportUnavailable", "the render glue lacks the frame aspect transaction");
        return applyFrame(ticket, len, frame.frame, frame.epoch, frame.facts.content,
          frame.facts.columns, frame.facts.rows, frame.aspect.rowStep, frame.aspect.columnStep);
      },
    });
    cacheAdapter = {
      set_frame_budget: requireExport("set_frame_budget"),
      frame_resident: requireExport("frame_resident"),
      show_resident: requireExport("show_resident"),
      // AC6's counted release. The ring's own cache.released row reaches
      // only this worker's drain_events copy, and drainRing reads the
      // drained bytes' dropped count and discards the rows, so the event
      // never reaches the page or any state the suites can read (slice V4,
      // N3). The observation stays this wrapper: one increment per completed
      // release_series call on the dropped source's cache, read through
      // Worker.evaluate like the adapter counters (review pass 1, D2), never
      // a status field. The export resolves once here, so a glue without it
      // refuses the stage at setup and never reaches a release, and the
      // count moves only after the call returns (slice V4, S1).
      release_series: (...args) => {
        const released = releaseSeries(...args);
        cacheReleases += 1;
        return released;
      },
      request_frame_pressure: requireExport("request_frame_pressure"),
    };
    frameCacheModule.setFrameBudget(cacheAdapter, FRAME_BUDGET_BYTES);
  });
}

function invalid(code, message) {
  return new errorModule.OcelliError(code, message);
}

/**
 * F-247. The flag-only form of the mask accept, ticket 0: the session flips
 * the enable flag and invalidates the raster, with no bytes re-sent and no
 * slot consumed. 1 applied, 0 refused as stale.
 */
function acceptPresentationMaskFlagOnly(enable, current) {
  if (maskAccept === null) {
    throw invalid("ExportUnavailable", "the render glue lacks the presentation-mask accept");
  }
  return maskAccept(0, 0, enable, current.frame, stackEpoch, current.facts.content);
}

/**
 * F-247. Copy the held mask wire into the session's bulk slot and accept it
 * for the just-committed frame, the same ticketed shape
 * `acceptTransferredFrame` commits frames by. The export answers 1 when the
 * mask was accepted or applied, 0 when the identity is stale, 2 when the
 * mask's wire form is refused and 3 when the wire's length is not the
 * outstanding allocation's, each outcome its own code (review pass 2, N4).
 * Every answer below 1 leaves the just-committed frame unmasked. The slot
 * is released on any answer below 1, so a refusal never strands the
 * outstanding allocation.
 */
function acceptPresentationMask(buffer, enable, frame, content) {
  if (maskAccept === null) {
    throw invalid("ExportUnavailable", "the render glue lacks the presentation-mask accept");
  }
  const len = buffer.byteLength;
  const ptr = bulkSinkAdapter.alloc(len);
  if (ptr === 0) {
    throw invalid("AllocationRefused", "allocation refused");
  }
  const ticket = bulkSinkAdapter.allocationTicket?.() ?? 0;
  try {
    // Build the view AFTER the allocation. Use it immediately. Let it go.
    new Uint8Array(instanceExports.memory.buffer, ptr, len).set(new Uint8Array(buffer));
    const code = maskAccept(ticket, len, enable, frame, stackEpoch, content);
    if (code !== 1) bulkSinkAdapter.releaseAllocated?.(ticket);
    return code;
  } catch (error) {
    bulkSinkAdapter.releaseAllocated?.(ticket);
    throw error;
  }
}

/**
 * F-300. Copy the held VOI LUT wire into the session's bulk slot and accept
 * it for the just-committed frame, the mask accept's ticketed shape. The
 * export answers 1 installed or unchanged, 0 stale, 2 when the wire is
 * refused and 3 when its length is not the outstanding allocation's. The
 * slot is released on any answer other than 1. The session keeps the
 * accepted table on the frame's cache entry, drops any installed table at
 * the next commit or show of a frame without one, and reinstalls it on a
 * resident show of this frame, so this worker sends it once per decoded
 * frame and never sends `enable 0`.
 */
function acceptVoiLut(buffer, frame, content) {
  // `commitHeld` refuses a glue without the accept before the commit.
  const len = buffer.byteLength;
  const ptr = bulkSinkAdapter.alloc(len);
  if (ptr === 0) {
    throw invalid("AllocationRefused", "allocation refused");
  }
  const ticket = bulkSinkAdapter.allocationTicket?.() ?? 0;
  try {
    // Build the view AFTER the allocation. Use it immediately. Let it go.
    new Uint8Array(instanceExports.memory.buffer, ptr, len).set(new Uint8Array(buffer));
    const code = voiLutAccept(ticket, len, 1, frame, stackEpoch, content);
    if (code !== 1) bulkSinkAdapter.releaseAllocated?.(ticket);
    return code;
  } catch (error) {
    bulkSinkAdapter.releaseAllocated?.(ticket);
    throw error;
  }
}

/**
 * Issue the next publication intent. The counter never wraps and values are
 * never reused: exhaustion is a named refusal before anything is retired.
 * With the u32 bound, the odd decode id derived from an intent,
 * `2 * intent + 1`, is always a non-negative odd safe integer below 2^33.
 */
function bumpIntent() {
  if (intent >= U32_MAX) {
    throw invalid("AllocationRefused", "the publication intent counter is exhausted");
  }
  intent += 1;
  return intent;
}

/** The odd decode-channel id derived from one publication intent: the id
 * the page sends on its decode request and the decode worker echoes. */
function decodeRequestId(publicationIntent) {
  return 2 * publicationIntent + 1;
}

function frameIndexOf(data) {
  const frame = data.frame;
  if (!Number.isSafeInteger(frame) || frame < 0 || frame > U32_MAX) {
    throw invalid("InvalidValue", "render worker frame index is not a u32");
  }
  return frame;
}

function u32IndexOf(value, name) {
  if (!Number.isSafeInteger(value) || value < 0 || value > U32_MAX) {
    throw invalid("InvalidValue", `render worker ${name} is not a u32`);
  }
  return value;
}

/**
 * Read one page-packed command batch's record headers and return its
 * command count.
 *
 * This is transport reading, not a second command validator: the worker
 * checks only that the buffer is a whole number of well-formed records for
 * this viewport, so it can cap the batch at the viewport's MAX_COMMANDS and
 * compare the core's applied count with the batch. Every payload byte,
 * every enum and every numeric range stays the native parser's to accept or
 * refuse, transactionally. The buffer is the page's own transferred bytes
 * and is never repacked.
 */
function readPackedBatch(buffer) {
  const bytes = new Uint8Array(buffer);
  const end = bytes.byteLength;
  let offset = 0;
  let count = 0;
  while (offset < end) {
    if (end - offset < 8) {
      throw invalid("InvalidOptions", "command batch ends inside a command header");
    }
    const kind = bytes[offset] | (bytes[offset + 1] << 8);
    const viewport = bytes[offset + 2] | (bytes[offset + 3] << 8);
    const payload =
      (bytes[offset + 4] |
        (bytes[offset + 5] << 8) |
        (bytes[offset + 6] << 16) |
        (bytes[offset + 7] << 24)) >>>
      0;
    const expected = PACKED_PAYLOAD_BYTES[kind];
    if (expected === undefined) {
      throw invalid("InvalidOptions", "command kind is not one of the packed stack commands");
    }
    if (viewport !== VIEWPORT_ID) {
      throw invalid("InvalidValue", "command batch is packed for another viewport");
    }
    if (payload !== expected) {
      throw invalid("InvalidValue", "command payload length contradicts the packed table");
    }
    offset += 8 + expected;
    if (offset > end) {
      throw invalid("InvalidOptions", "command batch ends inside a command payload");
    }
    count += 1;
    if (count > MAX_BATCH_COMMANDS) {
      throw invalid("InvalidValue", `a command batch carries at most ${MAX_BATCH_COMMANDS} commands`);
    }
  }
  return count;
}

/**
 * Apply one page-packed batch through the landed writeCommands and the
 * session command sink, then drain the ring once. An empty batch is a
 * no-op. An applied count that disagrees with the counted batch means the
 * core refused it, so the message is refused and the drawn frame is kept.
 */
function applyPackedBatch(buffer) {
  const count = readPackedBatch(buffer);
  if (count === 0) {
    return 0;
  }
  const applied = bulkModule.writeCommands(
    instanceExports,
    commandSinkAdapter,
    new Uint8Array(buffer),
  );
  if (applied !== count) {
    throw invalid("CommitRefused", "the core refused the command batch");
  }
  drainRing();
  return count;
}

const WAVEFORM_CODES = new Set([
  "waveform-record", "waveform-class", "waveform-groups", "waveform-interpretation",
  "waveform-channels", "waveform-count", "waveform-too-large", "waveform-truncated",
  "waveform-extra", "waveform-frequency", "waveform-skew", "waveform-bits-stored",
  "waveform-sign-bits", "waveform-calibration", "waveform-vr", "waveform-none",
]);
const WAVEFORM_HEADER_MAX = 65536;
const WAVEFORM_RECORD_MAX = 64 * 1024 * 1024;

function exactWaveformKeys(value, keys) {
  return value !== null && typeof value === "object" && !Array.isArray(value)
    && Reflect.ownKeys(value).length === keys.length && keys.every(key => Object.hasOwn(value, key));
}

function waveformFailure(error) {
  const code = typeof error === "string" ? error : error?.code;
  return WAVEFORM_CODES.has(code) ? code : "waveform-record";
}

function snapshotWaveformView(view) {
  return { timeStart: view.timeStart, timeSpan: view.timeSpan, amplitudeScale: view.amplitudeScale,
    amplitudeOffset: view.amplitudeOffset, visible: view.visible.slice(), showGrid: view.showGrid, lineWidth: view.lineWidth };
}

function waveformExtentUsable() {
  return Number.isInteger(boundCanvas?.width) && boundCanvas.width > 0 && boundCanvas.width <= U32_MAX
    && Number.isInteger(boundCanvas?.height) && boundCanvas.height > 0 && boundCanvas.height <= U32_MAX;
}

function refuseWaveformSource(code) {
  heldWaveform = null; waveformTerminal = true; sourceReady = false;
  publication = null; outstandingMiss = null;
  post({ kind: "source-refused", generation, decodeGeneration: ownedDecodeGeneration, code });
}

function validWaveformVisibility(visible, count) {
  if (!Array.isArray(visible) || visible.length !== count) return false;
  for (let index = 0; index < count; index += 1) if (typeof visible[index] !== "boolean") return false;
  return true;
}

function relayWaveform(miss) {
  if (heldWaveform === null || !sourceActive || sourceKind !== 1 || waveformTerminal
    || miss.frame !== 0 || miss.intent !== intent || miss.decodeGeneration !== ownedDecodeGeneration) return;
  if (!waveformExtentUsable()) { refuseWaveformSource("waveform-record"); return; }
  publication = { kind: "waveform", frame: 0, intent: miss.intent, generation, decodeGeneration: ownedDecodeGeneration, drawn: false };
  outstandingMiss = null;
  post({ kind: "waveform", id: miss.pageId, frame: 0, generation, decodeGeneration: ownedDecodeGeneration,
    intent: miss.intent, deviceWidth: boundCanvas.width, deviceHeight: boundCanvas.height,
    metadata: heldWaveform.metadata, view: snapshotWaveformView(heldWaveform.view) });
}

async function receiveWaveform(data) {
  // Source ownership, not its retired show id, authorizes immutable data.
  if (data.decodeGeneration !== ownedDecodeGeneration || waveformTerminal || heldWaveform !== null) return;
  const captured = generation, decode = ownedDecodeGeneration;
  let owner;
  try {
    if (!exactWaveformKeys(data, ["kind", "id", "frame", "decodeGeneration", "buffer"])
      || !Number.isSafeInteger(data.id) || data.id < 0 || data.frame !== 0
      || !(data.buffer instanceof ArrayBuffer) || data.buffer.byteLength < 8 || data.buffer.byteLength > WAVEFORM_RECORD_MAX) throw "waveform-record";
    if (waveformModule === null) waveformModule = await import(/* @vite-ignore */ WAVEFORM_URL);
    if (poisoned || canvasFaulted || !sourceActive || generation !== captured || ownedDecodeGeneration !== decode || sourceKind !== 1) return;
    if (!waveformExtentUsable()) throw "waveform-record";
    const record = waveformModule.parseWaveformRecord(data.buffer);
    const count = record.header.parseCount;
    if (!Number.isInteger(count) || count < 1 || count > U32_MAX || record.header.channels.length > WAVEFORM_HEADER_MAX) throw "waveform-record";
    let bytes = 0;
    const encoder = new TextEncoder();
    const channels = record.header.channels.map(channel => {
      bytes += encoder.encode(channel.label).byteLength + encoder.encode(channel.unit).byteLength
        + (channel.status === null ? 0 : encoder.encode(channel.status).byteLength);
      return { label: channel.label, unit: channel.unit, status: channel.status };
    });
    if (bytes > WAVEFORM_HEADER_MAX) throw "waveform-record";
    const view = waveformModule.defaultWaveformView(record.header);
    if (waveformContext === null) waveformContext = boundCanvas?.getContext("2d");
    if (!waveformContext) throw "waveform-record";
    waveformModule.prepareWaveform(waveformContext, record.samples, record.header);
    owner = { record, view, metadata: { channels, parseCount: count }, context: waveformContext };
  } catch (error) {
    if (poisoned || canvasFaulted || !sourceActive || generation !== captured || ownedDecodeGeneration !== decode || sourceKind !== 1) return;
    refuseWaveformSource(waveformFailure(error));
    return;
  }
  heldWaveform = owner;
  sourceReady = true;
  preStackBatches = [];
  const miss = outstandingMiss;
  if (miss !== null) relayWaveform(miss);
}

function validateWaveformPoint(point) {
  return point === null || (exactWaveformKeys(point, ["x", "y"]) && Number.isFinite(point.x) && Number.isFinite(point.y));
}

async function runEcgView(request) {
  const owner = heldWaveform, current = publication;
  if (!sourceActive || sourceKind !== 1 || waveformTerminal || owner === null || current === null
    || current.kind !== "waveform" || request.frame !== 0 || request.generation !== generation
    || request.intent !== intent || current.generation !== generation || current.intent !== request.intent) {
    throw invalid("InvalidValue", "waveform view does not own the current publication");
  }
  const view = request.view;
  if (!validWaveformView(view, owner.record.header.channels.length) || !validateWaveformPoint(request.readout)
    || !(request.caliper === null || (exactWaveformKeys(request.caliper, ["p0", "p1"])
      && request.caliper.p0 !== null && request.caliper.p1 !== null
      && validateWaveformPoint(request.caliper.p0) && validateWaveformPoint(request.caliper.p1)))) {
    throw invalid("InvalidValue", "waveform view fields are invalid");
  }
  if (!waveformExtentUsable()) { refuseWaveformSource("waveform-record"); return; }
  try {
    if (waveformModule.preflightWaveform(owner.context, owner.record.samples, owner.record.header, view, boundCanvas.width, boundCanvas.height) !== true) throw "waveform-record";
  } catch (error) {
    heldWaveform = null; publication = null; outstandingMiss = null; sourceReady = false; waveformTerminal = true;
    throw waveformFailure(error);
  }
  const target = owner.view;
  copyWaveformView(target, view);
  let readout, caliper;
  try {
    if (waveformModule.drawWaveform(owner.context, owner.record.samples, owner.record.header, target, boundCanvas.width, boundCanvas.height) !== true) throw "waveform-record";
    const point = request.readout;
    readout = point === null ? null : waveformModule.readWaveformPoint(owner.record.samples, owner.record.header, target,
      point.x, point.y, boundCanvas.width, boundCanvas.height);
    caliper = request.caliper === null ? null : waveformModule.caliperReadout(owner.record.samples, owner.record.header, target,
      request.caliper.p0, request.caliper.p1, boundCanvas.width, boundCanvas.height);
  } catch {
    failCanvasCohort();
    return;
  }
  current.drawn = true;
  post({ kind: "ecg-view", id: request.id, ok: true, generation, intent, frame: 0, drawn: true, readout, caliper });
}

function validWaveformView(view, count) {
  return exactWaveformKeys(view, ["timeStart", "timeSpan", "amplitudeScale", "amplitudeOffset", "visible", "showGrid", "lineWidth"])
    && Number.isFinite(view.timeStart) && Number.isFinite(view.timeSpan) && view.timeSpan > 0
    && Number.isFinite(view.amplitudeScale) && view.amplitudeScale > 0 && Number.isFinite(view.amplitudeOffset)
    && validWaveformVisibility(view.visible, count) && typeof view.showGrid === "boolean"
    && Number.isFinite(view.lineWidth) && view.lineWidth > 0;
}

function copyWaveformView(target, view) {
  target.timeStart = view.timeStart; target.timeSpan = view.timeSpan;
  target.amplitudeScale = view.amplitudeScale; target.amplitudeOffset = view.amplitudeOffset;
  target.showGrid = view.showGrid; target.lineWidth = view.lineWidth;
  for (let index = 0; index < target.visible.length; index += 1) target.visible[index] = view.visible[index];
}

function sameWaveformView(left, right) {
  if (left.timeStart !== right.timeStart || left.timeSpan !== right.timeSpan || left.amplitudeScale !== right.amplitudeScale
    || left.amplitudeOffset !== right.amplitudeOffset || left.showGrid !== right.showGrid || left.lineWidth !== right.lineWidth
    || left.visible.length !== right.visible.length) return false;
  for (let index = 0; index < left.visible.length; index += 1) if (left.visible[index] !== right.visible[index]) return false;
  return true;
}

function failCanvasCohort() {
  if (canvasFaulted || poisoned) return;
  canvasFaulted = true;
  sourceActive = false; sourceReady = false; sourceKind = null;
  heldWaveform = null; waveformContext = null; waveformTerminal = true;
  publication = null; outstandingMiss = null; pendingBuffer = null; preStackBatches = [];
  keptFrames.clear(); stackEpoch = 0; stackSeries = null; stackFrames = 0;
  disarmRingTimer();
  // No release export runs over potentially inconsistent native state.
  // The page retires the same physical pair and its two worker owners.
  post({ kind: "canvas-fault", code: "waveform-record" });
}

function replyResizeRefusal(request, owner) {
  post({ kind: "resize", id: request.id, ok: false, code: "waveform-record", generation, intent, frame: 0,
    deviceWidth: boundCanvas.width, deviceHeight: boundCanvas.height, view: snapshotWaveformView(owner.view) });
}

async function runResize(request) {
  const owner = heldWaveform, current = publication;
  if (!sourceActive || sourceKind !== 1 || waveformTerminal || owner === null || current === null
    || current.kind !== "waveform" || current.drawn !== true || !sourceReady || request.frame !== 0
    || request.generation !== generation || request.intent !== intent || current.generation !== generation
    || current.intent !== request.intent || current.decodeGeneration !== ownedDecodeGeneration) {
    throw invalid("InvalidValue", "resize does not own a drawn waveform publication");
  }
  if (!waveformExtentUsable()) { failCanvasCohort(); return; }
  let candidate, future, resize;
  try {
    if (!validWaveformView(request.view, owner.record.header.channels.length)) throw "waveform-record";
    candidate = snapshotWaveformView(request.view);
    // The native export and existing bulk leaf own rounding/byte arithmetic
    // and fresh current-memory copying. No CSS-to-device formula lives here.
    resize = requireExport("resizeCpuCanvas");
    future = bulkModule.previewCpuCanvasResize({ memory: instanceExports.memory,
      previewCpuCanvasResize: requireExport("previewCpuCanvasResize") }, request.width, request.height, request.dpr);
    if (!Number.isInteger(future.width) || future.width <= 0 || future.width > U32_MAX
      || !Number.isInteger(future.height) || future.height <= 0 || future.height > U32_MAX
      || waveformModule.preflightWaveform(owner.context, owner.record.samples, owner.record.header, candidate, future.width, future.height) !== true) throw "waveform-record";
  } catch {
    if (!poisoned && !canvasFaulted) replyResizeRefusal(request, owner);
    return;
  }
  // This is synchronous within the existing FIFO. There is no await between
  // source qualification, preview, shared admission, mutation and commit.
  const changed = future.width !== boundCanvas.width || future.height !== boundCanvas.height
    || !sameWaveformView(owner.view, candidate);
  try {
    // Even unchanged device extent may need native CSS/DPR bookkeeping.
    // The existing native implementation avoids assigning equal dimensions.
    resize(request.width, request.height, request.dpr);
    if (boundCanvas.width !== future.width || boundCanvas.height !== future.height) throw "waveform-record";
    if (changed && waveformModule.drawWaveform(owner.context, owner.record.samples, owner.record.header,
      candidate, boundCanvas.width, boundCanvas.height) !== true) throw "waveform-record";
  } catch {
    failCanvasCohort();
    return;
  }
  copyWaveformView(owner.view, candidate);
  post({ kind: "resize", id: request.id, ok: true, generation, intent, frame: 0,
    deviceWidth: boundCanvas.width, deviceHeight: boundCanvas.height, drawn: changed });
}

/**
 * Validate one incoming page message against its kind's allowlist and
 * types. Unknown own keys are refused by the landed `refuseUnknownOptions`,
 * so the worker's vocabulary is exactly F-230's.
 */
function validateRequest(data) {
  if (data === null || typeof data !== "object" || Array.isArray(data)) {
    throw invalid("InvalidOptions", "render worker message is not an options object");
  }
  const keys = REQUEST_KEYS[data.kind];
  if (keys === undefined) {
    throw invalid(
      "InvalidOptions",
      "unknown render worker message kind",
    );
  }
  optionsModule.refuseUnknownOptions("RenderWorkerMessage", data, keys);
  if (!Number.isSafeInteger(data.id) || data.id < 0) {
    throw invalid("InvalidValue", "render worker message id is not a correlation id");
  }
  const request = { kind: data.kind, id: data.id };
  if (data.kind === "stage") {
    if (data.canvas !== undefined) {
      if (
        data.canvas === null ||
        typeof data.canvas !== "object" ||
        typeof data.canvas.getContext !== "function"
      ) {
        throw invalid("InvalidValue", "stage canvas is not an OffscreenCanvas");
      }
      for (const name of ["width", "height", "dpr"]) {
        if (typeof data[name] !== "number" || !Number.isFinite(data[name]) || data[name] <= 0) {
          throw invalid("InvalidValue", `stage ${name} is not a positive finite number`);
        }
      }
    }
    if (
      data.port !== undefined &&
      (typeof data.port !== "object" ||
        data.port === null ||
        typeof data.port.postMessage !== "function")
    ) {
      throw invalid("InvalidValue", "stage port is not a MessagePort");
    }
    if (data.probeAdapter !== undefined && typeof data.probeAdapter !== "boolean") {
      throw invalid("InvalidValue", "stage probeAdapter is not a boolean");
    }
    if (data.testTrap !== undefined && typeof data.testTrap !== "boolean") {
      throw invalid("InvalidValue", "stage testTrap is not a boolean");
    }
    if (data.sourceKind !== undefined && data.sourceKind !== 0 && data.sourceKind !== 1) {
      throw invalid("InvalidValue", "stage source kind is not a native disposition");
    }
    // F-247, review pass 2 D1. The page's mask flag rides the activating
    // stage, so a session whose owner pressed the toggle before Display
    // starts with the page's own record, never the worker's default.
    if (Object.hasOwn(data, "mask")) {
      if (data.mask !== 0 && data.mask !== 1) {
        throw invalid("InvalidValue", "stage mask flag is not 0 or 1");
      }
      request.mask = data.mask;
    }
    if ((data.canvas !== undefined || canvasBound) && data.sourceKind === undefined) {
      throw invalid("InvalidValue", "an activating stage requires its native source kind");
    }
    request.sourceKind = data.sourceKind;
    request.canvas = data.canvas;
    request.width = data.width;
    request.height = data.height;
    request.dpr = data.dpr;
    request.port = data.port;
    request.probeAdapter = data.probeAdapter;
    request.testTrap = data.testTrap;
    if (data.decode !== undefined) {
      request.decode = u32IndexOf(data.decode, "stage decode generation");
    }
  } else if (data.kind === "commands") {
    request.generation = u32IndexOf(data.generation, "commands generation");
    request.intent = u32IndexOf(data.intent, "commands intent");
    if (Object.hasOwn(data, "frame")) request.frame = frameIndexOf(data);
    if (Object.hasOwn(data, "filter")) {
      const code = u32IndexOf(data.filter, "display filter");
      if (request.frame === undefined || (code !== 0 && (code < 256 || code >= 1280 ||
          ![25, 50, 75, 100].includes(code % 256) || data.interpolation === 1))) {
        throw invalid("InvalidValue", "invalid display filter");
      }
      request.filter = code;
    }
    // F-247. The optional flag-only mask accept, the page toggle's field.
    if (Object.hasOwn(data, "mask")) {
      if (data.mask !== 0 && data.mask !== 1) {
        throw invalid("InvalidValue", "commands mask flag is not 0 or 1");
      }
      request.mask = data.mask;
    }
    if (!(data.buffer instanceof ArrayBuffer)) {
      throw invalid("InvalidValue", "commands message buffer is not an ArrayBuffer");
    }
    request.buffer = data.buffer;
    // F-246. The interpolation trial rides the batch as two optional fields
    // that are present or absent together, beside the transferred buffer.
    const hasMode = Object.hasOwn(data, "interpolation");
    const hasTrial = Object.hasOwn(data, "interpolationGeneration");
    if (hasMode !== hasTrial) {
      throw invalid("InvalidValue", "commands interpolation fields are present or absent together");
    }
    if (hasMode) {
      if (data.interpolation !== 0 && data.interpolation !== 1) {
        throw invalid("InvalidValue", "commands interpolation is not 0 or 1");
      }
      request.interpolation = data.interpolation;
      request.interpolationGeneration = u32IndexOf(
        data.interpolationGeneration,
        "commands interpolationGeneration",
      );
    }
  } else if (data.kind === "ecg-view") {
    request.generation = u32IndexOf(data.generation, "waveform render generation");
    request.intent = u32IndexOf(data.intent, "waveform intent");
    request.frame = frameIndexOf(data);
    request.view = data.view; request.readout = data.readout; request.caliper = data.caliper;
  } else if (data.kind === "resize") {
    if (!exactWaveformKeys(data, REQUEST_KEYS.resize)) throw invalid("InvalidValue", "resize envelope is incomplete");
    request.generation = u32IndexOf(data.generation, "resize render generation");
    request.intent = u32IndexOf(data.intent, "resize intent");
    request.frame = frameIndexOf(data);
    for (const name of ["width", "height", "dpr"]) {
      if (typeof data[name] !== "number" || !Number.isFinite(data[name]) || data[name] <= 0) {
        throw invalid("InvalidValue", "resize dimensions must be positive finite numbers");
      }
      request[name] = data[name];
    }
    request.view = data.view;
  } else if (data.kind === "show") {
    request.generation = u32IndexOf(data.generation, "show generation");
    request.frame = frameIndexOf(data);
  } else if (data.kind === "settle") {
    request.frame = frameIndexOf(data);
    request.intent = u32IndexOf(data.intent, "settle intent");
    if (data.refine !== undefined) {
      if (typeof data.refine !== "boolean") {
        throw invalid("InvalidValue", "settle refine is not a boolean");
      }
      request.refine = data.refine;
    }
  } else if (data.kind === "capture") {
    request.generation = u32IndexOf(data.generation, "capture render generation");
    request.intent = u32IndexOf(data.intent, "capture intent");
    request.frame = frameIndexOf(data);
    for (const field of ["revision", "width", "height"]) {
      if (!Number.isSafeInteger(data[field]) || data[field] <= 0) {
        throw invalid("InvalidValue", "capture publication dimensions or revision are invalid");
      }
      request[field] = data[field];
    }
    if (data.provenance === null || typeof data.provenance !== "object" || Array.isArray(data.provenance)) {
      throw invalid("InvalidValue", "capture source provenance is invalid");
    }
    request.provenance = data.provenance;
  } else if (data.kind === "cancel-capture") {
    request.generation = u32IndexOf(data.generation, "capture render generation");
  } else if (data.kind === "release") {
    request.generation = u32IndexOf(data.generation, "release generation");
  }
  return request;
}

/**
 * Validate the plain facts object the port's facts message carries, before
 * anything is committed or relayed. The checks are the record contract's
 * own: kinds, extents, sample length, window and enum ranges, the two u64
 * identities and the parse count. A failure refuses `attribute` and
 * publishes nothing. The object is validated in place and never copied.
 */
function validateFacts(facts) {
  if (facts === null || typeof facts !== "object" || Array.isArray(facts)) {
    throw "attribute";
  }
  const kind = facts.kind;
  const bytesPerSample = kind === 0 ? 4 : 12;
  const pixels =
    typeof facts.columns === "number" && typeof facts.rows === "number"
      ? facts.columns * facts.rows
      : Number.NaN;
  if (
    (kind !== 0 && kind !== 1) ||
    !Number.isSafeInteger(pixels) ||
    pixels <= 0 ||
    !Number.isSafeInteger(facts.frames) ||
    facts.frames < 1 ||
    facts.frames > STACK_KEY_LIMIT ||
    !Number.isSafeInteger(facts.sampleLen) ||
    facts.sampleLen !== pixels * bytesPerSample ||
    typeof facts.windowCenter !== "number" ||
    !Number.isFinite(facts.windowCenter) ||
    typeof facts.windowWidth !== "number" ||
    !Number.isFinite(facts.windowWidth) ||
    (facts.windowFn !== 0 && facts.windowFn !== 1 && facts.windowFn !== 2) ||
    (facts.invert !== 0 && facts.invert !== 1) ||
    // 2 is the image's own window refused, the local route's window refusal
    // with the no-window disposition. The page applies a request window to
    // the transferred samples, so the code is admitted here. F-300: 3 is
    // the range window, drawn like any other record window, and 5 is a VOI
    // LUT Sequence item governing stage 2, a monochrome record with no
    // window whose table rides the frame message. 4 is F-303's percentile
    // window, which these workers never turn on, and stays refused here.
    (facts.windowSource !== 0 && facts.windowSource !== 1 && facts.windowSource !== 2
      && facts.windowSource !== 3 && facts.windowSource !== 5) ||
    (facts.windowSource === 5
      && (facts.kind !== 0 || facts.windowCenter !== 0 || facts.windowWidth !== 0)) ||
    !Number.isSafeInteger(facts.windowIndex) ||
    facts.windowIndex < 0 ||
    facts.windowIndex > U32_MAX ||
    (facts.icc !== 0 && facts.icc !== 1 && facts.icc !== 2) ||
    (facts.icc === 2
      ? !Number.isSafeInteger(facts.iccKind) ||
        facts.iccKind < ICC_KIND_MIN ||
        facts.iccKind > ICC_KIND_MAX
      : facts.iccKind !== 0) ||
    typeof facts.content !== "bigint" ||
    facts.content < 0n ||
    facts.content > U64_MAX ||
    typeof facts.series !== "bigint" ||
    facts.series < 0n ||
    facts.series > U64_MAX ||
    !Number.isSafeInteger(facts.parseCount) ||
    facts.parseCount < 1
  ) {
    throw "attribute";
  }
  return facts;
}

function replyStatus(request) {
  const reply = {
    kind: "status",
    id: request.id,
    ok: true,
    bound: canvasBound,
    staged: sourceActive,
    poisoned,
    generation,
    // The current worker-issued publication intent. The activating stage's
    // status returns it so the page can own its first packed batch before
    // any frame has been shown.
    intent,
    dropped: droppedEvents,
    counters: { adapterRequests, webglContextAttempts },
  };
  if (sourceReady && sourceKind === 0) {
    reply.epoch = stackEpoch;
    reply.frames = stackFrames;
  } else if (sourceReady && sourceKind === 1) reply.frames = 1;
  post(withCapturePublication(reply));
}

/**
 * The refusal reply. `id` is omitted when the message was too malformed to
 * carry one, so the page still learns of the refusal without a false
 * correlation. A poisoned worker is silent here, because the trap reply
 * already reported it.
 */
function replyRefusal(id, error) {
  if (poisoned || canvasFaulted || error instanceof TrapSignal) {
    return;
  }
  let code = "decode";
  if (error === "staged" || error === "attribute" || error === "frame" || error === "capture-unsettled" ||
      error === "voi-lut" || WAVEFORM_CODES.has(error)) {
    code = error;
  } else if (error instanceof errorModule.OcelliError) {
    code = error.code;
  }
  const reply = { kind: "status", ok: false, code };
  if (id !== null) {
    reply.id = id;
  }
  // F-246. An interpolation trial's refusal names its interpolation
  // generation, the current remote source generation and, when the trial was
  // terminal, the mode the worker restored, so the page restores its
  // selector only when that failed generation is still current.
  if (error instanceof Error && Number.isSafeInteger(error.interpolationGeneration)) {
    reply.interpolationGeneration = error.interpolationGeneration;
    reply.generation = generation;
    if (error.previousInterpolation !== undefined) {
      reply.previousInterpolation = error.previousInterpolation;
    }
  }
  post(reply);
}

/**
 * Drain the ring through the landed copy and read the dropped count.
 *
 * The drained bytes are the glue's own return value. They are read
 * immediately, by index, into plain numbers and never stored, and no view
 * is constructed in this file.
 */
function drainRing() {
  const drained = requireExport("drain_events")();
  if (drained.byteLength >= EVENT_HEADER_BYTES) {
    // The header's dropped count is a u32: the final conversion keeps a
    // count at or above 0x80000000 unsigned, per the native contract.
    droppedEvents =
      (drained[EVENT_RING_DROPPED_OFFSET] |
        (drained[EVENT_RING_DROPPED_OFFSET + 1] << 8) |
        (drained[EVENT_RING_DROPPED_OFFSET + 2] << 16) |
        (drained[EVENT_RING_DROPPED_OFFSET + 3] << 24)) >>>
      0;
  }
}

function armRingTimer() {
  if (ringTimerHandle !== null || poisoned || canvasFaulted) {
    return;
  }
  ringTimerHandle = setTimeout(() => {
    ringTimerHandle = null;
    if (poisoned || canvasFaulted || !sourceActive) {
      return;
    }
    try {
      drainRing();
    } catch (error) {
      replyRefusal(null, error);
      return;
    }
    armRingTimer();
  }, RING_TIMER_MS);
}

function disarmRingTimer() {
  if (ringTimerHandle !== null) {
    clearTimeout(ringTimerHandle);
    ringTimerHandle = null;
  }
}

/**
 * Drop the current source's lifetime: the cached series, the kept records
 * and every pending state. This runs on the replacement stage and on
 * release, always through the guarded export, and never after a trap.
 */
function dropSource() {
  if (activeFilter) {
    requireExport("setCpuFilter")(0);
    activeFilter = 0;
  }
  const published = interpolationPublished !== null;
  const trial = interpolationTrial !== null;
  heldWaveform = null;
  waveformTerminal = false;
  if (sourceKind === 0 && sourceReady && cacheAdapter !== null) {
    cacheAdapter.release_series(stackSeries);
  }
  keptFrames.clear();
  pendingBuffer = null;
  publication = null;
  outstandingMiss = null;
  preStackBatches = [];
  sourceReady = false;
  stackEpoch = 0;
  stackSeries = null;
  stackFrames = 0;
  interpolationPublished = null;
  interpolationTrial = null;
  // F-246. The canvas binds exactly once per spawn, so the raster persists
  // across stages and releases and keeps the previous source's mode while
  // the records above forget it. The raster only ever leaves Nearest
  // through this worker's own setter calls, and each of them leaves a
  // record in one of those two slots, so a record of either mode before
  // the drop is the one signal that the raster may hold a mode the next
  // source must not inherit. Reset it to Nearest, the mode the null record
  // names, before the next source's first draw. The reset also runs when
  // the published record itself names Nearest, and the setter's own
  // transaction makes that call a no-op that invalidates nothing.
  if (canvasBound && (published || trial)) {
    requireExport("setCpuInterpolation")(0);
  }
}

/**
 * Stage one bind or one explicit replacement.
 *
 * The canvas binds exactly once, on the first stage that carries it, after
 * the one lazy instance load. A stage after the bind is the replacement
 * marker: the old source's lifetime drops before the new source is seen,
 * the generation bumps, and the stack waits for the new source's first
 * facts record.
 *
 * An activating stage, the first bind included, must carry `decode`: the
 * decode generation the page declares for the source it activates. It is
 * the ownership binding every port facts record validates against, so the
 * check runs before any canvas bind or source state change and a stage
 * without it is refused. The activating stage also bumps and re-binds the
 * publication intent, so no intent value is ever shared across sources.
 */
async function runStage(request) {
  let boundHere = false;
  if (request.port !== undefined) {
    if (boundPort !== null) {
      throw invalid("InvalidOptions", "render worker already holds its section 24 port");
    }
    boundPort = request.port;
    boundPort.onmessage = (event) => {
      tail = tail.then(() => dispatchPort(event.data)).catch(() => {});
    };
    boundHere = true;
  }
  if (request.probeAdapter === true) {
    probeAdapterOnce();
  }
  if (request.canvas !== undefined) {
    if (canvasBound) {
      throw invalid("InvalidOptions", "the render worker canvas binds exactly once per spawn");
    }
  } else if (!canvasBound && !boundHere) {
    throw invalid("InvalidOptions", "the first stage carries the OffscreenCanvas");
  }
  if (request.canvas !== undefined || canvasBound) {
    if (request.decode === undefined) {
      throw invalid("InvalidValue", "an activating stage names its decode source ownership");
    }
  }
  if (request.canvas !== undefined) {
    await ensureInstance();
    requireExport("bindCpuCanvas")(request.canvas, request.width, request.height, request.dpr);
    canvasBound = true;
    boundCanvas = request.canvas;
  }
  if (canvasBound) {
    // The intent bump runs before any source state changes, so an exhausted
    // counter refuses the stage with the old source intact.
    bumpIntent();
    dropSource();
    sourceActive = true;
    sourceKind = request.sourceKind;
    generation += 1;
    ownedDecodeGeneration = request.decode;
    if (sourceKind === 0) armRingTimer();
    else disarmRingTimer();
    // The test-only arming point of AC26. The production render build does
    // not export panic_probe_trigger, the panic-probe build does, and the
    // call happens after the bind succeeds, on the instance that now owns
    // the canvas. A trap here poisons the worker before any ok reply.
    // The page's one-shot arming flag states its decision on the armed
    // page: the flag's first use sends true, and after it is consumed every
    // later spawn sends false, which is what lets the respawned pair bind
    // and display. Every production and shimmed message omits the field,
    // which keeps the export-presence arming the S48 suites shim.
    if (request.testTrap !== false &&
      Object.hasOwn(glue, "panic_probe_trigger") && typeof glue.panic_probe_trigger === "function") {
      guarded("panic_probe_trigger")();
    }
  }
  // F-247, review pass 2 D1. A successful stage that carries the page's
  // mask flag records it, so the next fresh frame's accept holds the
  // page's own record. A refused stage records nothing.
  if (request.mask !== undefined) maskEnabled = request.mask === 1;
  replyStatus(request);
}

/**
 * Run the one routing path's selection step: a newer show first retires the
 * current publication authority and any outstanding miss, then residency
 * answers. A miss records the show's immutable association and tells the
 * page to decode under the odd id derived from the show's fresh intent; a
 * hit publishes the stored record with no second decode and no second
 * commit, and retires any older miss. An old source's show, carrying a
 * captured generation it no longer owns, is refused before anything is
 * retired.
 */
async function runShow(request) {
  if (!sourceActive) {
    throw "staged";
  }
  if (request.generation !== generation) {
    throw invalid("InvalidValue", "show does not own the current source generation");
  }
  if (sourceKind === 1 && request.frame !== 0) throw "frame";
  if (sourceKind === 1 && waveformTerminal) throw "waveform-record";
  const newIntent = bumpIntent();
  publication = null;
  outstandingMiss = null;
  /** Record this show's immutable miss association and answer the page. */
  const recordMiss = () => {
    outstandingMiss = {
      pageId: request.id,
      frame: request.frame,
      intent: newIntent,
      decodeGeneration: ownedDecodeGeneration,
    };
    postShowMiss(request);
  };
  if (sourceKind === 1) {
    if (heldWaveform === null) recordMiss();
    else relayWaveform({ pageId: request.id, frame: 0, intent: newIntent, decodeGeneration: ownedDecodeGeneration });
    return;
  }
  const kept = keptFrames.get(request.frame);
  if (!sourceReady || kept === undefined) {
    recordMiss();
    return;
  }
  const { facts, aspect } = kept;
  const residency = {
    index: request.frame,
    epoch: stackEpoch,
    content: facts.content,
    columns: facts.columns,
    rows: facts.rows,
  };
  // A query is not a use; the answer decides the route.
  if (!frameCacheModule.frameResident(cacheAdapter, residency)) {
    recordMiss();
    return;
  }
  if (!frameCacheModule.showResident(cacheAdapter, residency)) {
    // The entry vanished between the query and the show: a miss.
    recordMiss();
    return;
  }
  // A resident hit retires any older outstanding miss by replacing it with
  // none: the frame is served from the kept record, not the decode channel.
  outstandingMiss = null;
  publication = { frame: request.frame, facts, aspect, epoch: stackEpoch, eligible: false, intent: newIntent, generation };
  post({
    kind: "facts",
    id: request.id,
    frame: request.frame,
    facts,
    intent: newIntent,
    generation,
    aspect,
    via: "resident",
  });
}

function postShowMiss(request) {
  post({
    kind: "status",
    id: request.id,
    ok: true,
    resident: false,
    frame: request.frame,
    intent,
    generation,
    dropped: droppedEvents,
  });
}

/**
 * Apply one page-packed batch at its own message. The envelope carries the
 * generation and intent captured with its buffer, and both are checked
 * against the current source and intent before the batch's first native
 * application, so an old source's or an older intent's control can never
 * mutate the current state. Correlation ids play no part in the check. A
 * batch admitted before the first stack install is kept for the replay
 * that runs when the stack installs: that replay is internal execution of
 * already-admitted same-source history, not a new envelope.
 */
async function runCommands(request) {
  if (sourceActive && sourceKind === 1) throw invalid("InvalidValue", "image commands are unavailable on a waveform");
  if (!sourceActive) {
    throw "staged";
  }
  if (request.generation !== generation || request.intent !== intent) {
    throw invalid("InvalidValue", "command batch does not own the current source and intent");
  }
  if (request.frame !== undefined) {
    const current = publication;
    if (current === null || request.frame !== current.frame || current.intent !== request.intent
      || current.generation !== generation || !sourceReady) {
      throw invalid("InvalidValue", "frame commands do not own the current publication");
    }
    if (request.filter && (current.facts.kind !== 0 || current.facts.filterWithoutPadding !== true ||
        (interpolationTrial || interpolationPublished)?.mode === 1)) {
      throw invalid("InvalidValue", "filter unavailable on this frame");
    }
    current.eligible = false;
    frameCommandContext = current;
    let maskApplied = false;
    try {
      // Empty input remains the existing successful no-op status, but its
      // zero count never applies geometry or grants publication eligibility.
      const count = applyPackedBatch(request.buffer);
      // F-247. The flag-only mask accept, the page toggle's field: the
      // session flips the enable flag and invalidates, with no bytes
      // re-sent. It grants publication eligibility like any applied
      // presentation change. The applied flag is the worker's own record
      // of the page's toggle, so the next fresh frame's accept carries it.
      if (request.mask !== undefined) {
        const enable = request.mask === 1;
        const code = acceptPresentationMaskFlagOnly(enable, current);
        if (code === 1) maskEnabled = enable;
        maskApplied = code === 1;
      }
      if (request.filter !== undefined) {
        requireExport("setCpuFilter")(request.filter);
        activeFilter = request.filter;
      }
      if ((count > 0 || maskApplied || request.filter !== undefined) && publication === current) current.eligible = true;
    } finally { frameCommandContext = null; }
  } else {
    if (request.mask !== undefined) {
      throw invalid("InvalidValue", "the flag-only mask accept names the frame it toggles");
    }
    if (publication !== null) publication.eligible = false;
    applyPackedBatch(request.buffer);
    if (!sourceReady) preStackBatches.push(request.buffer);
  }
  if (request.interpolation !== undefined) {
    publishInterpolationTrial(request);
  }
  replyStatus(request);
}

/**
 * Apply one commands envelope's interpolation trial and publish it once, F-246.
 *
 * The setter is the trial: it validates the mode against the raster's own
 * table and refuses transactionally, and it marks the frame dirty only when
 * the mode changes, so an identical repeat invalidates nothing and the
 * publish draws nothing and blits nothing. The publish is the one redraw and
 * blit through the worker's owned canvas, the route the current publication's
 * kind selects, and it runs only when a publication exists: before the first
 * shown frame there is nothing to publish and the trial simply commits.
 * Success commits the trial as the published record, the record a later
 * refusal restores from. A canvas failure keeps the trial unsettled, so the
 * next publish retries the same trial with the same generation, and its
 * refusal names the trial's interpolation generation and the current source
 * generation but no previous mode, so the page keeps its selector. A raster
 * refusal, the draw and validation vocabulary the raster's own errors speak,
 * is terminal: the trial is cancelled, the raster is restored to the
 * published mode, and the refusal names that mode, so the page restores its
 * selector only when the failed generation is still current. A newer intent
 * is never rolled back by an old failure, because the envelope reports the
 * failed trial's own generation.
 */
function publishInterpolationTrial(request) {
  requireExport("setCpuInterpolation")(request.interpolation);
  interpolationTrial = {
    mode: request.interpolation,
    generation: request.interpolationGeneration,
  };
  if (publication !== null) {
    try {
      const wrote = publishImageWithStamp(publication, false);
      recordCapturePublication(publication, wrote, true);
    } catch (error) {
      const terminal = rasterRefusal(error);
      if (terminal) {
        cancelInterpolationTrial();
      }
      throw interpolationRefusal(error, request, terminal);
    }
  }
  interpolationPublished = interpolationTrial;
  interpolationTrial = null;
}

/**
 * Whether one caught error is the raster's own refusal vocabulary. The
 * canvas exports surface the draw's RasterError strings verbatim and every
 * one of them names the cpu raster, while canvas, blit and session-busy
 * failures never do, so the prefix is the whole classification. A raster
 * refusal is deterministic, so retrying that trial would refuse again.
 */
function rasterRefusal(error) {
  return typeof error === "string" && error.startsWith("cpu raster ");
}

/**
 * Cancel one pending trial: the raster returns to the last published mode
 * and the trial is never retried. The restore is the setter's own
 * transaction, so a refused restore leaves the state it refused.
 */
function cancelInterpolationTrial() {
  requireExport("setCpuInterpolation")(interpolationPublished?.mode ?? 0);
  interpolationTrial = null;
}

/**
 * The refusal one interpolation trial reports. It extends the existing error
 * status, never a successful acknowledgement: the envelope carries the
 * failed trial's interpolation generation and the current source generation,
 * and, for a terminal trial, the previous mode the worker restored.
 */
function interpolationRefusal(error, request, terminal) {
  const refusal = error instanceof Error ? error : new Error(String(error));
  refusal.interpolationGeneration = request.interpolationGeneration;
  if (terminal) {
    refusal.previousInterpolation = interpolationPublished?.mode ?? 0;
  }
  return refusal;
}

/**
 * The one publication authorization: the settle must own the exact current
 * publication, by frame, by the worker-issued intent and by the source
 * generation, and that check runs before any publisher export. A settle
 * that does not own the current publication is refused and the drawn frame
 * is kept. A settle that owns it publishes and retains the authority, so
 * the page can keep interacting with the shown frame through owned
 * commands and matching refine or final settles with no new decode.
 */
async function runSettle(request) {
  if (sourceActive && sourceKind === 1) throw invalid("InvalidValue", "image settlement is unavailable on a waveform");
  if (!sourceActive) {
    throw "staged";
  }
  if (!canvasBound) {
    throw invalid("ExportUnavailable", "the render worker has no bound canvas");
  }
  const pending = publication;
  if (
    pending === null ||
    pending.eligible !== true ||
    request.frame !== pending.frame ||
    request.intent !== pending.intent ||
    pending.generation !== generation
  ) {
    throw invalid("InvalidValue", "settle does not own the current publication");
  }
  const refining = pending.facts.kind === 0 && request.refine === true;
  const wrote = publishImageWithStamp(pending, refining);
  recordCapturePublication(pending, wrote, !refining);
  // F-246. A successful publish is the plan's commit point for the mode it
  // drew with. A trial left pending by an earlier retryable blit failure
  // holds the raster's actual mode, so this very publish put that mode's
  // pixels on the canvas: the published record commits it here, and a
  // later terminal refusal restores and reports the mode the canvas
  // actually shows, never the pre-trial one.
  if (interpolationTrial !== null) {
    interpolationPublished = interpolationTrial;
    interpolationTrial = null;
  }
  // The publication authority is retained after publishing: a newer show,
  // a replacement stage or a release retires it, never a successful settle.
  // The reply restates the retained publication's own intent, so every
  // successful status carries the current generation and intent; it mints
  // nothing and commits nothing.
  post(withCapturePublication({
    kind: "status",
    id: request.id,
    ok: true,
    published: pending.frame,
    intent: pending.intent,
    generation,
    dropped: droppedEvents,
  }));
}

function publishImageWithStamp(pending, refining) {
  const colour = pending.facts.kind !== 0;
  if (Object.hasOwn(glue, "publishCpuStamped")) {
    return requireExport("publishCpuStamped")(colour ? 1 : refining ? 2 : 0);
  }
  if (colour) requireExport("publishCpuColor")(COLOUR_PHOTOMETRIC);
  else requireExport(refining ? "publishCpuInteraction" : "publishCpuCanvas")();
  return undefined;
}

function recordCapturePublication(pending, wrote, settled) {
  if (wrote !== true) {
    if (wrote === false && settled && canvasPublication === pending) canvasPublicationSettled = true;
    return;
  }
  canvasRevision += 1;
  canvasPublication = pending;
  canvasPublicationSettled = settled;
  canvasPublicationWidth = boundCanvas.width;
  canvasPublicationHeight = boundCanvas.height;
}

function withCapturePublication(reply) {
  if (canvasPublication !== null && canvasPublication === publication &&
      canvasPublication.generation === generation && canvasPublication.intent === intent) {
    reply.captureRevision = canvasRevision;
    reply.captureFrame = canvasPublication.frame;
    reply.captureSettled = canvasPublicationSettled;
    reply.captureWidth = canvasPublicationWidth;
    reply.captureHeight = canvasPublicationHeight;
  }
  return reply;
}

function captureOwnsCanvas(request) {
  return !poisoned && !canvasFaulted && sourceActive && sourceKind === 0 &&
    canvasPublication !== null && canvasPublication === publication && canvasPublicationSettled &&
    request.generation === generation && request.intent === intent &&
    request.frame === canvasPublication.frame && request.revision === canvasRevision &&
    request.width === canvasPublicationWidth && request.height === canvasPublicationHeight &&
    request.width === boundCanvas.width && request.height === boundCanvas.height;
}

function startCapture(request) {
  if (!captureOwnsCanvas(request)) throw "capture-unsettled";
  pendingCapture = request;
  void import("/lib/rendered-capture.js").then((capture) => {
    if (pendingCapture !== request) return;
    if (!captureOwnsCanvas(request)) {
      replyRefusal(request.id, "capture-unsettled");
      return;
    }
    const result = capture.encodeRenderedCanvas(boundCanvas, request.provenance);
    if (pendingCapture === request && captureOwnsCanvas(request)) {
      post({ kind: "capture", id: request.id, generation, intent, frame: request.frame,
        revision: request.revision, ...result });
    }
  }).catch(() => {
    if (pendingCapture === request) replyRefusal(request.id, "capture-unsettled");
  }).finally(() => {
    if (pendingCapture === request) pendingCapture = null;
  });
}

/**
 * Leave the remote source: the cached series drops, the kept records and
 * every association clear, and the worker parks until the next stage. A
 * release carries the generation captured when the page prepared it, and
 * an old source's release cannot retire a newer one. The workers stay
 * alive for the next display.
 */
async function runRelease(request) {
  if (request.generation !== generation) {
    throw invalid("InvalidValue", "release does not own the current source generation");
  }
  dropSource();
  sourceActive = false;
  disarmRingTimer();
  replyStatus(request);
}

/**
 * Commit the held frame with the facts that followed it, under the miss
 * association the reply matched.
 *
 * The first record of a source phase configures the stack at full width
 * from the record's series identity and frame count, with the handoff's
 * numeric instance id. Right after that install, and before the commit, the
 * page-packed batches admitted before the stack existed are re-applied in
 * order as internal execution of that admitted history, so the page's
 * desired initial selection is what the first frame commits at. The commit
 * rides the landed cached-frame route with the record's content, extent and
 * the frame's own stack index. Only a successful commit satisfies the miss,
 * keeps the record and relays it to the page under the miss's own stored
 * show correlation id and intent, never a mutable global.
 */
function commitHeld(held, factsMessage, miss) {
  if (!sourceActive) {
    throw "staged";
  }
  const facts = validateFacts(factsMessage.facts);
  const aspect = validateAspect(factsMessage.aspect, held.frame);
  if (facts.sampleLen !== held.meta.bytes) {
    throw "attribute";
  }
  // F-300. A record naming a VOI LUT item needs the item's wire, and a
  // wire needs that record and a glue that can accept it. Refused by name
  // before the commit, so an item's frame is never drawn through a window
  // instead of its table.
  if ((held.voiLut instanceof ArrayBuffer) !== (facts.windowSource === 5)
    || (held.voiLut instanceof ArrayBuffer && voiLutAccept === null)) {
    throw "voi-lut";
  }
  if (!sourceReady) {
    const keys = [];
    for (let index = 0; index < facts.frames; index += 1) {
      keys.push({ series: facts.series, instance: held.meta.instance, frame: index });
    }
    stackEpoch = bulkModule.writeStack(stackAdapter, keys);
    stackSeries = facts.series;
    stackFrames = facts.frames;
    sourceReady = true;
    const replay = preStackBatches;
    preStackBatches = [];
    for (const buffer of replay) {
      applyPackedBatch(buffer);
    }
  } else if (facts.series !== stackSeries || facts.frames !== stackFrames) {
    // A record that contradicts the installed stack is refused, and the old
    // source stays exactly as it was.
    throw "attribute";
  }
  bulkModule.acceptTransferredFrame(
    instanceExports,
    bulkSinkAdapter,
    held.buffer,
    held.meta,
    {
      viewport: VIEWPORT_ID,
      columns: facts.columns,
      rows: facts.rows,
      generation: 0,
      stackIndex: held.frame,
      stackEpoch,
      content: facts.content,
    },
  );
  // F-247. The frame's own mask, accepted after the frame commit with the
  // same frame identity. A refused wire leaves the just-committed frame
  // unmasked and names the refusal on the relayed facts, and an omitted
  // mask field leaves the commit's own clear standing, so the frame draws
  // unmasked. Each outcome its own token (review pass 1, S4): code 2 is
  // the session's wire refusal, code 0 a stale accept, which is not a mask
  // refusal, code 3 a length mismatch, its own token for its own outcome
  // (review pass 2, N4), and a throw from the export after the commit is
  // caught, so the frame still publishes, draws unmasked, and names the
  // refusal (review pass 1, S6). The mask is never relayed to the page: the
  // relayed facts object carries only the plain `presentation` notice
  // field.
  if (held.mask instanceof ArrayBuffer) {
    try {
      const code = acceptPresentationMask(held.mask, maskEnabled, held.frame, facts.content);
      if (code === 2) facts.presentation = "refused-mask";
      else if (code === 3) facts.presentation = "wrong-length";
      else if (code !== 1) facts.presentation = "stale-mask";
    } catch {
      // The accept released its own slot on the way out, so the refusal
      // never strands the outstanding allocation.
      facts.presentation = "refused-mask";
    }
  }
  // F-300. The frame's own VOI LUT item, installed as stage 2 after the
  // commit with the same frame identity. Unlike the mask, a refused item
  // refuses the frame by name: drawing it through a window instead of its
  // table would be a quietly different image. Nothing publishes, and any
  // kept record of this index is forgotten.
  if (held.voiLut instanceof ArrayBuffer) {
    let code = 0;
    try {
      code = acceptVoiLut(held.voiLut, held.frame, facts.content);
    } finally {
      // A refused table leaves no kept record for this index, so a later
      // show of it misses and decodes again instead of a resident show
      // drawing the committed samples without their table.
      if (code !== 1) keptFrames.delete(held.frame);
    }
    if (code !== 1) {
      throw "voi-lut";
    }
  }
  keptFrames.set(held.frame, { facts, aspect });
  outstandingMiss = null;
  publication = { frame: held.frame, facts, aspect, epoch: stackEpoch, eligible: false, intent: miss.intent, generation };
  post({
    kind: "facts",
    id: miss.pageId,
    frame: held.frame,
    facts,
    intent: miss.intent,
    generation,
    aspect,
    via: "decode",
  });
}

/**
 * Validate one port message against the landed decode worker's two shapes.
 */
/** Strict scalar companion. No source parsing or camera arithmetic. */
function validateAspect(aspect, frame) {
  const keys = ["rowStep", "columnStep", "source", "status", "sourceFrame", "duplicates"];
  if (aspect === null || typeof aspect !== "object" || Array.isArray(aspect)
    || Object.keys(aspect).length !== keys.length || !keys.every(key => Object.hasOwn(aspect, key))
    || !Number.isFinite(aspect.rowStep) || aspect.rowStep <= 0
    || !Number.isFinite(aspect.columnStep) || aspect.columnStep <= 0
    || !Number.isInteger(aspect.source) || aspect.source < 0 || aspect.source > 4
    || !Number.isInteger(aspect.status) || aspect.status < 0 || aspect.status > 3
    || !Number.isInteger(aspect.duplicates) || aspect.duplicates < 0 || aspect.duplicates > 7
    || !Number.isInteger(aspect.sourceFrame) || aspect.sourceFrame < 0 || aspect.sourceFrame > 0xffffffff
    || aspect.sourceFrame !== (aspect.source === 2 ? frame : 0)
    || (aspect.source === 4) !== (aspect.status === 3)
    || (aspect.status !== 0 && (aspect.rowStep !== 1 || aspect.columnStep !== 1))) throw "attribute";
  return { rowStep: aspect.rowStep, columnStep: aspect.columnStep, source: aspect.source,
    status: aspect.status, sourceFrame: aspect.sourceFrame, duplicates: aspect.duplicates };
}

function validatePortMessage(data) {
  if (data === null || typeof data !== "object" || Array.isArray(data)) {
    throw invalid("InvalidOptions", "render port message is not an options object");
  }
  if (data.kind === "frame") {
    optionsModule.refuseUnknownOptions("RenderPortFrame", data, PORT_FRAME_KEYS);
    const frameId = u32IndexOf(data.frameId, "frameId");
    const meta = data.meta;
    if (meta === null || typeof meta !== "object" || Array.isArray(meta)) {
      throw invalid("InvalidOptions", "render port frame meta is not an options object");
    }
    optionsModule.refuseUnknownOptions("HandoffMeta", meta, HANDOFF_META_KEYS);
    if (!(data.buffer instanceof ArrayBuffer)) {
      throw invalid("InvalidValue", "render port frame buffer is not an ArrayBuffer");
    }
    u32IndexOf(meta.series, "handoff series");
    u32IndexOf(meta.instance, "handoff instance");
    u32IndexOf(meta.frame, "handoff frame");
    u32IndexOf(meta.bytes, "handoff bytes");
    if (meta.bytes !== data.buffer.byteLength) {
      throw invalid("LengthMismatch", "render port frame length disagrees with its handoff meta");
    }
    // F-247. A masked frame's own field. The buffer is the mask's wire
    // form, at least its 44-byte header, and it goes to the session after
    // the frame commit. It is never relayed to the page.
    let mask;
    if (Object.hasOwn(data, "mask")) {
      if (!(data.mask instanceof ArrayBuffer)) {
        throw invalid("InvalidValue", "render port frame mask is not an ArrayBuffer");
      }
      if (data.mask.byteLength < 44) {
        throw invalid("LengthMismatch", "render port frame mask is shorter than its header");
      }
      mask = data.mask;
    }
    // F-300. A VOI LUT item's wire, at least its 16-byte header. The
    // session validates the rest when it accepts it after the commit.
    let voiLut;
    if (Object.hasOwn(data, "voiLut")) {
      if (!(data.voiLut instanceof ArrayBuffer)) {
        throw invalid("InvalidValue", "render port frame VOI LUT is not an ArrayBuffer");
      }
      if (data.voiLut.byteLength < 16) {
        throw invalid("LengthMismatch", "render port frame VOI LUT is shorter than its header");
      }
      voiLut = data.voiLut;
    }
    return { kind: "frame", frameId, buffer: data.buffer, meta, mask, voiLut };
  }
  if (data.kind === "facts") {
    optionsModule.refuseUnknownOptions("RenderPortFacts", data, PORT_FACTS_KEYS);
    if (!Number.isSafeInteger(data.id) || data.id < 0) {
      throw invalid("InvalidValue", "render port facts id is not a correlation id");
    }
    return {
      kind: "facts",
      id: data.id,
      frame: frameIndexOf(data),
      facts: data.facts,
      aspect: data.aspect,
      generation: u32IndexOf(data.generation, "facts decode generation"),
    };
  }
  throw invalid("InvalidOptions", "render port message kind is not frame or facts");
}

/**
 * Whether one raw port message presents the facts envelope's kind, before
 * any validation. The read only qualifies routing; it accepts nothing.
 */
function isPortFacts(data) {
  return (
    data !== null &&
    typeof data === "object" &&
    !Array.isArray(data) &&
    data.kind === "facts"
  );
}

async function dispatchPort(data) {
  if (canvasFaulted) return;
  if (!poisoned && sourceActive && sourceKind === 1) {
    if (data !== null && typeof data === "object" && data.kind === "waveform") await receiveWaveform(data);
    return;
  }
  if (!poisoned && data !== null && typeof data === "object" && data.kind === "waveform") return;
  if (poisoned) {
    post({ kind: "trap", code: lastTrapCode });
    return;
  }
  /** The current miss a raw facts envelope qualified against, before any
   * strict validation. Qualification authorizes error routing to the
   * stored page show id only, never a native action. */
  let qualifiedMiss = null;
  try {
    if (isPortFacts(data)) {
      const miss = outstandingMiss;
      // Error-routing qualification, before any schema refusal translation:
      // the raw envelope's correlation id must be exactly the odd id derived
      // from the current miss's own intent. With no current miss, or with an
      // invalid, missing or retired id, the envelope is ignored whole with
      // the frame that FIFO preceded it: no refusal, no raw decode id on the
      // page channel, no tracking. Numeric age or arrival order decides
      // nothing.
      if (!sourceActive || miss === null || data.id !== decodeRequestId(miss.intent)) {
        pendingBuffer = null;
        return;
      }
      qualifiedMiss = miss;
      // The paired buffer is consumed before strict validation, so a
      // malformed current envelope cannot leave an invalid pair for a retry
      // to trip over. The miss itself is preserved: a sound retry under the
      // same intent still commits.
      const held = pendingBuffer;
      pendingBuffer = null;
      const message = validatePortMessage(data);
      if (message.frame !== miss.frame || message.generation !== miss.decodeGeneration) {
        // Schema-valid but not this miss's frame or bound decode source:
        // dropped whole, like every retired reply, with no current failure.
        return;
      }
      if (held === null || held.frame !== message.frame) {
        throw "frame";
      }
      commitHeld(held, message, miss);
      return;
    }
    const message = validatePortMessage(data);
    if (!sourceActive) {
      throw "staged";
    }
    if (pendingBuffer !== null) {
      // FIFO: a frame whose facts never arrived is dropped when its
      // successor arrives, and the loss is reported.
      pendingBuffer = null;
      post({ kind: "status", ok: false, code: "frame" });
    }
    pendingBuffer = {
      frame: message.meta.frame,
      buffer: message.buffer,
      meta: message.meta,
      mask: message.mask,
      voiLut: message.voiLut,
    };
  } catch (error) {
    // A failed port envelope retires the FIFO-held buffer: a rejected frame
    // must never become the payload of facts that follow it, and a rejected
    // pair must leave no invalid bytes for a retry to trip over. The current
    // miss and the prior publication are untouched, so a sound pair retry
    // still commits. The facts path already consumed its buffer before its
    // own validation, so this only ever retires a frame-path hold here.
    pendingBuffer = null;
    // A frame message carries no RPC id by contract, and an unqualified
    // port message borrows none: the refusal names the stored page show id
    // only through the qualified miss, or carries no id at all.
    replyRefusal(qualifiedMiss === null ? null : qualifiedMiss.pageId, error);
  }
}

/**
 * The correlation id a partially valid message still carried, or null.
 */
function correlationIdOf(data) {
  if (data !== null && typeof data === "object" && !Array.isArray(data)) {
    const id = data.id;
    if (Number.isSafeInteger(id) && id >= 0) {
      return id;
    }
  }
  return null;
}

async function dispatch(data) {
  if (canvasFaulted) return;
  if (poisoned) {
    post({ kind: "trap", code: lastTrapCode });
    return;
  }
  let request = null;
  try {
    request = validateRequest(data);
    if (request.kind === "status") {
      replyStatus(request);
    } else if (request.kind === "stage") {
      await runStage(request);
    } else if (request.kind === "commands") {
      await runCommands(request);
    } else if (request.kind === "ecg-view") {
      await runEcgView(request);
    } else if (request.kind === "resize") {
      await runResize(request);
    } else if (request.kind === "show") {
      await runShow(request);
    } else if (request.kind === "settle") {
      await runSettle(request);
    } else if (request.kind === "capture") {
      startCapture(request);
    } else if (request.kind === "cancel-capture") {
      if (pendingCapture?.id === request.id && pendingCapture.generation === request.generation) {
        pendingCapture = null;
      }
    } else {
      await runRelease(request);
    }
  } catch (error) {
    replyRefusal(request === null ? correlationIdOf(data) : request.id, error);
  }
}

/**
 * The one counted adapter attempt site. AC14: the normal route never runs
 * it, the arming positive control runs it once, and no other line in this
 * file names the adapter API.
 */
function countedRequestAdapter(...args) {
  adapterRequests += 1;
  return navigator.gpu.requestAdapter(...args);
}

function probeAdapterOnce() {
  try {
    const attempt = countedRequestAdapter();
    if (attempt !== null && typeof attempt === "object" && typeof attempt.then === "function") {
      attempt.catch(() => {});
    }
  } catch {
    // The count is the evidence; a refused attempt is still an attempt.
  }
}

// The one counted WebGL2 attempt site, installed once per realm. The CPU
// raster's own 2d context is not an attempt; a WebGL2 context request by
// anything in this realm is counted and nothing else. Production has one
// module evaluation per realm, so the wrapper carries no marker: a test
// harness that re-evaluates this module isolates the prototype in its own
// fixture.
if (
  typeof OffscreenCanvas === "function" &&
  typeof OffscreenCanvas.prototype?.getContext === "function"
) {
  const previousGetContext = OffscreenCanvas.prototype.getContext;
  const countedGetContext = function (kind, options) {
    if (kind === "webgl2") {
      webglContextAttempts += 1;
    }
    return previousGetContext.call(this, kind, options);
  };
  OffscreenCanvas.prototype.getContext = countedGetContext;
}

/** The named observable probe (AC14): a plain copy of the two counters. */
self.__ocelliWorkerCounters = () => {
  return { adapterRequests, webglContextAttempts };
};

/** The named release probe (AC6): the counted render session cache releases. */
self.__ocelliReleaseCount = () => cacheReleases;

// Definitions and leaf modules are ready. Release the queued first messages
// into the same FIFO used for every later request.
startDispatch();
