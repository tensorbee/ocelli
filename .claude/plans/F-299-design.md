# F-299, Part 10 by URL

**Status**: approved
**Epic ref**: E17.6
**Sprint**: S52
**Estimate**: 1w in the backlog. Re-sized at design to 3.5 to 4 days for the whole feature, provisional, of which 2 to 2.5 days are this story's Rust half and 1.5 days are the worker handler slice that routine decision 9 books inside F-300
**Implementer**: a Claude agent for the Rust half, steps 1 and 2 below. A Claude agent writes the worker handler as F-300's slice F, by routine decision 9. Every change is reviewed by a separate Claude agent who is not its author (operator, 2026-12-08, S52 design round, no GLM).
**Earlier draft**: `.claude/scratch/s50-designs/R1.md`, read on `sprint/s49` at `c0f27333`. Every reference below was re-read on `sprint/s52` at `7b70c908`, and the target on `feature/operator-workspace`, read-only.

## Normative source, transcribed

### HLD section 24, `docs/hld/21-worker-protocol.md`

```text
main -> decode : { kind:'decode', seriesId, frameIndex, buffer } [transfer]
decode -> render : { kind:'frame', frameId, buffer, meta } [transfer]
main -> render : { kind:'commands', buffer } [transfer]
render -> main : drained event ring [copy]
```

> Three roles: the main thread, N decode workers each with its own WebAssembly instance, and one render worker owning the GPUDevice and every OffscreenCanvas. Decode workers never touch the GPU, the render worker never decodes.

Semicolons in the HLD prose quoted here are rendered as commas, because `.claude/plans/` is prose-checked.

D-34 amends the decode line: F-202 "stages the body once per displayed instance, runs the bounded parse once at stage time, keeps the parsed attributes and sends frame indexes afterwards, releasing the body at replacement, at leaving the remote source and at a trap respawn".

### HLD section 10, `docs/hld/07-concurrency-and-typescript.md`

> - Framework bindings, DICOMweb fetch and authentication

listed under "What stays TypeScript".

### Decision D3

"Pixels never cross the boundary." The encoded body is not a pixel. This story fetches it in the decode worker, so it never sits on the main thread either.

### The parser's own definition, `crates/ocelli-dicom/src/dicomweb.rs:30-31`

```rust
/// One WADO-URI `application/dicom` Part 10 object.
WadoUriPart10,
```

### DICOM

PS3.10 section 7.1, the Part 10 file: a 128-byte preamble, the four bytes `DICM`, then File Meta Information. `parse_part10_with_limits` requires both (`crates/ocelli-dicom/src/parse.rs:350`). PS3.5 section 9.1, UID syntax, and section 6.2, one trailing NULL pad on a UI value, are the rules `instance_uid_text` already applies (`dicomweb.rs:265-306`).

### The incumbent, read-only from the target

`frontend/src/viewer/cornerstone.ts:214-219`, verbatim:

```ts
export function imageIdFor(url: string): string {
  // The WADO loader takes the dataset URL from the part before frame.
  const frame = /[?&]frame=(\d+)$/.exec(url)
  const file = frame ? url.slice(0, frame.index) : url
  return `wadouri:${file}${file.includes('?') ? '&' : '?'}_cb=${cacheToken}${frame ? `&frame=${frame[1]}` : ''}`
}
```

The vendored `cornerstoneWADOImageLoader-4.1.5/cornerstoneWADOImageLoader.min.js` parses the image ID, quoted as data:

```text
o=n.indexOf("frame=");if(-1!==o){var a=n.substr(o+6);t=parseInt(a,10),n=n.substr(0,o-1)}return{scheme:e.substr(0,r),url:n,frame:t}
```

then fetches `url` once with `XMLHttpRequest` `get`, `responseType="arraybuffer"`, caches the data set by `url` (`dataSetCacheManager`), and decodes frame `frame`, default 0, from it (`He(e,t)` with `arguments[2]` defaulting to 0). So `frame=N` is a 0-based frame index into the whole file, and every frame of one file shares one fetch.

The target's URLs, from the inventory and re-read: `/files/{acc}/{series}/{sop}.dcm?view={orig,pseudo,anon}` (`StudyPage.tsx`), `{REFINE}/sources/{id}/series/{uid}/instances/{sop}.dcm` (`api/refine.ts`), and `/api/assurance/candidates/{cid}/items/{item}/files/{index}?side=..&frame=N` and `/series/{subject}/files/{index}?frame=N` (`AssuranceRefinement.tsx:221`, `:230`). The server routes take no frame parameter (`dicom_tools/viewer/routers/assurance.py:339-347`) and answer the whole file as `application/dicom` with `Cache-Control: no-store`. The target's CSP is `connect-src 'self'` and `worker-src 'self' blob:` (`dicom_tools/viewer/app.py:332-347`). Authentication is the session cookie, `credentials: 'same-origin'` (`frontend/src/api/client.ts:76`), and a 401 clears the session.

## What the specification does not cover

1. **Who fetches.** Section 24's `main -> decode` message carries a buffer and does not say who fetched it. This story fetches in the decode worker, so the main thread sends a URL and a frame index. That refines section 24 within D-34, since the decode worker still receives exactly the encoded bytes.
2. **Identity.** F-202's route requires the study, series and instance UIDs before staging (`remote.rs:729-730`). A plain URL carries none. This story reads the triple from the file through the rule `requested_instance_identity` already applies, made public once as `instance_identity`.
3. **Frame selection.** New, and it corrects the inventory. The inventory says "the server extracts one frame per URL (`?frame=N`), the client never uses the loader's `&frame=`". The code above says the opposite: the server returns the whole file and the loader decodes frame N, 0-based. This story takes the frame as its own argument and keeps the URL opaque, the operator's answer to Open question 1. F-301's `StackEntry` is this story's `FrameSource`, and the migration guide, F-306, maps the target's trailing `frame=N` to it.
4. **Reusing a fetched file.** The incumbent fetches a file once per URL and decodes every frame from it. This story keeps one staged instance per decode worker keyed by the exact URL string, so a second frame of the same URL decodes without a fetch, and the `_cb` token in a reloaded URL makes it a different key. A routine choice, made here. F-301 routes requests for one URL to the same pool worker, so the reuse holds within a view.
5. **Origin policy, body cap, status mapping and HTTP cache mode.** Routine decision 10 took "any `http:` or `https:` URL, the page's CSP decides". The target's `connect-src 'self'` makes that same-origin in the target. The cap is `MAX_STAGED_BYTES`, 64 MiB (`remote.rs:98`). The default `cache` is `"default"`, the browser's own behaviour for the incumbent's XHR, so the server's `no-store` governs. The target's own `api()` sends `"no-store"` and can pass it.

## Problem and reproducer

Trigger: the target's `/files/{acc}/{series}/{sop}.dcm?view=orig&_cb=7` is one Part 10 object served with a GET, inventory need 1. A multi-frame assurance file at `.../files/3?side=after` with frame 1.

Today, re-measured:

- `DicomwebClient.retrieveWadoUri` (`packages/core/src/dicomweb.ts:312-327`) builds only `requestType=WADO&studyUID=...`, so it cannot GET an arbitrary path.
- New since R1: `DicomwebProvider` (`packages/core/src/dicomweb-viewer.ts:517`) takes a `wadoUriUrl` but stages only `representation: { field: "wado-rs-instances" }` (`:399-406`) and fetches on the main thread. `postWadoInstance` (`instance-bytes.ts`) is WADO-RS too. Neither serves this need.
- `StagedDecode::stage_body` (`remote.rs:717`) parses only `WadoRsInstances { boundary }` (`:748-750`) and requires the triple (`:729-730`).
- `DicomwebSource::consume_borrowed` (`dicomweb.rs:600-640`, doc `:586-599`), the bounded parse `parse_bounded` calls (`remote.rs:1870-1891`), still refuses every kind but `QidoJson` and `WadoRsInstances`. The unbounded `SeriesSource::consume` (`dicomweb.rs:644-651`) knows `WadoUriPart10`, which the route cannot use. S50 index finding 7 still holds.
- No packaged decode worker exists yet. F-300 creates it.

Expected after: a URL and a frame index in, one staged instance whose frames decode on the existing `decode_staged` path, with no UID supplied.

### What changed since R1

The line references above moved. `DicomwebProvider` is new. The frame-selection finding (item 3) and the URL reuse rule (item 4) are new, so R1's "an identical repeated fetch re-fetches" is replaced. Routine decision 9 moved the worker handler into F-300, so this story's own write set shrank to the Rust half. A `staged_identity` export is added, because R1's AC4 decoded with "the file triple" but gave the worker no way to read it. Size: R1 said 3 to 4 days for everything. The Rust half is 2 to 2.5 days, the handler 1.5 days inside F-300.

## Scope, API and compatibility

In scope:

1. `ocelli-dicom`: `consume_borrowed` accepts `WadoUriPart10` through `parse_part10_with_limits` with `decoded_dataset_max: limits.decoded_max`, mapping `ParseError::SizeLimit` to `SourceError::SizeLimit` and any other error to `SourceError::InvalidPart10 { part: 0, error }`, the multipart arm's own mapping.
2. `ocelli-dicom`: public `instance_identity`, reading the three UIDs through the private `instance_uid_text` (`dicomweb.rs:270`). `requested_instance_identity` (`:332`) becomes `instance_identity` then the comparison, so the reading rule exists once.
3. `ocelli-wasm` decode module: `stage_body`'s post-parse tail factored into one private `stage_parsed`, then `stage_part10` and `staged_identity` beside it.
4. The worker's `fetch` message and the public option types, written in `stack-decode.worker.ts` as F-300's slice F. This plan owns their contract and acceptance.

Non-goals: Float Pixel Data `(7FE0,0008)` and Double Float Pixel Data `(7FE0,0009)` decode (routine decision 11, see the evidence rows), WADO-RS multipart by URL (F-202's route), a main-thread fetch helper, the folder viewer opening by URL (routine decision 12), parsing `frame=` out of a URL (Open question 1, answered: the caller passes the frame).

### Rust

```rust
// crates/ocelli-dicom/src/dicomweb.rs, re-exported from lib.rs
pub fn instance_identity(
    object: &DefaultDicomObject,
) -> Result<ExpectedInstanceIdentity, ExpectedIdentityError>;

// crates/ocelli-wasm/src/remote.rs, impl StagedDecode
pub fn stage_part10(&mut self, ticket: u32, len: u32,
                    study: &str, series: &str, instance: &str) -> Result<u32, RemoteError>;
pub fn staged_identity(&self) -> Result<&ExpectedInstanceIdentity, RemoteError>;

// the wasm exports, beside stage_body
#[wasm_bindgen(js_name = stage_part10)]
pub fn stage_part10(ticket: u32, len: u32, study: &str, series: &str, instance: &str)
    -> Result<u32, String>;
#[wasm_bindgen(js_name = staged_identity)]
pub fn staged_identity() -> Result<String, String>;
```

`stage_part10`: all three strings empty means take the triple from the file, all three non-empty means prove the file's triple equals them, anything else refuses `wrong-uid` before parsing. It returns the image frame count, as `stage_body` does, and every line after the parse is the shared `stage_parsed`. `staged_identity` answers the staged triple joined by `\`, PS3.5 section 6.2's value delimiter, which no UID can contain, or `not-staged`.

### Worker message, internal, inside F-300's packaged decode worker

```ts
// caller to decode worker
{ kind: "fetch", id: number, url: string, frame: number }
// decode worker to caller
{ kind: "fetched", id: number, ok: true, facts: ArrayBuffer }        // frame posted to the render port
{ kind: "fetched", id: number, ok: false, refusal: FetchRefusal }
```

The worker holds `{ credentials, headers, cache }` from its start message. For a URL equal to the staged URL it decodes `frame` with no fetch. Otherwise it calls `fetch(url, { credentials, headers, cache, signal })`. A non-2xx status refuses `http` with the status and cancels the body unread. A `Content-Length` above 64 MiB refuses `too-large` before reading, and the stream is read with the same cap enforced as it arrives. Only with the whole body in hand does it release the previous staged body, then `alloc`, hold, `stage_part10("", "", "")`, `staged_identity`, `decode_staged(frame, ...)`, as F-202's stage then decode do. A decode refusal keeps its `RemoteError` code.

### Public TypeScript, `@ocelli/core`

```ts
export interface StackFetchOptions {
  readonly credentials?: "same-origin" | "include" | "omit"  // default "same-origin"
  readonly headers?: Readonly<Record<string, string>>
  readonly cache?: RequestCache                               // default "default"
}
export interface FrameSource {
  readonly url: string    // absolute http(s), or relative to document.baseURI
  readonly frame: number  // 0-based frame index into the file, the loader's frame=
}
export type FetchRefusal =
  | { readonly code: "http"; readonly status: number }
  | { readonly code: "network" }
  | { readonly code: "too-large" }
  | { readonly code: "aborted" }
  | { readonly code: "not-part10" | "wrong-uid" | "frame" | "unsupported-syntax"
             | "decode" | "attribute" | "not-image" }
// StackWorkerOptions gains: readonly fetch?: StackFetchOptions
```

`StackFetchOptions` joins `OPTION_KEY_LISTS`, so an unknown key throws `UnknownOption` before any fetch, the F-230 rule. A relative URL is resolved against `document.baseURI` on the main thread, and any scheme but `http:` and `https:` throws `InvalidValue` before posting. A staged waveform answers `not-image`, because F-300's packaged worker drops the waveform branch.

Compatibility: `stage_body` and its export are unchanged, and a Part 10 body passed to it still refuses `not-part10`. `requested_instance_identity`'s callers, `stage_body` and the video seam, are unchanged. `DECODE_EXPORTS` (`scripts/pin_and_size_check.py:110`) grows by exactly `stage_part10` and `staged_identity`.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| F-301 stack view, show image N | the decode worker's `fetch` message | `{ url, frame }`, caller credentials, one URL routed to one pool worker | `fetched` with facts, or a `FetchRefusal` |
| decode worker `fetch` | `stage_part10`, `staged_identity`, `decode_staged` | 64 MiB cap, identity from the file, reuse on an equal URL | frame on the render port, facts to the caller |
| `stage_part10` | `parse_bounded` with `WadoUriPart10`, `instance_identity` | one parse per stage, counted at record offset 68 | frame count or a `RemoteError` code |
| `requested_instance_identity`, unchanged callers `stage_body` and the video seam | `instance_identity` then compare | unchanged | unchanged |
| `SeriesSource::consume`, unchanged | untouched | unbounded | unchanged |

Units: `frame` is a 0-based index, `status` an HTTP status, sizes bytes. The worker owns the fetch, the cap and the release order. The caller owns the URL and its cache token.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| nothing staged | `fetch` of a valid Part 10 URL, frame 0 | staged under that URL, frame decoded, facts replied | none |
| A staged under URL u | `fetch` of u, frame 2 | frame 2 decoded from A, no network request | `frame` if past the count, A stays staged |
| A staged under u | `fetch` of v | v's body read in full, then A released (`release_body` answers 1), B staged under v | before the body is in hand, `http`, `network`, `too-large` or `aborted` leave A staged and decodable |
| A staged under u | `fetch` of v whose body is not Part 10 | A released, nothing staged, `not-part10` | the render worker keeps its last bitmap, a later `fetch` of u fetches again |
| A request in flight from port p | a newer `fetch` from the same port p | the older resolves `aborted` through its `AbortController`, only the newer may stage | none |
| A request in flight from port p | a `fetch` from another view's port q | q's request waits until p's settles, then runs. Nothing is aborted across views, F-300's port scoping | none |
| any | `release` from F-302 or a trap respawn | nothing staged, the URL key cleared | none |

Invariant: the worker releases the previous body only after the new body is complete, so no transport failure drops a staged instance.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| the response body | the decode worker's `fetch` | request `id` | the stream ends within the cap | abort or cap refusal drops it, no wasm slot allocated |
| the staged slot | `alloc` and `bulk_ticket` (`remote.rs:637`) | ticket | `stage_part10` answers `Ok` | a refused stage leaves the slot ticketed, F-202's retry rule |
| the URL key | the worker, set at `Ok` | exact URL string | `stage_part10` answers `Ok` | cleared at release, trap and refused stage |
| the decoded frame | `decode_staged` | staged instance plus frame | the frame message posts | as F-202 |

An identical repeated `fetch` of a staged URL decodes again without a network request. The `_cb` token is how the caller forces a fetch, as in the incumbent. Peak memory during a replacement is the new body in worker memory plus its copy in wasm memory, at most 128 MiB, briefly.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | `consume_borrowed` with `WadoUriPart10` over a synthetic Part 10 with preamble returns one instance. The same bytes with `encoded_body_max` one below their length refuse `SizeLimit`, and with `decoded_max` below the data set refuse `SizeLimit` | `crates/ocelli-dicom/tests/dicomweb_part10.rs`, new | Accepting the kind through the unbounded `parse_part10`, which passes the decoded cap | implementation, Claude |
| AC2 | `instance_identity` returns the three UIDs, strips one trailing NULL (PS3.5 6.2), and refuses a missing SOP Instance UID, a two-valued UID and a UID with a letter (PS3.5 9.1) | same file | Keeping the NULL, or accepting VM 2 | implementation, Claude |
| AC3 | Every existing `requested_instance_identity` test stays green, and `instance_uid_text` has one call site per UID tag in the crate | existing tests plus a review grep | A second copy of the reading rule beside the new one | implementation, Claude, reviewer checks |
| AC4 | `stage_part10` with three empty strings stages a synthetic 4 by 3 CT and answers 1, `staged_identity` answers the file's triple, and `decode_staged(0, triple)` answers `4 * 3 * 4` bytes equal to the same object staged through `stage_body` in a multipart wrapper | `crates/ocelli-wasm/tests/remote_independent.rs` | Skipping the identity, so `decode_staged` refuses the empty kept triple. A Part 10 route that decodes differently from F-202's | implementation, Claude |
| AC5 | The right triple stages. One wrong UID refuses `wrong-uid`, the slot stays ticketed and nothing is staged. One empty and two set refuses `wrong-uid` before parsing | same | Treating a partial triple as "read from the file" | implementation, Claude |
| AC6 | A multipart body to `stage_part10` refuses `not-part10`. A Part 10 body to `stage_body` still refuses `not-part10`. A data set without the 128-byte preamble and `DICM` refuses `not-part10` (PS3.10 7.1) | same | One sniffing entry point that changes `stage_body`'s contract | implementation, Claude |
| AC7 | A Part 10 whose only pixel element is Float Pixel Data `(7FE0,0008)` refuses `attribute` and is not drawn | same, synthetic | A silent black frame | implementation, Claude |
| AC8 | A synthetic 3-frame Part 10 by URL: frame 2 decodes the third frame's samples. A second request for frame 0 of the same URL decodes with the `fetch` stub called once in total. Frame 3 refuses `frame` and the instance stays staged | `packages/core/src/stack-decode.worker.test.ts` with a stubbed `fetch` | 1-based frames. A fetch per frame. A refusal that releases the file | implementation, Claude in F-300 slice F |
| AC9 | 200 stages and replies facts. 404 and 401 reply `{ code: "http", status }` with the body never read. `Content-Length: 67108865` replies `too-large` without reading | same | Reading the body before the status, or the cap checked only after a full read | implementation, Claude in F-300 slice F |
| AC10 | A stream with no `Content-Length` that passes 64 MiB is cancelled at the cap and refused `too-large` | same | Buffering the whole response first | implementation, Claude in F-300 slice F |
| AC11 | A second `fetch` from the same port before the first resolves aborts the first, whose reply is `aborted`, and only the second stages. A `fetch` from a second port while the first is in flight aborts nothing, waits, and both reply with their own frames | same, two `MessageChannel` ports | Two stages racing, the older winning. One view's request aborting another view's | implementation, Claude in F-300 slice F |
| AC12 | With A staged, a 404, a network error and a too-large body each leave A staged and its frames decodable with no fetch. A `not-part10` body leaves nothing staged, and the next request for A's URL fetches | same | Releasing A before the new body is complete. A stale URL key after a refused stage | implementation, Claude in F-300 slice F |
| AC13 | `StackFetchOptions` with an unknown key throws `UnknownOption` and the census lists it. `credentials: "always"` throws `InvalidValue`. A `FrameSource` with `blob:`, `data:` or `file:`, a negative or fractional `frame`, throws before posting. A relative URL resolves against `document.baseURI` | `packages/core/src/options.test.ts`, `stack-workers.test.ts` | A new options type with no key list. A URL scheme passed through | implementation, Claude in F-300 slice F |
| AC14 | Real Chromium on this Linux host, development evidence only: the packaged decode worker fetches `/files/a/b/c.dcm?view=orig&_cb=7` from a same-origin test server sending the target's CSP `connect-src 'self'` and `worker-src 'self' blob:`. The server sees the session cookie under `credentials: "same-origin"`, and the frame draws | `packages/core/browser/stack.mjs`, F-300's harness. F-304 repeats it from installed tarballs | A fetch from the main thread, or the cookie dropped | integrated browser, Linux development. The equipped Mac run is the sprint's |
| AC15 | The decode module stays inside `ci/wasm-decode-size.json`, measured by a release `bin/ocelli.sh wasm`, and `DECODE_EXPORTS` grows by exactly `stage_part10` and `staged_identity`. If the module grows past its budget the implementer stops and reports to the lead, and no budget file is re-baselined | `scripts/pin_and_size_check.py` | An unmeasured size claim, an unnamed export, a budget raised to fit | integration, Claude |
| AC16 | External evidence, open until observed: one served file from each target route (`/files/...dcm` in each of the three views, the refine instance route, each assurance route) carries `DICM` at offset 128 and none uses Float or Double Float Pixel Data. Prerequisite: the operator's own data on the operator's machine, read by a script that prints only the two booleans per route | a read-only check the implementer writes, run by the operator | Assuming the target's files are well-formed Part 10 | external, operator. Missing evidence keeps the row open |

## Approach

1. `ocelli-dicom`, a Claude agent: the `WadoUriPart10` arm in `consume_borrowed`, its doc comment, `instance_identity`, `requested_instance_identity` through it, the `lib.rs` re-export. AC1 to AC3.
2. `ocelli-wasm`, a Claude agent: factor `stage_body`'s tail from `remote.rs:755` onward, after the identity proof at `:754`, into `stage_parsed(parsed, expected, parse_count)`, keeping the waveform branch's slot release, then `stage_part10`, `staged_identity` and the two exports, `DECODE_EXPORTS`. AC4 to AC7, AC15.
3. F-300 slice F, a Claude agent: the `fetch` handler, the URL key, `FrameSource` resolution and the option types. AC8 to AC14.

Rejected: a sniffing `stage_body` that tries multipart then Part 10, which changes an existing contract and makes `not-part10` ambiguous. A main-thread loader that fetches and transfers, which puts the body on the main thread for nothing. Parsing `frame=` out of the URL, rejected by the operator's answer to Open question 1. A fetch per frame, which the incumbent does not do and which cine through a multi-frame file could not afford.

## Dependencies, write ownership and resources

Declared: none. Source-level: steps 1 and 2 depend on nothing and start on day one. Step 3 depends on F-300's packaged decode worker, slice E, by routine decision 9, so this story completes when F-300's slice F lands. F-301 routes every request for one URL to the same pool worker (its URL affinity rule), because otherwise each worker fetches the file once, which is correct but wasteful.

Shared files across F-299, F-300 and F-303, and the safe order:

| File | Writers, in order |
|------|------------------|
| `crates/ocelli-wasm/src/remote.rs` | this story first, because `stage_parsed` moves the code F-300 slice C then edits, then F-300, then F-303 |
| `crates/ocelli-dicom/src/lib.rs` | this story, then F-300 |
| `crates/ocelli-wasm/tests/remote_independent.rs` | this story, then F-300, then F-303 |
| `scripts/pin_and_size_check.py` | this story, then F-300, then the others (F-301, F-302, F-303) |
| `packages/core/src/stack-decode.worker.ts` | F-300 slice E, then F-300 slice F (this story's handler), then F-303 |
| `packages/core/src/stack-workers.ts`, `options.ts`, `index.ts` | F-300, with this story's types landing in slice F, then F-303 |
| `ci/wasm-decode-size.json` | never re-baselined in S52. A module past its budget stops the implementer, who reports |

Written by this story alone: `crates/ocelli-dicom/src/dicomweb.rs`, `crates/ocelli-dicom/tests/dicomweb_part10.rs`.

## Verification and evidence reuse

Focused, on this Linux host: `bin/ocelli.sh check ocelli-dicom`, `bin/ocelli.sh test ocelli-dicom --test dicomweb_part10`, `bin/ocelli.sh check ocelli-wasm`, `bin/ocelli.sh test ocelli-wasm --test remote_independent`, a release `bin/ocelli.sh wasm`, then after slice F `npx vitest run packages/core/src/stack-decode.worker.test.ts packages/core/src/options.test.ts` and `node packages/core/browser/stack.mjs`, `bin/ocelli.sh gate --floor`. Mutations: the unbounded parse in the new arm (AC1 red), keeping the NULL (AC2), releasing before the body is complete (AC12), 1-based frames (AC8). Equipped sprint verification is on the operator's Mac later and is not claimed here. AC16 is external and stays open until the operator runs it. A rebuilt decode module invalidates AC15.

Development verification runs on Linux. In `gate corpus` the seven lossy decode-digest rows `syntax/j2k_lossy.dcm`, `j2k_lossy_empty_bot.dcm`, `htj2k_lossy.dcm`, `htj2k_lossy_empty_bot.dcm`, `jpegxl_lossy.dcm`, `jpegxl_lossy_empty_bot.dcm` and `jpegxl_xyb_rgb8.dcm` are named in this story's evidence as a known Linux environment difference and never recorded as a Linux pass. Any other corpus failure blocks.

## Boundary and tier

- wasm-bindgen: `ocelli-wasm` only
- Pixels across the boundary: no. The encoded body goes network to decode worker. Decoded samples go decode worker to render worker as today.
- Render-loop allocation: none. The body and slot are per stage, outside any render loop, as F-202's.
- unsafe: none
- Tier A (WebGPU): n/a, decode and transport only
- Tier B (WebGL2): n/a, decode and transport only
- Tier C (CPU): n/a, decode and transport only

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| unit | AC1 to AC3 | `crates/ocelli-dicom/tests/dicomweb_part10.rs` |
| unit | AC4 to AC7 over synthetic Part 10 bytes built in the test | `crates/ocelli-wasm/tests/remote_independent.rs` |
| unit | AC8 to AC13 | `packages/core/src/stack-decode.worker.test.ts`, `options.test.ts`, `stack-workers.test.ts` |
| browser | AC14 | `packages/core/browser/stack.mjs`, F-304's consumer |
| size | AC15 | `bin/ocelli.sh wasm` |
| external | AC16 | the operator's run |

No pixel arithmetic, so no fixture row. The decoded values are F-202's, already fixtured, and AC4 proves the Part 10 route decodes identically.

## Parity surface covered

None in Appendix B directly. It feeds the STACK viewport row through F-301. Against the incumbent it covers wadouri loading by URL and frame.

## Deviations

None.

## LLD impact

`docs/lld/dicomweb.md` (the borrowed `WadoUriPart10` arm, `instance_identity`), `docs/lld/public-api.md` (the `fetch` message, the URL key, `StackFetchOptions`, `FrameSource`, `FetchRefusal`), `docs/lld/errors.md` needs no change, because `FetchRefusal` is a reply value and not a thrown `OcelliError`, and its codes, the three shell codes and the S52 additions `voi-lut`, `modality-lut` and `reconstruction-busy` among them, are listed in `public-api.md`, `docs/lld/dicom-ingest.md` (the bounded borrowed path's accepted kinds, added at the S52 completion round), `docs/lld/typescript-packaging.md` (the worker rows naming the fetch options and the URL fetch, added at the S52 completion round).

## User-facing documentation impact

`README.md` package section: loading a `.dcm` by URL and frame. `use.html` and `more.html`: no change, the folder viewer does not use this route (routine decision 12).

## Open questions

Answered and reused, not re-asked, all by operator decision 5 of 2026-12-03: the handler is a slice of F-300 (routine 9). Any `http:` or `https:` URL the page's CSP allows (routine 10), which in the target is same-origin. Float Pixel Data only if the target's data carries it (routine 11), held open as AC16. No folder viewer open-by-URL (routine 12). Preamble-less files checked against one target file per view (routine 13), also AC16.

1. **Frame selection.** Answered by the operator, 2026-12-08, S52 design round: option (a), "Accept all recommendations". The caller passes an explicit `{ url, frame }` with a 0-based frame, and Ocelli never parses `frame=` out of a URL. What it changed: `FrameSource { url, frame }` is the public shape, F-301's `StackEntry` adopts it, F-304 AC10 loads frame 1 of a multi-frame file through it, and F-306 maps the target's trailing `frame=N` to it with the same split `imageIdFor` already does. The non-goal and the rejected alternative now cite the answer.

Implementation and review: every slice is implemented by a Claude agent and every change is reviewed by a separate Claude agent who is not its author, no GLM (operator, 2026-12-08, S52 design round).
