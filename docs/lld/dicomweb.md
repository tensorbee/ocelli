# DICOMweb

**F-IDs that contributed:** F-021, F-101, F-198, F-230, F-224, F-245, F-249, F-202, F-257, F-299, F-319, F-144, F-145, F-146, F-147, F-148, F-149
**Last updated:** 2026-12-26

The DICOMweb path has two explicit owners. `@ocelli/core` owns HTTP fetch,
authentication injection, status handling, content negotiation, and
cancellation. `ocelli-dicom` owns a transport-neutral response contract,
DICOM JSON projection, multipart parsing, and Part 10 parsing. No Rust source
type performs I/O and no TypeScript code interprets DICOM metadata.

## Study results from separate archives

The native viewer accepts optional `OCELLI_VIEWER_ANNOTATIONS_STUDIES_URL`
and `OCELLI_VIEWER_AI_STUDIES_URL` when an image archive is configured.
`/dicweb/study-sources` publishes the configured roles separately from the
legacy image configuration. The native URL validator supplies the exact
origins admitted by the image page's content policy.

The browser browses the displayed Study Instance UID on the selected result
archive. A dedicated provider for each action carries the archive request and
its validated WADO instance receipt. A changed viewport or selected archive
retires the pending result. Accepted results live with the displayed remote
source. A failed replacement leaves the previous result visible.

The native result route rechecks the requested WADO identity. On a single
acquired image it projects qualified TID 1500 measurement groups and exact
grid binary SEG outlines. It uses the same held image bytes that backed the
display and checks frame, dimensions, orientation, spacing and position for
the segmentation. The page uses the aspect from the settled render worker.
For a whole slide the session admits 2D VOLUME ANN graphics referenced to
its finest total pixel matrix. The overlay follows the presented slide camera.

## Study search in the showcase

The DICOMweb panel passes the entered literal Patient ID and optional
closed Study Date filter to `DicomwebProvider.searchStudies`. It requests at
most 25 rows in one call and stops at 1,000 rows. The exact same filter is
captured across pages until the user edits or replaces it. Each request
checks its own abort controller and the workspace epoch before publication.
A completed unfiltered list can remain selectable after a source release.

The native QIDO projection emits a validated calendar `studyDate` for a
single DICOM DA value. The TypeScript provider validates the exact optional
field before exposing it to the viewer. Empty or absent dates show as
unknown. An invalid date refuses the result. The displayed rows identify
the study by UID. The panel uses the entered ID only for the search.

## Endpoint scope

`DicomwebClient` accepts separate Studies Service and WADO-URI URLs plus an
injected `fetch` function. The caller can add authentication inside that
function without exposing credentials to Ocelli.

The client supports these bounded GET operations:

- QIDO-RS study, series, and instance searches
- WADO-RS retrieval of one instance
- WADO-RS retrieval of an explicit nonempty frame list
- WADO-URI retrieval of one DICOM instance

Each QIDO matching attribute appears once. UID List matching uses one
comma-separated value. Only `includefield` repeats. `limit`, `offset`, and
`fuzzymatching` remain explicit options. The unsupported
`emptyvaluematching` and `multiplevaluematching` controls are reserved and
cannot escape through generic filters. WADO-URI always supplies
`requestType=WADO`, `studyUID`, `seriesUID`, `objectUID`, and
`contentType=application/dicom`.

Every study, series, instance, and WADO-URI object UID is validated before URL
construction or fetch. PS3.5 section 9.1 permits nonempty decimal components
separated by dots, forbids a leading zero except for the component `0`, and
limits the complete UID to 64 characters. Empty values, dot segments,
non-decimal components, leading-zero forms, and longer values are
`InvalidRequest`.

Automatic retry, authentication refresh, whole-study retrieval, whole-series
retrieval, rendered WADO-URI output, response caching of its own, and timeout
policy are outside this contract.

## Transport validation and errors

TypeScript requires HTTP success before reading the response body. It then
validates the outer content type before performing a bulk write. The stable
transport error classes are `InvalidRequest`, `Network`, `Aborted`,
`HttpStatus`, and `ContentType`. Only `HttpStatus` retains the numeric status.
Errors never retain a URL, UID, header, query, credential, or response body.

`DicomwebError` extends `OcelliError`, so `instanceof OcelliError` catches it.
Its `name` is `DicomwebError`, its `code` is one of the five transport classes,
its message is fixed per code, and it carries no `cause`.

An unknown own key on `DicomwebClientOptions` or `QidoSearchOptions` is not a
transport class. It is `OcelliError` code `UnknownOption`, raised before any
fetch, and `error.option` names the refused key and nothing else. The
constructor throws it. `searchStudies`, `searchSeries` and `searchInstances`
reject their promise with it. `postWadoInstance` refuses an unknown key on
`WadoInstanceRequest` the same way. A value that is not an options object is
`InvalidOptions`. `docs/lld/public-api.md`, "Options and refusals", holds the
rule.

The injected fetch receives the caller's `AbortSignal` unchanged. Ocelli does
not retry a rejected fetch.

## The fetch cache mode

Every request is sent with a fetch cache mode. `DicomwebClientOptions` takes
an optional `cache`, and `postWadoInstance` takes the same field on
`WadoInstanceRequest` and passes it through. The accepted values are
`"no-cache"`, `"no-store"`, `"reload"` and `"default"`, and the default is
`"no-cache"`. `"no-cache"` uses a stored response only after a conditional
request to the server, which closes the RFC 9111 heuristic freshness path a
server sending no `Cache-Control` would otherwise open, and a server with
validators answers 304 so an unchanged object is not downloaded twice.
`"default"` is an explicit opt-in to the browser's heuristics.
`"force-cache"` and `"only-if-cached"` return a stored response whether or
not it is stale, and are refused at construction with `DicomwebError` code
`InvalidRequest` before any fetch, as is any other string. A proxy or a
service worker between the browser and the server is outside what a cache
mode controls.

## Bulk boundary

`writeDicomwebResponse` lives in `bulk.ts`, an existing allowed linear-memory
view site. It allocates first, creates one fresh view after allocation, copies
the complete response once, and commits once with a `DicomwebResponseKind`.
The kinds are QIDO JSON, WADO-URI Part 10, WADO-RS instances with a boundary,
and WADO-RS frames with a boundary and media type.

The sink is an interface exercised by fixtures. F-101 built the live Session
command channel, its ticketed allocation and its frame commit. It did not
build `commit_dicomweb_response`, and F-021 still exposes no wasm function and
invents no Part 10 ingress. That response commit is an open boundary gap with
no scheduled F-ID, recorded here rather than left as an implied promise.

The example page fetches one WADO-RS instance through `DicomwebClient` and
posts that response body to its worker. The body is the multipart envelope.
The worker also keeps the boundary from that response. The worker copies the
bytes into the session bulk slot with `holdSessionBytes`. That ticket is the
session's only bulk slot, so a later frame or command allocation refuses
until the ticket is released. It does not call `commit_dicomweb_response`,
and that wasm entry is still absent. The worker binds one offscreen canvas,
commits one monochrome stored sample through the existing frame commit, and
publishes with `publishCpuCanvas`. The page shows the tier string from
`resolvedTier` and whether that publish returned. A failed load rejects
`loadCore` with `CoreLoadFailed` and leaves `coreAvailable()` false.

## Rust source contract

`SeriesSource::consume` accepts a `SourceResponse` containing owned bytes and
an explicit representation kind. `DicomwebSource` returns one of three
`SourceBatch` variants:

- `Query(Vec<MetadataSet>)`
- `Instances(Vec<ParsedDicom>)`
- `Frames(EncodedFrames)`

WADO-URI parses one Part 10 object directly. WADO-RS instance parts each pass
once through `parse_part10`. Encoded frames retain one owned multipart body
and ordered payload ranges into it. `part_bytes` borrows each range without a
second payload allocation or decode.

The bounded borrowed path, `DicomwebSource::consume_borrowed`, also accepts a
WADO-URI Part 10 body since F-299. It parses through
`parse_part10_with_limits` with the route's decoded cap, so the 128-byte
preamble and `DICM` are required, PS3.10 7.1, and a parse error maps as the
multipart arm's does, with part index 0. `instance_identity` reads an
instance's Study, Series and SOP Instance UIDs once, each present as UI with
one value, with one trailing NULL pad stripped, PS3.5 6.2, and in PS3.5 9.1
syntax, and refuses any other member as `InvalidValue` without echoing it.
`requested_instance_identity` reads through it and then compares, so the
reading rule exists once. The decode module's `stage_part10` stages a Part 10
body fetched by URL through this arm and takes its identity from the file.

`SourceError` reports only a structural class plus a safe attribute or part
index and the patient-safe `ParseError` class. It stores no response values,
identifiers, header text, payload bytes, or upstream parser message.

## Multipart handling

The parser requires a declared boundary from the validated outer content
type. The boundary must be 1 to 70 legal MIME boundary characters and cannot
end in a space. Delimiters are recognized only as exact CRLF-framed boundary
lines with either a next-part or closing suffix. A boundary-like substring in
frame or Part 10 bytes is payload unless it has that complete framing.

Each part must begin with one nonempty `Content-Type`, one nonempty
`Content-Location`, and exactly one of `Content-Length` or `Transfer-Encoding`
in that order. A decimal `Content-Length` must equal the delimited payload
length. Duplicate or conflicting required headers are refused. Instance parts
require `application/dicom`. Frame parts require the caller-selected media
type including an order-independent comparison of its parameters. The full
per-part spelling and transfer-syntax parameter remain observable.

Required header names use the exact field-name grammar, so whitespace before
the colon is not normalized away. Content-Location is parsed as an RFC 3986
URI reference through `uriparse`. Absolute URIs and legal relative references
are accepted. Its spelling is discarded after validation and never enters a
`SourceError`.

## DICOM JSON projection

QIDO responses must be one top-level array of data-set objects. Attribute keys
must be uppercase eight-digit hexadecimal tags and every attribute must carry
a valid explicit `vr`. No carrier means a present empty element. Exactly one
of `Value`, `BulkDataURI`, or `InlineBinary` may be present. A
duplicate-detecting deserialization visitor rejects repeated JSON object
members before `serde_json::Value` can collapse them, including equal Tag keys
inside sequence item data sets. The resulting public error is structural and
retains no object name or response value.

Projection reuses F-017 `MetadataSet` and `MetadataElement` constructors. It
preserves array order and multiplicity, text source spelling, typed null slots,
signed and unsigned numeric widths, exact SV and UV strings, PN component
groups, AT values, ordered SQ items,
binary carrier identity, and absence versus present empty. Binary carrier VR
and canonical base64 validation stay centralized in the F-017 constructors.

`MetadataValue::WithNullSlots` stores the exact total multiplicity, strictly
increasing empty positions, and a compact existing typed value. Its checked
constructor rejects inconsistent counts, out-of-range or duplicate positions,
nesting, SQ, and binary carriers. Accessors expose both null positions and the
mapping from an original position to the compact typed index. An all-null
Value array retains its multiplicity. Empty SQ items remain empty JSON objects,
and SQ null slots are refused.

## The viewer provider and its native routes

F-245 adds `DicomwebProvider` in `packages/core/src/dicomweb-viewer.ts`,
exported from `@ocelli/core`. It composes on top of the unchanged
`DicomwebClient`: the client keeps fetch, status handling, abort and the
bounded delivery branch, and the provider adds typed QIDO envelopes and one
staged WADO-RS instance. Its constructor takes `studiesServiceUrl`,
`wadoUriUrl` and `fetch`. The methods are `searchStudies`,
`searchSeries(studyUid)`, `searchInstances(studyUid, seriesUid)`,
`fetchSelectedInstance(identity)`, `readStagedInfo`, `takeStagedInstance`,
`releaseStaged`, `cancelPending` and `dispose`.

A QIDO envelope is frozen and carries `level`, `capturedScope`, `rows`,
`sourceNonce` as 32 lowercase hex, `generation` as a safe decimal no greater
than 9007199254740991, and `rawBodySha256`. Study scope has zero keys, series
scope exactly `studyUid`, and instance scope exactly `studyUid` and
`seriesUid`. Study rows carry only `studyUid`, series rows `seriesUid` plus an
optional `returnedStudyUid`, and instance rows `instanceUid` plus optional
`returnedStudyUid` and `returnedSeriesUid`. The Rust decoder validates the
shapes and the parent matching, and no browser JavaScript parses upstream
DICOM JSON.

`fetchSelectedInstance` stages one instance. The staged receipt is deeply
frozen and carries the nested `Readonly` `InstanceIdentity`, `rawBodySha256`,
`sourceNonce`, `generation`, `byteLength` and a representation of field
`wado-rs-instances` and the validated boundary. `takeStagedInstance(expected)`
deep-compares every field against the caller's expected receipt and returns
the owned body once, and stale, missing or already taken state returns null.
A new intent or a cancel releases the staged body only. The fetch path itself
still runs no decode or render. F-202's Display then draws the staged body in
the active cell through the browser decode and render workers: the page takes
the body once, transfers it to the decode worker, and `stage_body` there runs
the bounded parse once and keeps the parsed attributes, so the body is taken
once and Display is disabled until a genuine refetch of the remembered
triple. Show local returns the panel to its idle line, "The DICOMweb panel
is idle.", and a worker trap writes the refetch trap sentence, "The remote
workers failed. Fetch the instance and display it again." The worker
route refuses the body with named codes, the expected triple mismatch before
decode and the transfer syntax and the declared window shape before any
window is resolved, and a refused body draws nothing new.

F-249 gives the Headers sheet the staged instance's rows. At stage time
`StagedDecode::stage_body` in `crates/ocelli-wasm/src/remote.rs` copies the
frame bytes it decodes from, then calls `ParsedDicom::empty_pixel_data`, so
the kept parse holds the top-level Pixel Data header, its tag and VR, with an
empty value, and a `RecordedPixel` beside it taken before the edit: the value
length of a native value or the fragment sum of an encapsulated one, the
figure the walk's byte-count note shows. The parse's out-of-order flag is
unchanged. Three decode-module exports serve the sheet. `metadata(study,
series, instance)` refuses `not-staged` with nothing staged, `not-image` for a
staged waveform, which keeps no parsed object, and `wrong-uid` for another
triple, each before the walk and with no row buffer held, then
writes `metadata_rows_json_parsed_with_pixel_lengths` of the kept parse into
one `String` sized by a counting pass and refreshes the facts record's parse
count at offset 68 from the live counter. No parse runs. `metadata_ptr` gives
the buffer's address and `release_metadata` frees it. The decode worker's
`metadata { kind, id, requestToken, generation, decodeGeneration, study,
series, instance }` message follows the waveform replies' two generations:
`generation` is the page's remote generation token, echoed untouched, and
`decodeGeneration` is the worker's per-stage counter, refused `InvalidValue`
on a mismatch before any export. It copies the rows out through
`exportDecodedFrame`, calls `release_metadata` after the copy, also when the
copy fails, reads the parse count from the live record after the walk, and
replies `{ kind, id, requestToken, generation, decodeGeneration, study,
series, instance, parseCount, rows }` with the rows as JSON text and no
transfer list. `id` is the worker's correlation id, the only field a refusal
shares with its request. A
poisoned worker answers with the plain trap and calls no export. The rows
carry patient values and are never logged. For one instance the decode
route's JSON is byte-identical to the local route's, which
`crates/ocelli-wasm/src/remote.rs` asserts for a native and an encapsulated
instance in ascending and out-of-order streams.

`openHeaders` hands a remote-owned active cell to `openRemoteHeaders`, which
sets `remoteHeadersSheet = { token, vp, painted }` and posts one `metadata`
message with `id`, `requestToken`, `generation`, `decodeGeneration` and the
triple from `owner.identity`, `painted` turning true when the remote rows
paint. `remoteHeadersReply` checks the reply in order. The `id` must name the
pending request, else the reply is dropped. A wrong `requestToken` on that id
shows the D6 sentence and settles. The page-side token, `headerToken` against
the current sheet token, must match, else dropped. `generation` must equal
`remoteEpoch`, `decodeGeneration` the owner's, the triple `owner.identity`,
and the cell must still show its remote frame, any failure painting nothing.
Refusals `{ kind: "status", ok: false, code, id }` arrive through the pending
map by `id`. `not-staged`, `not-image` and `wrong-uid` show their registered
sentences, every other code the D6 sentence, "the rows could not be read.
Display again and reopen the sheet.", and `Object.hasOwn` gives a code named
like an inherited property, `constructor`, D6. `remoteHeadersSettle()` at the
top of `remoteRelease` shows D6 at once for a pending request and drops a late
reply. When the open sheet shows remote rows, `remoteRelease` empties
`headerRows`, shows D6 in their place, points Checks at the cell's local file
and returns the badge through `syncChecksBadge`, so no remote row stays over a
cell that is now local. A trap on a committed owner's pair releases that
viewport and its derived remote MPR planes. A trap during an uncommitted
replacement shuts down the candidate and keeps the held source. After the
committed viewport is released, its open sheet shows D6 and Headers opens
local rows until the next successful Display. `closeModal` clears
`remoteHeadersSheet` and
so does the local `openHeaders`. The token check in `remoteHeadersRelease` is
kept, so a release never acts on a sheet record from an earlier sheet: a trap
on another cell's pair leaves an open local sheet and its Checks unchanged.
The page keeps no trap flag, because
`remoteStillOwner` already refuses a dead pair. `remoteCanvasFault` calls
`remoteHeadersRelease(false)`, the sheet half of that path, so a pending
request settles with D6 while the failure card, the owner and the remote cell
stay, Checks keeping its remote sentence, because the cell is still remote.
The Active cell action keeps the single-source handoff. The Current and
Prior actions admit two committed owners. Each is keyed to its own
viewport, with a third pair available during a replacement. The page
routes frame and diagnostic replies by their captured pair and generation.
Closing a role consumes a late body for that role without cancelling the
surviving volume source. A remote display checks both the admitted local
selection and the held image in the opposite role before starting and before
first publication. A local replacement checks any committed or starting remote
study in the opposite role. The MPR preset preserves occupied reading roles
outside its source even when it starts from a third cell. Each live owner can
retain its bounded Checks report.
The visible badge and the pending job follow the selected Checks target.
A released remote cell with no local image never reads "Checking." but
returns Checks to its state before any file was shown, with no rows, the
table hidden and scope, modules and message empty. The new state
`headerSentence` is set by `showHeaderMessage` and reset by both openers.
`paintHeaderRows` shows it again when `headerRows` is empty, so typing in
the filter or clearing it keeps the sheet's sentence on the local and the
remote route alike. The page never logs the rows and never writes a value
with `innerHTML`. The
sheet's functions use no GPU API, and the remote sheet paints the same rows
with WebGPU and WebGL2 taken away from the page.

The native viewer serves `GET /dicweb/config` with the two full URLs when the
pair of `OCELLI_VIEWER_STUDIES_SERVICE_URL` and `OCELLI_VIEWER_WADO_URI_URL`
startup values is present, and answers the probe with a JSON null body when
the pair is absent, so an unconfigured page load logs no missing route. A URL
pair on port 0 is refused at startup, because a browser cannot fetch it. The
native `POST /dicweb/qido` and `POST /dicweb/instance` routes exist only when
the pair is present, and answer with the `X-Qido-` and `X-Wado-` prefixed
metadata headers then. The reply serialization cap belongs to the viewer
layer, at a fixed
16 MiB reply with a 2 MiB query body cap, a 32 MiB encoded instance cap and a
128 MiB decoded cap. The parser limits live in `crates/ocelli-dicom`, and
`docs/lld/dicom-ingest.md` records their signatures.

## Whole-slide frame delivery

The showcase has a dedicated lazy controller for slides. It appends the
Studies, Series and metadata or Frames resource segments to the same
configured service root as the DICOMweb browser. Browser requests use
CORS without credentials and reject redirects. Native `/slide/` routes
accept the bounded response bodies from the browser and do not connect
to the archive. The session nonce scopes planning, admission and reuse
to the open slide. The browser reserves the nonce before retrieving
metadata. A close cancels both pending admission and a live session.
Frame cache misses return an empty response and
the controller fetches the requested frame from the archive.

The [whole-slide DICOM ingest contract](dicom-ingest.md#dicomweb-whole-slide-tiles)
defines admitted metadata, frame identity and cache bounds.

A visible SOP's deferred ICC BulkDataURI is resolved relative to the
retrieved metadata URL and constrained to the same archive origin.
The browser sends a bounded raw octet stream or one matching multipart
part to the native profile route. A redirection, credentials or a
fragment is refused. Native commits the disposition once per admitted
source and SOP before its visible RGB tiles are eligible for caching.
Closing a source invalidates late profile and frame replies.

A channel composition first sends the camera and selected channels to
`/slide/blend-plan/`. The native plan owns the ordered input frames in
each tile group. Its source nonce and increasing revision scope
`/slide/blend-input/` and `/slide/blend/`. Input cache misses trigger
the same bounded WADO frame request as the ordinary route. The
composition reply carries a missing-channel count and the assembled
sRGB tile. A newer generation cannot use an old group's identity.
`/slide/blend-profile/` settles a supported palette profile for its
specific optical path and SOP, using the same same-origin bulk rules
as the ordinary RGB path.

## Targets

The Rust implementation has no browser API, `wasm-bindgen`, or target-specific
code. It uses the workspace `serde` and `serde_json` dependencies and compiles
as part of `ocelli-dicom` for native and `wasm32-unknown-unknown`. Fetch
remains in the TypeScript shell.

The CPU CI floor runs the standalone decode-worker suite through
`bin/ocelli.sh gate test` with default features disabled. This exercises
the native `remote_independent` integration target, including its Part 10
and multipart cases. Browser evidence comes from the viewer-browser gate.


### Whole slide in Compare

The native slide-open reply includes the admitted Slide Frame of Reference
UID. Mixed Compare places the active Pyramid alongside local volume
placements. Moving the slide reuses its mounted controller and native
session. Closing or replacing the slide retires its current frame jobs
and releases the session as on the standalone route.

A selected correlation point on a slide uses the committed single-path
draw and the covered tile. The annotation route resolves its level
pixel centre through the live slide session's matrix origin, row and
column basis, spacing and admitted focus. Slide Z is converted from
micrometres once when forming millimetre coordinates. Locating a
patient-projected point on the slide also checks its focal plane.
