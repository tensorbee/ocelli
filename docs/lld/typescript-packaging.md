# TypeScript packaging

**F-IDs that contributed:** F-003, F-004, F-005, F-021, F-X017, F-035, F-100, F-101, F-104, F-050, F-103, F-102, F-X003, F-198, F-217, F-218, F-221, F-228, F-230, F-236, F-237, F-266, F-202, F-294, F-300, F-301, F-304, F-299, F-325, F-330, F-329
**Last updated:** 2026-12-19

What `@ocelli/core`, `@ocelli/wasm` and `@ocelli/react` publish, and what proves it.

## The three packages

| Package | What it is | Runtime dependencies |
|---------|-----------|---------------------|
| `@ocelli/core` | The TypeScript shell of HLD section 10, with the generated Rust document codec embedded | none, peer `@ocelli/wasm` at an exact version |
| `@ocelli/wasm` | The module built from `crates/ocelli-wasm`, both halves | none |
| `@ocelli/react` | The React binding | `@ocelli/core` at an exact version |

`@ocelli/react` publishes the viewport pump, the hook and the host component.
F-301 adds `useStackView` and `OcelliStackView` with its props type
`OcelliStackViewProps`, the binding of `@ocelli/core`'s `createStackView`.
F-325 adds `OcelliStackView`'s per-render key cache: one `WeakMap` keyed by the
`entries` array and one by the `display` object, each reusing the last key when
the array object and its field values are unchanged, and forwarding an entry
that gains an unknown own key as invalid rather than keying it by its known
fields. `jsdom` and `@testing-library/react` are workspace devDependencies used by the
component test. Neither is a dependency of the published package. `@ocelli/core`
now also publishes F-021's
bounded DICOMweb transport and one-write response-sink contract, and F-035's
decode-to-render handoff. F-100 publishes `viewport.ts`, which is the
viewport, scene and tool types. F-101 adds `commands.ts` and the copied
ring drain. `coreAvailable()` stays false until a built module is loaded.

## The module package

`@ocelli/wasm` is `packages/wasm`, the published place of the module. The HLD
names no distribution route, and F-237's answer is a package in the `@ocelli`
scope beside the shell. The crate `ocelli-wasm` stays `publish = false`: what
npm publishes is the artefact, not a crate.

The tarball is staged by `packages/wasm/scripts/stage.mjs`, which npm runs as
the prepack lifecycle script on every pack and publish, unless scripts are
ignored, which packs whatever `dist` already holds without a rebuild. It
builds both modules through `bin/ocelli.sh wasm` and
`bin/ocelli.sh wasm-decode`, copies the glue and both `.wasm` files out of
`crates/ocelli-wasm/pkg` and `crates/ocelli-wasm/pkg-decode`, and writes
`dist/build-id.json`. The two out-dirs stay where they are, because the size
budget of `scripts/pin_and_size_check.py` reads them there.

The render module is the package's root entry and the decode module is the
`./decode` subpath. Both keep the file names wasm-pack generates, the decode
files under `dist/decode/`, so the glue's relative fetch of its `.wasm`
needs no edit.

`dist/build-id.json` records the package version, whether the working tree
had unstaged tracked changes when the modules were built, the git SHA of
that HEAD, the git write-tree of the staged index, and the SHA-256 digest
of each module. That is the form `docs/RELEASE.md` item 6
compares to the release HEAD. The wasm build is byte-reproducible for a
given SHA on one toolchain, measured on 2026-11-07: two cold builds of one
tree and a warm rebuild agree on every byte of both modules. A release
compares the recorded digests to a cold build of the tagged source with
`python3 scripts/release_wasm.py HEAD`, a preflight item that runs before
any tag, push or publish, and copies the verified `.tgz`
to `target/release-wasm`, the exact file `npm publish <file>` is then
given. `npm publish <file>` runs no prepack, so the published bytes are
the compared bytes.

`gate packages` packs all three packages and refuses a `@ocelli/wasm`
tarball without both modules and their glue, without the two third-party
files at the tarball root, and with a build id that is absent, stale against
the current git HEAD or the current index, recorded with unstaged tracked
changes, or recording a digest the
tarball's own module bytes do not hash to. Eleven level-1 probes drive the
build id refusals: nine over the parsed id and two over its wiring, one
through `wasm_identity_from_tarball` on a real tarball and one behavioural,
running `main()` with the npm steps stubbed over a stale build id and
refusing a `main()` that does not refuse it. Two more pin the module
surface, one over the smoke text and one over the type check text, and one
drives the notice rule. `check_tarball`'s presence refusal for the module
paths has no probe of its own, standing beside the generic `REQUIRED` check
the way that one does.

`@ocelli/core` declares `@ocelli/wasm` as a peer dependency at the same
version, verified by `check_manifest` against the workspace version. The
shell does not import the module itself: `loadCore(initialise)` leaves the
initialiser to the caller, which is why the module is a peer dependency and
not a runtime one.

The consumer proof installs all three tarballs outside the workspace and
loads the module through the public path: `loadCore` with an initialiser
that reads the installed module's bytes and calls its default export, then
`ocelli_version()` compared against the `VERSION` string the shell exports.
It reads `@ocelli/wasm/decode`'s bytes through `import.meta.resolve` the
same way and initialises it directly, because the decode pool builds its
own instances and loadCore latches once per realm. The proof tells the two
modules apart by the render-only export `apply_commands`, compiled only
with the render-worker feature: the root entry must export it as a
function, `./decode` must not carry it, and the type check reads it the
same way under `bundler` and `node16`, so a staging edit that swaps the two
copies is refused by both halves. The bytes come from
`import.meta.resolve` inside the installed package, never from a
repository path.

### What is in the `@ocelli/core` tarball today

`packages/core/tsconfig.json` is the library project. It compiles the modules
under `packages/core/src` into `dist` and excludes `src/**/*.test.ts`,
`src/**/*.test.tsx` and `src/node-test-modules.d.ts`. `@ocelli/react`
excludes the two test globs. A compiled test is not a library output. Public modules are
re-exported from `index.ts`, including F-021's DICOMweb client, request
options, errors, response kinds, sink contract, and one-write helper, and
F-035's `exportDecodedFrame`, `acceptTransferredFrame` and
`transferredFrameMessage`. F-325 adds `SampleFormat`, the wire form a frame
message names, `"f32"` or `"u16"`.

| Module | Holds |
|--------|-------|
| `bulk.ts` | Frame writes, the F-021 one-write DICOMweb response sink, and the F-035 decode-to-render handoff, including F-325's `SampleFormat` and the optional u16 commit |
| `dicomweb.ts` | Bounded WADO-RS, WADO-URI, and QIDO-RS request construction, validation, authentication, cancellation, and response transfer |
| `ring.ts` | The event ring's consumer side, including `drainRing` over a copied buffer |
| `commands.ts` | Little-endian packing of the eleven stack commands and one submit per frame |
| `generated.ts` | F-104's boundary constants and `StackCommand`, plus the F-050 snapshot magic, version and error codes |
| `snapshot.ts` | F-050's JSON parser and the session snapshot adapter |
| `events.ts` | F-103's catalogue, delivery classes and payload decoders |
| `errors.ts` | The error-code mirror, the message table, `decodeRecord` |
| `ocelli-error.ts` | F-230's `OcelliError` class and its closed string `OcelliErrorCode` union |
| `options.ts` | F-230's per-type option key lists and `refuseUnknownOptions` |
| `panic.ts` | `readPanicRecord`, and the panic record's layout |
| `fatal.ts` | `CoreStatus` and the never-returns-to-ok latch |
| `capabilities.ts` | The shell-side probes `wasmSimd128Supported` and `sharedMemoryAvailable`, and the committed SIMD module they validate |
| `viewport.ts` | F-100's viewport, scene and tool types. No wasm call and no pixels |
| `frame-facts.ts` | F-300's `readFrameFacts` and `FrameFacts` over the 76-byte facts record |
| `facts.generated.ts` | The facts record offsets and codes, written by `facts_typegen.rs` |
| `stack-workers.ts` | `openStackDecodePool`, the shared decode pool and its per-view ports under D-36, and F-299's fetch options |
| `stack-decode.worker.ts` | The packaged stack decode worker, with F-299's URL fetch |
| `stack-render.worker.ts` | The packaged stack render worker, one per view, drawing on the CPU raster |
| `stack-view.ts` | F-301's `createStackView`, which starts a view's render worker and draws into the caller's element |

`packages/core/tsconfig.test.json` and `packages/react/tsconfig.test.json`
include only the test sources. The core test project also includes
`src/node-test-modules.d.ts` and `src/dcmjs.d.ts`. The legacy
interoperability tests import `dcmjs` 1.1.1 as a development dependency.
That version does not resolve `adm-zip`,
and that ambient module declaration does not cross a project reference. Each references its library project, and the
react test project also references `packages/core`. The react test project
sets `jsx` to `react-jsx`, because it extends the base config and the base
does not set it. The root `tsconfig.json` references both test projects, so
`npm run typecheck` still sees every test file, including
`boundary.wasm.test.ts`. Vitest discovers tests by its own globs and does not
read these projects.

The test projects emit under `node_modules/.cache/ocelli-tsc/`. That directory
is ignored, never packed and never linted. Each test project names its own
`tsBuildInfoFile` there, so the two never write one build info file. `dist` stays the library output
whether `build` or `typecheck` ran last.

`build` and `clean` both remove `dist` and `tsconfig.tsbuildinfo`.
`tsc --build` treats a surviving `.tsbuildinfo` as proof that `dist` is
current, so deleting `dist` alone leaves the directory absent and the next
build writes nothing. The two go together. A file planted in `dist` cannot
survive `build`.

`scripts/package_check.py` refuses a packed path whose basename contains
`.test.` or `.spec.`, and a path with a `__tests__` segment. The message
names the package and the path. `latest.js` and `contest.d.ts` are not test
files. The probe is `packages.test-file-in-tarball`.

`docs/lld/errors.md` specifies `errors.ts`, `panic.ts` and `fatal.ts`, and
`docs/lld/tier-resolution.md` specifies `capabilities.ts`. What belongs to
this file is that they ship, that they add no runtime dependency, and that
`errors.ts` is where the human text for an error code lives, which is HLD
section 23's "the message is for humans and may change" taken literally.

`generated.ts` is committed rather than produced at build time, so a clean
clone type-checks without a codegen step. The drift check is
`crates/ocelli-viewport/tests/typegen.rs`, which the existing `test` gate runs:
it emits the file from the Rust table and the real `#[repr(C)]` layouts and
compares it with the committed bytes, naming the first differing line. The
`wasm` gate does not run it and no new gate is added, because `test` is
already in the floor.

## `panic.ts` is the second file permitted a view over linear memory

`eslint.config.js` bans building any standard typed array or `DataView` over a
receiver whose TypeScript type is `WebAssembly.Memory`. The type-aware rule
follows parameters, assignments, call results, getters, fields, for-of
bindings and computed `buffer` access without guessing from identifier names.
It leaves caller-owned and ordinary `ArrayBuffer` views legal.

`ALLOWED_TO_DISABLE` turns both the typed rule and the remaining buffer-alias
syntax rule off through three path patterns and not two. The first list is the
production allowance, `bulk.ts` and `panic.ts`. The second is
`packages/core/src/*.test.ts`, kept separate so the production allowance does
not read as more files than the two it grants.

HLD section 17.2 says "outside the two functions that are allowed to do it".
ESLint scopes overrides by file rather than by function, so the allowance is
file-scoped, and the specification already expected two. This repository had
one only because nothing else needed linear memory yet.

`bulk.ts` writes bytes down, between an `alloc` and the `commit` that takes
ownership back. F-035 keeps the handoff in this file. `exportDecodedFrame`
copies one decoded range out into a fresh `ArrayBuffer` for section 24's
worker transfer, and the view exists only for that copy.
`acceptTransferredFrame` is the render-worker side of the same hop. It uses
`writeFrame`'s order, which is `alloc`, then a view, then one `set`, then the
ticketed sink's commit. The validated target fields travel beside the
handoff, so the sink picks the export exactly as it does for `writeFrame`.
F-202's decode worker reuses the same copy-out for the remote route: it
copies the decoded samples, the 76-byte facts record and, when the frame
carries one, the frame's mask out of the decode module's linear memory with
`exportDecodedFrame`, parses the record in the decode worker and never
transfers it, and transfers the samples and the mask to the render worker
over the page-created `MessageChannel`, so a frame crosses workers as an
owned buffer and the record travels as a plain object beside it. The facts
message is posted to the page as well as to the port, and no `ArrayBuffer`
travels from either worker back to the page.
`commit_cached_frame` takes a target carrying `stackIndex`, `stackEpoch` and
`content`, `commit_selected_frame` takes the two stack keys without
`content`, and `commit_frame` takes the generation otherwise. F-325 adds the
optional `commit_cached_frame_u16`, which the sink calls when the frame message
names `sampleFormat: "u16"`, and `SampleFormat = "f32" | "u16"` names the wire.
The stock pool's decode and render workers ship in the same `@ocelli/core`
build, so they always agree, and a caller that passes its own `decodeWorker`
or `renderWorker` factory must supply one from the same build. The render worker requires the field and
refuses a frame without it with `attribute`. `bulk.ts` alone defaults an absent
handoff form to `"f32"`, and a sink without the u16 export throws
`ExportUnavailable` rather than reading the words as f32. A stale index
or epoch comes back as `OcelliError` code `CommitRefused` with the slot
already released by the session, and a missing selected-frame or
cached-frame export throws `ExportUnavailable` and is released through
`releaseAllocated`. A buffer length that disagrees with `meta.bytes` throws
`LengthMismatch`, a u16 handoff whose length is not whole words throws
`LengthMismatch`, and a lone stack key, a `content` without both stack keys or
a u16 handoff to a target that is not a cached stack frame throws
`InvalidValue`, each before `alloc`, so a refused call neither grows
linear memory nor copies. `transferredFrameMessage` returns the section 24 frame
message and the transfer list `[buffer]`. It does not call `postMessage` and
it does not build a view. A third production file is still not granted, so
none of these moved out of `bulk.ts`.

`panic.ts` reads the panic record up, after the instance has trapped, which
is the safest possible instance of the hazard the rule guards. No wasm code
can run, so memory cannot grow between the view's construction and its last
use. The discipline is kept anyway. The view is built inside the function,
used immediately, and neither stored nor returned.

**Widening the list is a design-plan decision** and `.claude/plans/
F-005-design.md` item F is the one that added the second entry. **A third
production file is not granted.** F-101 did not ask for one. It drained the
ring by copying bytes out, so `packages/core/src/ring.ts` reads a copied
buffer and never builds a view over linear memory.

## There is no bundler, and that is a decision rather than an omission

`@ocelli/core` emits ESM with declarations through `tsc --build` and
embeds its document codec as a generated WebAssembly module, so a consumer
resolves nothing beyond the peer `@ocelli/wasm`. Its `prepack` runs the
build, so a tarball never carries a dist that is older than its source.
A bundler is not part of this pipeline. `AGENTS.md`'s structural test asks whether a construct
reduces the cases a reader must consider or increases the places they must
look, and a rollup config increases them.

The story's title says "bundling", and what it actually needs from that word is
that **a consumer's resolver handles the published tarball**. That is a
property of the tarball's `exports` map and its emitted module syntax, not of a
build step in this repository, so the pipeline proves the property directly
instead of adding a tool that would hide it.

F-101 landed the boundary by copying bytes out of wasm rather than by
importing the wasm asset into this package. The bundler decision stands.
`wasm-pack --target web` still emits an ESM module plus a `.wasm` asset, and
a bundler is added only with a named reason.

`@ocelli/core` and `@ocelli/react` list `NOTICE` in `files`. The example
viewer builds with Vite 7. The root devDependencies pin `vite` at `^7.3.7`
and `@vitejs/plugin-react` at `^5.2.0`. The viewer worker is already
constructed as a module, and `worker.format` is `es`, because Vite 7 will
not emit an iife bundle for a worker that imports the wasm package.

**The viewer's build output depends on whether `crates/ocelli-wasm/pkg`
exists when `vite build` runs.** `vite.config.ts` defines the worker's wasm
URL as a constant `/@fs` path, and Vite 7's Rollup worker sub-build resolves
a constant dynamic import and loads the file. With the pkg present the wasm
glue and its `.wasm` are emitted as their own files. With it absent, which is
every clean clone and the CI frontend job, the config marks that URL external
for the worker build, so the import is left to runtime, and the core reads as
not built because that import fails. That is the behaviour the viewer had
under Vite 8 on `main`. Without it a clean clone fails `npm run build` with
ENOENT on `ocelli_wasm.js`. The URL carries the decoded path, because Rollup
loads it as a literal path when the pkg is present and a `%20` there is ENOENT
for a checkout under a path with a space. The config counts the pkg as built
only when the glue and the `.wasm` both exist. It reads the filesystem once
when it loads, so the pkg must exist before `vite build` starts for the
bundled form.

`scripts/viewer_build_check.py` builds both states, because CI only ever has
the first and a developer with a built pkg only ever has the second. It copies
the viewer into a temporary tree shaped like the repository, under a directory
name with a space so the decoded URL is exercised on every run, builds it once
with no pkg and once with a stand-in pkg, and refuses a failed build, a
pkg-absent build that emits a wasm file or drops the runtime `import()` or the
`fetch()` probe of the pkg URL, and a pkg-present build that emits no
`ocelli_wasm` chunk or no `ocelli_wasm_bg` `.wasm` asset, or still imports the
URL at runtime. The stand-in is a glue module that references its `.wasm`
through `new URL(..., import.meta.url)`, as `wasm-pack --target web` output
does, and a valid module padded past Vite's 4096-byte inline limit. It proves
what Vite emits for a pkg that exists, not that the real pkg instantiates.

## The `packages` gate

```bash
bin/ocelli.sh gate packages
```

In order, `vitest run` over `packages/*/src/**/*.test.ts` and
`packages/*/src/**/*.test.tsx`, then `scripts/package_check.py`, then
`scripts/viewer_build_check.py`, then the unreachable-injection table. The component
test opts into jsdom with a vitest environment comment, so the rest of the
suite keeps the default environment. `npm run dev:boundary-demo` starts with
no session and shows the absent state.

`vitest.config.ts` sets `passWithNoTests: false`. Vitest's default is to pass
an empty run, and this project's rule is that a check which could not run must
never read as one that ran and was happy.

## What `scripts/package_check.py` proves

`tsc --build` proves the TypeScript compiles. It proves nothing about what a
consumer receives, and every check here is about the second thing.

| Assertion | The defect it catches |
|-----------|----------------------|
| Every path `main`, `types` and each `exports` condition names is inside the tarball | The package installs cleanly and fails at the consumer's first import. npm does not check this |
| `README.md`, `LICENSE-MIT`, `LICENSE-APACHE` and `NOTICE` are inside the tarball | A manifest saying `MIT OR Apache-2.0` with no licence text is a claim rather than a grant. `NOTICE` names the holder |
| The packed Core carries `THIRD_PARTY_LICENSES` and `THIRD_PARTY_NOTICES`, and `dist/generated/document-wasm.js` decodes to exactly the release `pkg-document` bytes | A tarball that embeds compiled Rust dependencies without their notices, or a stale generated file that is not the module its source builds |
| The document module's raw and gzip measurements match `ci/wasm-document-size.json` within its tolerance | An embedded module that grew past its separate recorded budget, or a record that was never measured |
| No `src/`, no `node_modules/`, no `.tsbuildinfo` | Bytes a consumer downloads and never uses. `.tsbuildinfo` additionally embeds absolute paths from the build machine |
| No packed path whose basename contains `.test.` or `.spec.`, and no `__tests__` segment | A published tarball that ships a compiled test. The library projects exclude tests, and this refusal is the backstop |
| The npm version equals the Rust workspace version | `docs/RELEASE.md` says the crates and the packages version together and that a skew is not supported |
| `@ocelli/react` depends on the exact version `@ocelli/core` publishes | A range resolves to whatever the registry happens to have |
| A project **outside the workspace** installs the real tarballs, imports under `node`, and type-checks under both `bundler` and `node16` | The one that matters. See below |
| The packed Core declares no `dcmjs` or `adm-zip` runtime dependency and no packed runtime file names either. The smoke run imports `@ocelli/core` under `module.registerHooks` and calls all eleven public document operations, so the embedded document module is instantiated and exercised from the tarball. The trace must not record a URL under either retired package. Every installed `.js`, `.mjs` or `.cjs` file is scanned for either name as a module specifier in single quotes, double quotes or backticks, including a subpath, a relative `./node_modules/<name>` path, and a relative `../` or `../../` path whose next segment is the package name | A tarball that still resolves the retired provider, a generated file that hides a specifier, a document codec that only imports, or a published file that names either package as a specifier |

The packages gate reads the JavaScript examples from the installed Core
README. It parses the same application and worker files and resolves their
public static imports in the outside-workspace install. The check refuses
dynamic imports and checks re-exports against the same public entry list.
The browser proof,
`node packages/core/browser/readme.mjs`, builds those files with Vite
against local tarballs. It checks the real wasm load, the visible error
when the request is aborted, and a bounded two-row QIDO response.

### The browser consumer proof

F-304. `node packages/core/browser/stack-consumer.mjs --floor` and
`--corpus` show that an app outside the workspace draws a stack through the
packed tarballs. The install, the static server and the temp directory
lifecycle live in `packages/core/browser/consumer-kit.mjs`, which the README
proof above shares.

- **The template.** `packages/core/browser/stack-consumer/` is a React app
  in the migration target's Split pattern: one `openStackDecodePool` of two
  workers, two `OcelliStackView` panes sharing it and one `StackDisplay`. Its
  `package.json` pins the target's toolchain exactly, Vite 8.4.0,
  `@vitejs/plugin-react` 6.3.0, React and React DOM 18.3.1, TypeScript 7.0.2
  and their React types, and the runner fills the three `@ocelli/*`
  dependencies with tarball paths. It is outside every workspace
  `tsconfig` and is ignored by ESLint, because it compiles only against the
  installed tarballs. A trailing `frame=N` on a pane's URL is split off as
  the 0-based `frame`, the target's `imageIdFor` rule.
- **The layout.** The app builds at `base: '/app/'`. The runner copies
  `node_modules/@ocelli/wasm/dist` to `/vendor/ocelli-wasm/` beside it, and
  serves the files at `/files/`. Every response carries the policy read from
  the `ocelli:csp` block above. Vite bundles both packaged workers from
  `new URL(..., import.meta.url)` inside the installed `@ocelli/core` with no
  configuration, and `vite dev` draws the same bytes with no
  `optimizeDeps.exclude`. Dev mode runs without the policy, since Vite's
  inline React refresh preamble needs `'unsafe-inline'`.
- **Two comparisons.** Independent: sampled pixels equal values computed
  from the file by the consumer's own dcmjs through HLD 18.1, PS3.3
  C.11.2.1.2's LINEAR, the cornerstone3D 1024-wide ramp grey LINEAR draws
  through for parity (`crates/ocelli-render/src/colour.rs`, `preset_index`)
  and the mapping of `viewport.md`, and the RGB frame's hand values. Consistent: each
  screenshot equals the bytes `crates/ocelli-wasm/tests/consumer_bytes.rs`
  draws natively for the same file, frame and extent, over every pixel.
- **What it refuses.** The template keeps the target's `skipLibCheck`, and a
  second `tsc --noEmit --skipLibCheck false` checks the installed
  declarations, so a `.d.ts` naming a workspace-only type fails. That run
  also lists every file it read and refuses one whose real path is outside
  the consumer directory, TypeScript's own library files aside, so a `paths`
  mapping to the workspace fails. A recorder plugin the runner adds to `vite
  build` lists every module id the main and worker bundles resolve and
  refuses any whose real path is outside the consumer directory, apart from
  a named list of Vite virtual ids. A `resolve.alias` to the workspace fails,
  and so does one through a link inside the consumer that reaches another
  checkout. The template renders under `StrictMode`, as the target's entry
  does, so dev mode remounts each view on its host and a hook cleanup that no
  longer destroys the view fails. Each refusal has a `--mutate` mode, and a
  mutated run that passes exits 1. Every run executes the `--self-test`
  arithmetic first and stops if it fails.
- **The arm.** `examples/folder-viewer/tests/browser/workflow-gate.sh` runs
  `--floor` in `viewer-browser-hosted`, which generates the three synthetic
  files and checks each against its manifest digest, and `--corpus` in
  `viewer-browser`, which adds the real CT. The run packs both release
  modules, so it is not in `packages`.

The RGB frame is the synthetic `sc_rgb_interleaved.dcm`. The corpus holds no
real colour row, so this proof does not meet the backlog's "a real RGB
frame".

### Why the consumer install is outside the workspace

**Inside it, the test would prove nothing.** An install within the npm
workspace resolves `@ocelli/core` through the workspace link to `src/` and
never consults the tarball at all. The repository's own path mapping hides
exactly the defect this check exists for.

So the tarballs are built with `npm pack`, installed into a temporary directory
outside the tree, and imported from there.

**Both resolution modes are checked because an `exports` map can satisfy one
and not the other.** `bundler` is what a Vite or webpack consumer uses.
`node16` is what a plain `tsc` consumer uses and it is the stricter of the two.

### Retaining a consumer for dependency audits

`scripts/package_check.py --consumer-evidence <directory>` retains the
three tarballs, external installation and its lock after a successful
package check. The receipt names the staged Git tree, consumer lock
hash and each installed tarball's version and SHA-512 digest. The
[full dependency audit](guards.md#full-dependency-audit-evidence)
checks the receipt before using that installation.

### Why no override is used

npm's documentation says "Overrides are only considered in the root
`package.json` file for a project." An override written in this repository
changes only this repository's lockfile. A consumer of `@ocelli/core` resolves
dependencies from their own root `package.json`. F-330 removed the runtime
dependency that made an override necessary, so the recorded answer is a
check that the published graph contains neither `dcmjs` nor `adm-zip` and
that no shipped file loads either one. `gate packages` checks that on every
run.

The check has four parts. `check_manifest` refuses `dcmjs` or `adm-zip` in
the packed Core's `dependencies`, `optionalDependencies` and
`peerDependencies`. `packed_specifier_problems` reads the tarball's own
runtime files, so a generated file or a stale build cannot hide a specifier
behind the workspace path mapping. The smoke script imports `@ocelli/core`
under node's `module.registerHooks` resolve hook, calls all eleven public
document operations, and then loads the module package. `module.register`
does not see a `require` made through `createRequire`, which is why the hook
is `registerHooks`. The trace must not contain a URL under either retired
package. An empty or absent trace is a refusal. Every other installed script
is scanned for either name as a quoted module specifier, in any of the three
quote styles, with or without a subpath, including a relative `../` or
`../../` path. A load whose specifier is built at run time in code the smoke
run does not execute on its main thread (for example a Worker or a child
process, or a function the import never calls) is outside the trace, which is
why the static scan is kept. The root `package.json` has no `engines` field.
CI pins node 24, and `registerHooks` is the node 24 API this check uses. The
packages gate also runs `scripts/tests/test_unreachable_injections.py` after
that check.

The published closure contains neither package. The separate oracle
dependency graph still resolves patched `adm-zip` through its pinned
reference reader and is included in the full audit.

## `npm publish --dry-run`

The final step runs npm's dry run against the public registry for all three
packages, including their `publishConfig.access` setting. `/release` owns
publication.

After publication, npm can reject the dry run because that exact version
already exists. The gate requires an annotated release tag for the version,
downloads the exact public npm tarball with npm's integrity check, and
compares its manifest with the tagged manifest. The wasm package also has
to carry the tag's commit and tree in its build identity and match its
recorded module digests. The local tarball and independent consumer checks
still run on the current tree. Other dry-run errors fail the gate.

## The absent-core seam

`packages/core/src/index.ts` exports `coreAvailable()` and `loadCore()`.
`loadCore(initialise)` returns `Promise<true>`. It resolves `true` once the
initialiser resolves, and only then does `coreAvailable()` turn true. A thrown or
rejected initialiser rejects with `OcelliError` code `CoreLoadFailed`, message
"The imaging core did not load.", and `cause` set to the value the initialiser
threw or rejected with. The flag stays false and a later call retries. Concurrent calls share
one pending load, and a call after success does not run the initialiser again.
A clean clone has no built wasm core.
`examples/viewer-react/src/core-worker.ts` awaits `loadCore` inside `try`. Its
`catch` logs the error's `code`, or the raw value when it is not an
`OcelliError`, and posts a status with an empty tier and `available` false, so
the example page stays on "core not built".
A test that imports `coreAvailable` and does not call `loadCore` still expects
false.

`VERSION` is asserted against a literal for the same reason
`ocelli_version()`'s test in `crates/ocelli-wasm` is: comparing the constant
against the `package.json` it was copied from restates it and passes whatever
either says. Comparing the two FILES is `package_check.py`'s job, and it does
that against `Cargo.toml` as well.

## The Content Security Policy an embedder needs

F-228. An embedding page that loads the Ocelli worker and the wasm module
needs exactly four directives, and it needs the same header on every
response, the worker script included:

<!-- ocelli:csp -->
```text
Content-Security-Policy: default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; connect-src 'self'
```

`script-src 'self'` loads the page bundle, the module worker's own imports
and the wasm-bindgen glue through `import()`. `'wasm-unsafe-eval'` lets the
worker compile `ocelli_wasm_bg.wasm` and is narrower than `'unsafe-eval'`,
which would also allow `eval`. `connect-src 'self'` covers the glue's fetch of the wasm module, while dynamic module imports, including the worker's own imports and the glue, are covered by `script-src 'self'` through `import()`. `worker-src 'self'`
is an explicit pin rather than a requirement: the worker is also allowed
through `worker-src`'s fallback to `script-src 'self'`, and the pin keeps a
later widening of `script-src` from widening worker construction with it.
`default-src 'none'` is in the tested header so the probe can prove Ocelli
needs nothing beyond the three named sources. Styles, images and fonts are
the embedding page's own business and outside this claim. A DICOMweb
service on another origin is added to `connect-src`.

The evidence for the every-response rule is E1 of the design plan, measured
in the pinned Chromium: the worker's wasm compile obeys the worker
response's policy, not the page's. A header on the HTML document alone
leaves the worker unrestricted in Chromium, and a header on the worker alone
without `'wasm-unsafe-eval'` breaks the compile. `blob:` and `data:` are
refused in the other direction by the same response model, measured as E2:
a worker constructed from a local scheme inherits its creator's policy, so a
strict page breaks it and loosening the page for it weakens every script on
the page. Ocelli constructs workers from URLs only, and the embedder's
`openDecodePool` factory should too.

The policy exists once, in `examples/viewer-react/src/csp-policy.ts`. Its
test spells out the four directives and forbidden source list independently.
It also checks marked policy blocks in README, this document and the Use page,
with one expected header inside each Markdown text fence or HTML `pre` block.
Two guards
stand beside the document check. The first reads the resolved normal-edge
dependency graph of `crates/ocelli-wasm` through `cargo tree` with `-e
normal --all-features`, and it must not name `ocelli-codec`, by any
spelling of the edge (a rename, a dotted key, a subtable) and through no
intermediate crate. A dev-dependency on the codec links nothing into the
module and stays green. An optional edge that a feature enables goes red
unless it is the one deliberate union: F-202's `decode-worker` shares
`video-worker`'s codec edge, the combined walk the test compares against the
every-feature walk, while the standalone render walk stays codec-free and the
standalone decode walk enables the image registry. The probe is extended to
match: its decode-in-worker case decodes one synthetic frame in the probe's
own worker under the policy, and the test pins the case's routes, its policy
split and a demo worker that still decodes nothing. The second guard scans every shipped
source directory found under `packages/*/src` and the example's `src` for
`createObjectURL`, `blob:`, `data:`, `eval(` and `new Function(`, so
nothing Ocelli ships needs a weaker policy to run.

The probe is `examples/viewer-react/csp-probe.mjs`. Its first case serves
the unmodified built dist from a real plain static HTTP server that answers
every ordinary well-formed, decodable unknown path, including any `/@fs`
reach, with a 404, and proves `core ready` with the worker, the bundled glue
and the module asset all requested over that server, the actual received
HTTP policy checked for the document, the worker, the glue and the WASM
module, with the body hashes tied to the unmodified emitted files and only
the WASM bytes identical to the release pkg input, the bundled glue being
rewritten. The policy cases then serve the built example and the built wasm
package through Playwright routes on the invented origins
`http://ocelli.test` and `http://dicomweb.test`, so they bind no
port, and they measure the strict header, each directive's minimality, the
worker-src fallback, where the worker's policy comes from, the blob control
and its positive half, the embedded document codec paths, a cross-origin DICOMweb
instance from `corpus/data/syntax`, and F-202's decode-in-worker case: the
case's own minimal page, the probe-owned worker script
`probe-decode-worker.mjs`, and the built core leaf module and decode module
served under `/lib/`, with the page response carrying the policy without
`'wasm-unsafe-eval'`, the worker response with it, and the worker reporting
the drawn sample count and the record's parse count. The pure parts run in `npm run test`
under the `packages` gate. No gate was added.

The `@ocelli/core` tarball carries no wasm module. The module ships as
`@ocelli/wasm`, and an embedder serves it from wherever it hosts
`node_modules/@ocelli/wasm/dist`, or from a `bin/ocelli.sh wasm` build of
`crates/ocelli-wasm/pkg` inside this repository.

### The local folder viewer's page policy

The folder viewer uses `csp::page_policy` on each embedded page, caching its
hashes at first use. The main page, Use and More and their `.html` aliases
carry their own `Content-Security-Policy` header. Inline script and style text,
including the import map, is hashed with SHA-256 and RFC 4648 base64.
The policy permits same-origin script, style, image and connection resources,
and `data:` images for the favicon. The source pages contain no inline handler
or style attribute. The policy permits no eval, blob worker or wasm
compilation, because the page compiles nothing: local folder images decode in
the native process. The two worker script responses, `/render-worker.js` and
`/decode-worker.js`, carry their own `Content-Security-Policy` from
`csp::worker_policy`, the embedding policy's directives without the
`worker-src` pin, so worker construction falls back to `script-src`, and
whose `'wasm-unsafe-eval'` in `script-src` lets the
workers compile the modules they load while the page keeps none. F-202's
remote route decodes the staged DICOMweb body in the decode worker through
the landed `holdSessionBytes` and hands each decoded frame to the render
worker over the page-created `MessageChannel`, with the samples and the
record copied out through `exportDecodedFrame`, the same copy-out the
section 24 handoff already uses, so no `ArrayBuffer` travels from either
worker back to the page.
`examples/folder-viewer/csp-probe.mjs` independently checks hashes, blocked
tampering, compressed-frame pixels, the region window and SR save/load.
