# F-310, Capability-based equipped verification

**Status**: approved
**Epic ref**: E38.81
**Sprint**: S52
**Estimate**: 2w (ledgers carry whole weeks, Open question 3 recommended 1.5w)

## Normative source, transcribed

### The backlog row and its allocation note

`docs/sprints/BACKLOG.md`, F-310, E38.81, S52, Build, 1w, no dependencies:

> Capability-based equipped verification: gate --sprint and gate --all run on any host that has a physical GPU adapter, the approved Chrome version and the corpus, with native video as a declared per-host capability, so the VideoToolbox receipts run where a native backend exists and report unavailable by name elsewhere, recorded as a deviation and a WORKFLOW.md change

`docs/sprints/allocation.json`, F-310 `notes`:

> Requested by the operator on 2026-12-09 on the Linux development host, because Ocelli is meant to be OS-agnostic and today gate --sprint and gate --all refuse any host but macOS: bin/ocelli.sh equipped mode checks uname for Darwin because the folder viewer's native H.264 and HEVC receipts run through VideoToolbox. Option 1 of three the lead offered. Scheduled in S52 so the S52 sprint close can run on Linux. Estimate is provisional.

F-311 (E4.16, S54, Linux backend) and F-312 (E4.17, S54, Windows backend) depend on F-310 and each owe "its own equipped receipts" on their host.

### Operator decision, 2026-12-09

Ocelli is meant to be OS-agnostic, which is why it is written in Rust. `gate --sprint` and `gate --all` must therefore run on any equipped host, Linux, Windows or Mac. Native video becomes a per-host capability: VideoToolbox receipts run where that backend exists and report unavailable BY NAME elsewhere. This follows D-07's honesty rule. Recorded as a new deviation and as a `.claude/WORKFLOW.md` change under that file's "When this file changes" procedure.

### HLD text this story leans on

`docs/hld/26-differentiating-capabilities.md` section 31, verbatim in a block because it carries the author's em-dash and semicolon:

```text
**Every tier-A kernel declares a fallback** — CPU, or a worker — so a feature degrades rather than fails on WebGL2. A kernel with no fallback marks its feature unavailable; it never silently produces a different answer.
```

`docs/hld/08-validation-architecture.md` section 11:

> Every pull request renders the corpus in CI.

`docs/hld/24-agent-code-standards.md` section 27.2, verbatim:

```text
| R6 | Provenance trailer on every commit | Cheap now; a retrofit across sixty thousand lines is not, and a device pathway may require it |
```

`docs/hld/DEVIATIONS.md` D-04 (the local `/verify` replaces the CI corpus render) and D-07:

> | D-07 | §7, "Two capability tiers, one codebase", both of them GPU | A third tier, **C, CPU**. The resolved tier may be `Cpu`, and every tier-gated feature declares its CPU answer | ...

### Workflow text this story replaces

`.claude/WORKFLOW.md`, "Equipped viewer verification", today:

> For `gate --sprint` and `gate --all`, use an equipped Mac with a qualified GPU, the approved local corpus and the Chrome stable build approved for the native video check. Export `OCELLI_F262_EQUIPPED=1` and set `OCELLI_F262_CHROME_VERSION` to the approved four-part version. The viewer gate checks that version against the installed browser.

`.claude/WORKFLOW.md`, "When this file changes", steps 1 to 5: AS_BUILT note, update the file, update affected `.claude/commands/*.md`, run `python3 scripts/sync_agent_skills.py` then `--check`, commit the workflow change separately.

### What exists today, measured at `b162a76b`

| Place | What it assumes |
|-------|-----------------|
| `bin/ocelli.sh` 245-249, `viewer_browser_capture` | `OCELLI_F262_EQUIPPED=1` refuses unless `uname -s` is `Darwin`: "The equipped viewer browser profile requires macOS and VideoToolbox." |
| `bin/ocelli.sh` 345-349 | The native command block is guarded by the literal line `if [ "${OCELLI_F262_EQUIPPED:-0}" = 1 ]; then`, which `workflow-commands.py` parses as `EQUIPPED_GUARD` |
| `bin/ocelli.sh` 927-932, `gate --sprint|--all` | Refuses unless `OCELLI_F262_EQUIPPED=1` and `OCELLI_F262_CHROME_VERSION` matches `^[0-9]+(\.[0-9]+){3}$`. Host-neutral, kept |
| `bin/ocelli.sh` 1229-1251, `native` step 6 | A `Darwin` arm expecting `Tier Cpu, decided by NoAdapter` from the shipped desktop build (D-33). Already a per-host expectation with an honest `*` arm. Out of scope, unchanged |
| `examples/folder-viewer/build.rs` | Compiles `platform/*.c` and links VideoToolbox only when `CARGO_CFG_TARGET_OS` is `macos` |
| `examples/folder-viewer/src/lib.rs` 45-54 | `native_video*` modules exist only under `cfg(target_os = "macos")`. `NATIVE_VIDEO_ADAPTER` is set at runtime by the C registration constructor |
| `examples/folder-viewer/src/serve.rs` 289-290 | `native_video::prime()` decodes a 64x64 H.264 clip at startup on macOS, result discarded |
| `workflow-gate.sh` | `OCELLI_F262_EQUIPPED=1` selects profile `equipped-native`, builds `wasm-video`, requires `approved-corpus` MPEG-2 fixtures and passes `--chrome-version` |
| `standing-capture.py` | Two profiles, `portable` and `equipped-native`. Equipped is exactly the 59 portable commands plus `video/native-scrubber`, 60 in all |
| `launch-native-preflight.mjs` 111 and 72-86 | `process.platform === "darwin"` assertion. The ONLY Chrome version check in the repository, read from `Info.plist` with `/usr/libexec/PlistBuddy`, and the launcher and `Google Chrome Framework` hashed |
| `video.mjs` 886 | `nativeOnly` asserts `process.platform === "darwin"` |
| `workflow-coverage.mjs` 1012-1014 | Picks the profile from the env var `OCELLI_F262_EQUIPPED` alone. The portable profile already returns `pendingNativeWorkflows` by name |
| `workflow-product.mjs` 20, 34 | Two asset sets. `equipped-native` adds the video routes, 37 in all |
| `scripts/verify_ledger.py` | Ledger entry `{gates, corpus, profile, agent, comparison?}`. Trailer `profile= gates= corpus= tree= [comparison...]`. No field can say a capability did not run |
| `scripts/sprint_workflow.py` `record-verification` | `{profile, result, gates, corpus, tree}`. Same gap |
| `.claude/commands/verify.md` 19-20, `run-sprint.md` 157, `close-sprint.md` 27-28, `release.md` 31, `docs/RELEASE.md` 137, `docs/DEVELOPER_SETUP.md` 99 | Link to the WORKFLOW anchor. Wording survives if the anchor is kept |
| `docs/lld/feature-availability.md` 426 | "The equipped macOS scope requires the complete set of physical GPU cases and a separate native AVC and Main 8 HEVC Scrubber receipt." |
| `docs/lld/build-targets.md` 1206-1209 | States the macOS link and that Linux has none. True after this story, unchanged |

Only `video.mjs` and `video-colour.mjs` launch Chrome stable (`channel: "chrome"`). Every other browser suite launches Playwright's bundled Chromium. So in the gate chain Chrome stable is consumed only by the native Scrubber today.

The physical-adapter requirement is already enforced per receipt: `mpr-case-receipts.mjs`, `fusion-case-receipts.mjs`, `documents-case-receipts.mjs` and the remote segmentation receipt refuse a fallback or SwiftShader adapter. This story adds no adapter check.

Windows is not reachable by the gate chain today, independent of video: `bin/ocelli.sh` and `workflow-gate.sh` are bash, `bin/folder-viewer-dev.mjs` refuses any platform but `darwin` and `linux`, and `launcher.mjs` (in the chain) resolves the listener with `lsof` and `ps`. README says "The launcher supports macOS and Linux."

The four `#[ignore = "requires access to macOS VideoToolbox hardware"]` tests in `native_video.rs` and `serve.rs` run in no gate profile today. Noted, not changed, because "the Mac path unchanged" is the constraint.

## What the specification does not cover

The HLD says nothing about which hosts run local verification. Every decision below is this plan's.

1. **Capability is observed from the product, never declared by the operator.** The release folder viewer gains a non-serving mode, `ocelli-folder-viewer --native-video-capability`, printing one JSON object and exiting. The gate runs it against the same binary whose SHA-256 the product proof already binds. No environment variable can add a backend.
2. **A host table says what each OS must have.** `examples/folder-viewer/tests/browser/native-video-hosts.json`: `{"schema": "ocelli-native-video-hosts-v1", "hosts": {"darwin": "videotoolbox", "linux": "none", "win32": "none"}}`. F-311 and F-312 change their row. Observed and expected must agree, in both directions. This is what keeps the Mac path from degrading: a Mac whose build lost the backend refuses rather than quietly running the smaller profile.
3. **Three profiles.** `portable` and `equipped-native` keep their meaning and command sets. A new `equipped` is the 59 portable commands with every equipped binding (approved-corpus MPEG-2, tier A device cases, Chrome identity) and a sealed `nativeVideo` block that is `unavailable` by name. The profile is derived from the capability record, so an equipped Mac cannot choose `equipped` and a Linux host cannot choose `equipped-native`.
4. **Chrome identity moves out of the native preflight** into `chrome-identity.mjs` and runs for both equipped profiles, per platform. The approved version therefore stays a checked requirement on a host without native video.
5. **"Unavailable" is a new evidence field**, carried by the sealed standing receipt, a per-tree record the gate writes, the verify ledger, the commit trailer and the sprint run state. Its vocabulary is closed: today exactly `native-video`.
6. **A backend that is compiled and registered but cannot decode the priming clip refuses.** It is not reported unavailable, because the host table says the backend belongs on that host. This matches today's Mac behaviour, where the native Scrubber would fail.
7. **Windows is designed, not observed** (Open question 1).

## Problem and reproducer

On this Linux host, `OCELLI_F262_EQUIPPED=1 OCELLI_F262_CHROME_VERSION=151.0.7922.137 bin/ocelli.sh gate --sprint` reaches `viewer-browser`, and `viewer_browser_capture` prints "The equipped viewer browser profile requires macOS and VideoToolbox." and returns 1. With equipped mode unset, `--sprint` refuses up front. So no Linux host can produce a sprint receipt, and the S52 close cannot run here. If the uname check were simply deleted, the Linux run would register 60 commands, fail at `video.mjs` 886, and the ledger would have no way to say what did not run.

## Scope, API and compatibility

In scope:

- Viewer mode `--native-video-capability`. Output, one line, schema closed:
  `{"schema":"ocelli-native-video-capability-v1","backend":"videotoolbox"|"none","registered":bool,"primed":bool|null}`.
  `backend` is the compile-time backend name (`videotoolbox` under `cfg(target_os = "macos")`, else `none`). `registered` is `NATIVE_VIDEO_ADAPTER.get().is_some()`. `primed` is `native_video::prime().is_ok()` when registered, else `null`. Any other argument keeps today's behaviour (no args) or exits 2 with a usage line. New file `examples/folder-viewer/src/native_video_capability.rs`, not cfg-gated, calling into the macOS modules under cfg. `native_video*.rs`, `platform/` and `build.rs` are not edited.
- `examples/folder-viewer/tests/browser/native-video-capability.mjs`. Exports `decideNativeVideo({host, report, table})` (pure) and `resolveNativeVideo(viewerPath)` (runs the binary, hashes it, reads the table, maps `process.platform`). Returns the record:
  `{schema:"ocelli-native-video-record-v1", host, expected, backend, registered, primed, state:"available"|"unavailable", reason, profile:"equipped-native"|"equipped", binarySha256, invocations:["video/native-scrubber"], cases:[the four NATIVE_NAMES]}`.
  `reason` is `null` when available, else `no-backend-declared-for-<host>`. CLI `--viewer PATH` prints it.
- `examples/folder-viewer/tests/browser/chrome-identity.mjs`, `chromeIdentity(launcher, chromeVersion)` returning `{chrome, chromeLauncherSha256, chromeFrameworkSha256, chromeIdentityPlatform}`:
  - `darwin`: today's code moved verbatim (PlistBuddy `CFBundleShortVersionString`, launcher and `Google Chrome Framework` hashed).
  - `linux`: launcher from Playwright `findExecutable("chrome")` (here `/opt/google/chrome/chrome`). Version from `execFileSync(launcher, ["--version"])` stdout only, which must match `^Google Chrome (\d+\.\d+\.\d+\.\d+)\s*$` (measured here: `Google Chrome 151.0.7922.137`, with a channel warning on stderr). The browser is one ELF, so the framework field hashes the launcher's realpath.
  - `win32`: version from the PE resource, `powershell -NoProfile -NonInteractive -Command "(Get-Item -LiteralPath '<launcher>').VersionInfo.ProductVersion"`, then `<dirname(launcher)>\<version>\chrome.dll` must exist and is hashed as the framework. `chrome.exe --version` prints nothing on Windows, so it is not used.
  - any other platform refuses by name.
- `bin/ocelli.sh`: the Darwin check is removed. The native block guard becomes `if [ "${OCELLI_F262_PROFILE:-portable}" = equipped-native ]; then`. The equipped preamble refuses a `OCELLI_F262_PROFILE` outside `portable|equipped|equipped-native`, `equipped*` without `OCELLI_F262_EQUIPPED=1`, `portable` with it, and requires `pkg-video` only for `equipped-native`. The `gate` summary prints, after reading `target/viewer-browser/capability-<tree>.json`, `UNAVAILABLE native-video on <host>: video/native-scrubber (4 cases). Not a pass for that capability.` The exit status is unchanged (green).
- `workflow-gate.sh`: builds the release viewer, resolves the record, derives the profile, exports `OCELLI_F262_PROFILE`, then runs the coverage preflight with that profile. `wasm-video` only for `equipped-native`. `approved-corpus` is required for both equipped profiles. After the inventory passes it writes the sealed record to `target/viewer-browser/capability-<tree>.json`.
- `standing-capture.py`: `--profile` gains `equipped`. New `--native-video-record PATH --native-video-record-sha256 HEX` required for both equipped profiles. It re-resolves the record itself (before and after the gate) and requires equality with the supplied one, binary hash equality with the product proof, and `record.profile == args.profile`. Chrome identity runs in a new `host_preflight` for both equipped profiles. The seal adds `equippedHost: {record, chrome}` and, for `equipped`, `nativeVideo: {state: "unavailable", reason, invocations, cases, workflows}` where `workflows` is the inventory's `pendingNativeWorkflows`.
- `workflow-commands.py`: `EQUIPPED_GUARD` follows the new guard line. `inventory(repo, "equipped")` returns the portable rows.
- `workflow-product.mjs`: `equipped` uses the portable asset set.
- `workflow-coverage.mjs`: profile comes from `--profile` (passed by `workflow-gate.sh`) and must agree with `OCELLI_F262_EQUIPPED`. `equipped` is handled like `portable` for native rows and reports `unavailableNativeWorkflows`.
- `launch-native-preflight.mjs` and `video.mjs`: the two `darwin` assertions become `resolveNativeVideo(viewer).state === "available"`, and `browserIdentity` calls `chromeIdentity`.
- `scripts/verify_ledger.py`: `record` for `--profile sprint|release` reads `target/viewer-browser/capability-<tree>.json` for the tree it records, and refuses when absent, malformed or for another tree. Entry gains `host` and `unavailable: [{capability, host, reason, invocations, cases}]`, empty on a Mac. `trailer` appends ` unavailable=native-video@<host>` only when non-empty. `check-commit` validates any `unavailable=` value against `^native-video@(darwin|linux|win32)(,...)*$`.
- `scripts/sprint_workflow.py record-verification`: copies `host` and `unavailable` from the ledger entry for the staged tree when present. `close-preflight` prints the list and accepts it (Open question 2).
- Workflow and docs, see LLD and user-facing sections.

Non-goals: a Linux or Windows decoder (F-311, F-312), running the ignored VideoToolbox Rust tests, porting `launcher.mjs` or the bash wrapper to Windows, any change to `native` step 6, any adapter qualification change.

Compatibility: an equipped Mac produces the same 60 commands, the same native preflight and the same trailer bytes. The Mac proof gains `chromeIdentityPlatform: "darwin"` and the standing receipt gains `equippedHost`. Old trailers without `unavailable=` stay valid.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| `workflow-gate.sh` profile choice | `resolveNativeVideo` over the release viewer | `OCELLI_F262_EQUIPPED=1` only | `OCELLI_F262_PROFILE`, record file |
| `bin/ocelli.sh viewer_browser_capture` native block | `OCELLI_F262_PROFILE` set by the recorder | Selector only, the command re-checks | 59 or 60 commands |
| `video.mjs --native-scrubber`, `launch-native-preflight.mjs` | `resolveNativeVideo`, `chromeIdentity` | In-chain re-check | Native report or named refusal |
| `standing-capture.py capture` and `seal` | `resolveNativeVideo` via Node, `chromeIdentity` via `host_preflight` | Before and after the gate | Sealed `equippedHost`, `nativeVideo` |
| `workflow-coverage.mjs --inventory` | Sealed receipt profile | Cross-checks the env var | `unavailableNativeWorkflows` |
| `bin/ocelli.sh gate` summary | Record file for the staged tree | Any profile that ran `viewer-browser` | `UNAVAILABLE` line |
| `verify_ledger.py record/trailer/check-commit` | Record file, then the ledger entry | sprint and release profiles | `unavailable=native-video@linux` |
| `sprint_workflow.py record-verification`, `close-preflight` | Ledger entry | sprint | Run-state field, printed list |
| Unchanged: `gate viewer-browser` without equipped mode, `viewer-browser-hosted` | Portable profile | No record is needed | Same as today |

The host table owns the expected backend. The viewer owns the observed backend. `decideNativeVideo` alone owns the comparison and the profile.

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Equipped gate, host `darwin`, table `videotoolbox` | `{backend: videotoolbox, registered: true, primed: true}` | `available`, profile `equipped-native`, 60 commands, empty `unavailable` | none |
| Equipped gate, host `linux`, table `none` | `{backend: none, registered: false, primed: null}` | `unavailable`, profile `equipped`, 59 commands, `native-video@linux` | none |
| host `linux`, table `none` | viewer reports `videotoolbox` | none | "host linux declares no native video backend, the viewer reports videotoolbox", no profile, nothing captured |
| host `darwin`, table `videotoolbox` | viewer reports `none`, or `registered: false` | none | "host darwin requires the videotoolbox native video backend, the viewer reports none" |
| host `darwin` | registered, `primed: false` | none | "videotoolbox is compiled but did not decode the priming clip" |
| host not in table | any | none | "no native video declaration for host <x>" |
| `standing-capture --profile equipped-native` | record `unavailable` (env var or forced flag) | none | "equipped-native requires an available native video capability, the viewer reports none on linux" |
| `standing-capture --profile equipped` | record `available` | none | "an available native video capability must run the equipped-native profile" |
| capture in progress | record differs after the gate | seal refuses | "native video capability changed during the standing gate" |
| `verify_ledger.py record --profile sprint` | no record file for the tree | no entry written, any older entry for the tree already invalidated by `/verify` | "no native video capability record for tree <t>, run gate --sprint" |

Invariant: for one tree and one binary, every consumer reads the same record, and a record is only ever produced by running the binary.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| Capability record in the evidence dir | `workflow-gate.sh` | tree, `binarySha256` | Sealed into `standing-receipt.json` | Re-resolved before and after, a mismatch refuses the seal |
| `target/viewer-browser/capability-<tree>.json` | `workflow-gate.sh`, after the inventory passes | tree in the name and body | File exists | Written with exclusive create to a temporary then renamed. A rerun for the same tree replaces it only after its own inventory passes. A failed run leaves none for that run |
| Ledger entry `unavailable` | `verify_ledger.py record` | tree | Entry written | `/verify` invalidates first, so a failed rerun leaves nothing |
| Run-state `unavailable` | `record-verification` | tree | Appended | A fail result records it too |

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | `--native-video-capability` on the Linux release viewer prints `{"schema":"ocelli-native-video-capability-v1","backend":"none","registered":false,"primed":null}`, exits 0, opens no listener | `viewer capability mode` integration test in `examples/folder-viewer/tests/` asserting the exact line and no bound port | A mode that serves, or a hard-coded `none` that never reads the adapter | Implementation, Linux |
| AC2 | The same mode on an equipped Mac prints `videotoolbox`, `true`, `true` | Run by hand and inside AC10 | A `backend` from cfg alone that ignores registration | External, operator's Mac |
| AC3 | `decideNativeVideo` truth table: the nine state rows above, each refusal with its exact sentence | `native-video-capability.test.mjs`, pure, all three hosts | A comparison in one direction only, so a Mac with no backend downgrades | Implementation |
| AC4 | Negative control, Linux claiming VideoToolbox: `resolveNativeVideo` over a stub viewer that prints the Mac line, on Linux | Probe `native-video.linux-claims-videotoolbox` | Trusting the binary's claim over the host table | Implementation, `gate guards` |
| AC5 | Negative control, Mac with the backend absent: host `darwin`, report `none` | AC3 row, plus probe `native-video.darwin-backend-absent` that runs only where `process.platform` is `darwin` | Falling back to `equipped` on a Mac | Implementation (pure), external on the Mac for the probe |
| AC6 | Negative control, env var set with no backend: `OCELLI_F262_EQUIPPED=1`, `standing-capture --profile equipped-native` with the Linux viewer | Probe `standing-capture.native-profile-without-backend`, and `OCELLI_F262_PROFILE=equipped-native bin/ocelli.sh viewer-browser-capture` reaching `video.mjs` refuses | Selecting the profile from the env var | Implementation |
| AC7 | A Mac cannot dodge native: `--profile equipped` with an `available` record refuses | Probe `standing-capture.equipped-with-available-backend` with a stub available record | A host choosing the smaller profile | Implementation |
| AC8 | Chrome identity per platform: Linux parses `Google Chrome 151.0.7922.137` from stdout, refuses a mismatch, refuses unparseable output. Windows reads ProductVersion and requires `<version>\chrome.dll`. Darwin output unchanged | `chrome-identity.test.mjs` with fake executables and an injected exec for win32 and darwin, plus a live Linux call | Reading stderr, a prefix match that accepts `151.0.7922.1370`, or skipping Chrome when native is unavailable | Implementation, Linux live |
| AC9 | Linux equipped run: `OCELLI_F262_EQUIPPED=1 OCELLI_F262_CHROME_VERSION=151.0.7922.137 bin/ocelli.sh gate viewer-browser` registers 59 commands, seals `equippedHost` with linux Chrome identity, seals `nativeVideo` unavailable naming `video/native-scrubber` and the four cases, prints the `UNAVAILABLE` line, exits 0 | Integrated run on this host, Quadro P400 over Vulkan | Recording the run as `portable`, or dropping the name | Integrated, this Linux host |
| AC10 | Mac unchanged: on the equipped Mac the same command registers 60 commands, runs the native preflight and `video/native-scrubber` with four `scrubber-painted` native rows, prints no `UNAVAILABLE` line, and the ledger trailer has no `unavailable=` | Operator run | Any loss of a Mac receipt | External, operator's Mac (Open question 2) |
| AC11 | `verify_ledger.py record --profile sprint` derives `unavailable` from the record. Trailer `... tree=<t> unavailable=native-video@linux`. `check-commit` accepts it and refuses `unavailable=native-video@plan9` and `unavailable=gpu@linux` | `scripts/tests/test_verify_ledger.py` cases, probes `ledger.record-without-capability-record`, `ledger.check-commit-unknown-unavailable` | A hand-typed flag that an agent can omit, or a trailer that drops the field | Implementation |
| AC12 | A record file for another tree, or a malformed one, refuses `record` | Same test file, with an otherwise valid ledger and tree | Keying on file presence only | Implementation |
| AC13 | `record-verification --profile sprint` carries `host` and `unavailable`, and `close-preflight` prints them | `scripts/tests/test_sprint_workflow.py` | A run state that reads green with no trace | Implementation |
| AC14 | `gate --floor`, `gate viewer-browser` without equipped mode and `viewer-browser-hosted` behave as today | Existing suites and `ci_floor_check` | Leaking the new requirement into the portable path | Implementation |
| AC15 | Every new refusal site is claimed. `python3 scripts/guard_census.py` reports 0 watched by nothing and the runbook table is regenerated | `gate guards` | A refusal added without a probe or standing test | Implementation |
| AC16 | WORKFLOW, commands and adapters agree. `python3 scripts/sync_agent_skills.py --check` passes. The workflow commit is separate. the new row resolves in `deviation_check.py` | `gate prose`, `deviation_check.py`, `git log` | A workflow change folded into the feature commit | Integrated |

## Approach

Order: viewer mode and AC1, pure decision and AC3, Chrome identity and AC8, harness wiring (`workflow-gate.sh`, `bin/ocelli.sh`, `standing-capture.py`, `workflow-commands.py`, `workflow-product.mjs`, `workflow-coverage.mjs`, `video.mjs`, `launch-native-preflight.mjs`), ledger and run state, probes, docs, then AC9 on this host.

Rejected alternatives:

- An env var such as `OCELLI_NATIVE_VIDEO=videotoolbox`. It is the exact claim the operator asked to make impossible.
- Inspecting the binary's linked frameworks (`otool`, `ldd`, `dumpbin`). Three per-OS tools that prove linkage, not that the adapter registered or decodes.
- Reusing `portable` for a Linux equipped run. A portable receipt must never satisfy `--sprint`, and the ledger could not tell them apart.
- Dropping the Chrome version requirement where native video is unavailable. It would make the required env var check nothing, and F-311 needs the Linux path anyway.

## Dependencies, write ownership and resources

No story dependencies. F-311 and F-312 depend on this. Exclusive files: `bin/ocelli.sh`, `scripts/verify_ledger.py`, `scripts/sprint_workflow.py`, `scripts/guards/catalogue.py`, `.claude/WORKFLOW.md`, `docs/hld/DEVIATIONS.md`, the browser harness files above. Any other S52 story touching `bin/ocelli.sh` or the catalogue serialises with this one. The AC9 run holds the GPU and the browser exclusively.

## Verification and evidence reuse

Focused: `node --test examples/folder-viewer/tests/browser/native-video-capability.test.mjs chrome-identity.test.mjs workflow-inventory.test.mjs`, `python3 -m unittest scripts/tests/test_verify_ledger.py scripts/tests/test_sprint_workflow.py`, `bin/ocelli.sh test ocelli-folder-viewer`, `bin/ocelli.sh gate guards`, `bin/ocelli.sh gate guards-deep` for the new deep probes, `python3 scripts/guard_census.py --check-runbook`, `python3 scripts/deviation_check.py`, `python3 scripts/sync_agent_skills.py --check`.

Mutations, each red then restored: the host table's `linux` set to `videotoolbox` (AC4 control flips), the decision comparing one direction only (AC5 red), `standing-capture` reading the profile from `OCELLI_F262_EQUIPPED` (AC6 red), the trailer omitting `unavailable` (AC11 red), Linux version parse taking stderr (AC8 red).

Final: the feature profile at the integration tree. AC9 is the Linux equipped observation. It is equipped evidence for the `equipped` profile on Linux only and says nothing about the Mac. AC2, AC5's probe and AC10 stay open until the operator's Mac runs them. Any change to the viewer binary, the host table, the harness files or the ledger invalidates AC9.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none, verification tooling and a non-serving viewer mode
- unsafe: none. The capability mode reads `NATIVE_VIDEO_ADAPTER` through the existing safe API
- Tier A (WebGPU): n/a, no rendering change. Device cases keep running at tier A on every equipped host
- Tier B (WebGL2): n/a, no rendering change
- Tier C (CPU): n/a, no rendering change. Native video itself now follows the same rule a tier does: unavailable by name, never a different result

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| unit | Decision truth table, all hosts, every refusal sentence | `examples/folder-viewer/tests/browser/native-video-capability.test.mjs` |
| unit | Chrome identity on three platforms with fake executables | `examples/folder-viewer/tests/browser/chrome-identity.test.mjs` |
| unit | Ledger derivation, trailer, check-commit vocabulary | `scripts/tests/test_verify_ledger.py` |
| unit | Run-state field | `scripts/tests/test_sprint_workflow.py` |
| unit | Capability mode output and no listener | `examples/folder-viewer/tests/` |
| browser | Linux equipped standing gate, 59 commands, unavailable sealed | `gate viewer-browser`, AC9 |
| browser | Mac equipped standing gate unchanged | `gate viewer-browser`, AC10, operator |

No pixel or geometry arithmetic, so no `fixture` row.

## Parity surface covered

None. This is verification infrastructure.

## Deviations

A new row is needed, named under Open questions as the next free number, thirty-eight (`deviation_check.py` reports 37 declared, D-37 the last). Proposed row:

| (next free number) | §11, "Every pull request renders the corpus in CI", already moved to a local `/verify` by D-04, and §27.2 R6, "Provenance trailer on every commit" | A local sprint or release verification may run on any equipped host. Native video is a per-host capability observed from the built folder viewer against `native-video-hosts.json`. A host without it runs the `equipped` profile, and the ledger, trailer and run state record `unavailable=native-video@<host>` by name | Operator decision 2026-12-09, Ocelli is OS-agnostic. §31's rule, a feature that cannot run marks itself unavailable and never silently produces a different answer, applied to verification. F-310, with F-311 and F-312 to narrow it | F-310 |

## LLD impact

- `docs/lld/feature-availability.md`, "Showcase workflow verification": three profiles, the capability record, and the Mac sentence at 426 rewritten as the `equipped-native` case.
- `docs/lld/build-targets.md` 1206: add one sentence pointing to the capability mode. The existing statement stays true.
- `docs/lld/guards.md` if it lists guard families, and the generated table in `docs/runbooks/guard-verification.md`.

## User-facing documentation impact

- `.claude/WORKFLOW.md` "Equipped viewer verification" rewritten, anchor kept, so `verify.md`, `run-sprint.md`, `close-sprint.md`, `release.md`, `docs/RELEASE.md` and `docs/DEVELOPER_SETUP.md` keep working links. `verify.md` "Recording, and the trailer" gains the record-file rule and the `unavailable=` field. `close-sprint.md` step 3 drops nothing but notes the printed list. Then `python3 scripts/sync_agent_skills.py` and `--check`. AS_BUILT "Notes for future sessions" names the trigger. Workflow commit separate from the feature commit.
- `README.md`, `use.html`, `more.html`: no change. They describe the viewer (VideoToolbox in the macOS viewer), which is unchanged.

## Open questions

1. **Windows scope.** The operator wants Windows equipped hosts. The chain cannot run there today for reasons unrelated to video: bash wrapper, `folder-viewer-dev.mjs` refuses `win32`, `launcher.mjs` uses `lsof` and `ps`. No Windows host is available to observe a fix. ACs affected: AC8, AC16, and whether the new deviation claims Windows.
   - (a) F-310 ports those pieces too. Unobservable here, roughly doubles the estimate.
   - (b) F-310 ships the Windows branches of capability and Chrome identity with fake-executable tests, the host table's `win32: none` row, and an up-front named refusal on Windows naming the three blockers. The port moves into F-312, which already owns a Windows host.
   - Recommendation (b). Deferral consequence: none for S52, Windows stays refused by name rather than failing midway.
2. **Can S52 close on Linux while AC2, AC5's probe and AC10 are unobserved?** F-310 changes the code every Mac receipt passes through, and only a Mac observes that it still works.
   - (a) Close S52 on Linux with those rows open, owned by the operator's next equipped Mac run, recorded in F-310's handoff and CURRENT_SPRINT.
   - (b) One equipped Mac `gate viewer-browser` run on the final S52 tree before close.
   - (c) Also add a standing rule: `close-preflight` refuses `native-video` unavailable when the sprint diff touches the native video path set (`examples/folder-viewer/src/native_video*.rs`, `platform/`, `build.rs`, `native_video_capability.rs`, `launch-native-preflight.mjs`, `native-video-case-receipts.mjs`). Under (c) S52 itself could not close on Linux.
   - Recommendation (b) for S52 if the Mac is reachable, else (a). Adopt (c) from S53, filed as its own small story, so a later sprint cannot change VideoToolbox code and close where it never ran.
3. **Estimate.** Thirteen files across Rust, Node, Python and bash, plus probes and docs. Recommendation: 1.5w. Deferral consequence: the provisional 1w undercounts the S52 load.
4. **Release.** Should `/release` accept `unavailable=native-video`? The VideoToolbox backend lives only in the private folder viewer, and no published npm package contains it. Recommendation: accept, with the trailer recording it, and revisit when a native backend ships in a published artifact. AC affected: AC11.

## Operator answers, 2026-12-09

1. Windows scope: (b). Windows branches of capability and Chrome identity ship with fake-executable tests, the host table's `win32: none` row, and an up-front named refusal on Windows naming the three blockers. The port moves into F-312.
2. Closing S52: (b) if the Mac is reachable, one equipped Mac `gate viewer-browser` run on the final S52 tree before close, otherwise (a), with AC2, AC5's probe and AC10 open and owned by the operator. Rule (c) is adopted from S53 as its own small story.
3. Estimate: raised from 1w. The ledgers carry whole weeks, so it is recorded as 2w.
4. Release: `/release` accepts `unavailable=native-video`, recorded in the trailer, revisited when a native backend ships in a published artifact.

## Amendment, 2026-12-09, operator

The implementation run diagnosed three Linux failures of `gate viewer-browser`, and the operator brought all three into F-310. The three ACs below join the inventory.

1. **`changed.mjs`'s 1000 ms bound.** F-224 AC17 states the bound on the F-216 host. The run measured 812 ms on one pass and 1153 to 1292 ms on others, with the files in `/dev/shm` as well, on a loaded i7-4770. The Mac measured 268 ms. The bound is asserted only on the qualified host's profile, `equipped-native`. Every other profile records the measured time as an observation line, neither a pass nor a fail. The read count, concurrency and coalescing checks stay on every host. The same rule covers the two other selection-to-completion bounds in that script, the queued sweep and the probe priority cases, because they state the same one second.
2. **`compare.mjs`, "file is no longer held".** A product race. A prefetch decode retired b's posted bytes, so the first compare was 410. The retry held both files again, the page's `/histogram` on the new a completed a's decode first, and that decode retired a's posted bytes before the retried compare arrived, so the retry was 410 too. The fix is in the folder viewer server. A hold carries the page's compare number, `X-Ocelli-Hold: compare-<n>`. A `POST /file` carrying it, or `POST /compare-hold` for a file the page already posted, keeps that id's posted bytes whole through a completed decode, still charged to the cache budget and still reachable by eviction. The compare request carries the page and number, and when it settles, served, refused or gone, every hold of the page numbered at or before it leaves. Placing a hold releases nothing, so a hold the live compare renewed survives an abandoned one (review pass 1, S1). An abandoned compare's holds leave at the page's next settled compare, at a forget of the id or the page, or when eviction takes the bytes. The compare sheet holds every id its compare names, reused ids included.
3. **Command 04, `view-tools/default`.** A harness race in `mpeg2-scrubber-case-receipts.mjs` `observeNetwork`. The page superseded a `/video-want`, its 409 arrived, and the browser retired the body before the eager read. A second Linux run lost the body of a superseded want answered 200 the same way. For a request answered with anything but 200, or never answered, the recorder takes the URL, status and refusal code from the headers and never reads the body. The client in `packages/core/src/video-folder-page.ts` cancels the body of a 200 it superseded, and CDP can lose a 200 body the page did read, so the harness tees the page's own copy of each 200 `/video-want` and `/video-source` JSON body, and the byte count and SHA-256 of each 200 `/preview` body, and reads that when CDP has none. A 200 whose body neither side holds is recorded as retired, and its read failure is kept, so a request the receipt needs still fails with that error. The receipt lists every superseded request and refuses one the server never answered. Review pass 2 closed the set: a superseded refusal must be 409 `video-stale` on `/video-want` or `/video-source`, or 409 `video-frame-required` on `/preview`, and a superseded want must have been issued before the selected want, so a product refusal mid-scrub fails the receipt. No product change.

| AC | Statement | Evidence | Wrong implementation it rejects | Owner |
|----|-----------|----------|---------------------------------|-------|
| AC17 | The 1000 ms bounds in `changed.mjs` fail a run only on profile `equipped-native`. On `portable` and `equipped` the measured time is printed as `observation on profile <p>, not a pass or fail: ...`. The read count, concurrency and coalescing checks refuse on every profile | `changed.test.mjs`. Mutation: dropping the profile check turns three of its tests red | A bound loosened for every host, or a slow host passing silently | Implementation |
| AC18 | A compare hold keeps a file's posted bytes through a completed decode until a compare naming it settles, and the bytes stay charged. The traced ordering, prefetch drops b, retry holds again, decode of a completes, then compare, answers 200. A reused id's hold renewed by the live compare survives the abandoned compare. An abandoned hold is released by the page's next settled compare, by a forget, by a page forget and by eviction, with nothing left charged | `held.rs` `compare_hold_tests`, `serve.rs` `compare_retry_reads_a_file_whose_decode_completed_before_it` and the header test. Mutations: the decode ignoring the hold, the compare route not releasing, a forget keeping the hold, no renewal, and a release by ids instead of by page and number, each red | A retry that can still lose a file to a concurrent decode, or a hold that leaks | Implementation |
| AC19 | A superseded MPEG-2 request is recorded by URL, status and refusal code without a body read, a 200 body CDP lost is read from the page's tee'd copy, one neither side holds is recorded as retired with its failure kept for a request the receipt needs, and the receipt refuses a superseded request that was never answered | `mpeg2-scrubber-case-receipts.test.mjs` superseded 409 and aborted-want tests. Mutation: reading the body of a 409 turns the 409 test red | A receipt that drops superseded traffic or fails on a retired body | Implementation |
