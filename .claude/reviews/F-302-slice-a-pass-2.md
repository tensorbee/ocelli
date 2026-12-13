# F-302 review, slice A pass 2

**Reviewed**: staged tree `0720d4ab6319c785f6822979cc042fb32c8a2c49`, HEAD `0df8ccab` plus the staged change set (ten files, now including `docs/lld/public-api.md`). No unstaged tracked paths before or after. This report is the only file the pass wrote. Mutations and probes ran in a detached `git worktree` under the scratchpad with the staged patch applied. I removed it afterwards.
**Scope**: slice A, AC1 to AC4 and AC8, and the remediation of pass 1's D1, S1, N1 and N2.
**Author / reviewer**: the author is the Claude implementer agent. The reviewer is an independent Claude Opus 5.5 subagent, the same one that wrote pass 1. It wrote none of the code or the remediation.
**Result**: 1 defect, 0 smells, 2 nitpicks

## Pass 1 findings

- **D1, `StackFrameKey` documented as unchecked.** The "not checked" sentence is now true. It names `HandoffMeta` and `PackedCommand`, and it states that `writeStack` installs a key with an extra field that `releaseFrame` refuses. The `StackFrameKey | releaseFrame` row is true (`frame-cache.ts:168`). **Closed.** The new rows beside it carry D1 below.
- **S1, no key above 2^53.** `FRAME_KEY.series` is `0x20_0000_0000_0001n`. With `BigInt(Number(series))` at the export call, the unit test goes red. A `& 0xffff_ffffn` truncation also goes red. The boundary series is `0x20_0000_0000_0005n`, and the new step `releaseFrame({ series: BigInt(Number(series)) })` is false against the module. On a fresh dev build, an export that rounds the series through `f64` makes the boundary test red. **Closed.**
- **N2.** `instance: -1`, `instance: 2 ** 32` and a `null` key are tested. Each case asserts that no export call was made. **Closed.**
- **N1.** `writeStack` is unchanged and is now documented. The lead decides on it.

## Recount and the new table rows

- **Fifteen.** `OPTION_KEY_LISTS` (`options.ts:283-297`) has 15 entries. The table in `public-api.md:141-157` names the same 15 types, with no extra row and no missing one (sorted diff, empty). The in-scope sentence adds `RenderedSecondaryCapture` and `StackFrameKey` beside `FrameCommitMeta`. That matches the seed in `optionTypeNames`, and `options.test.ts` passed.
- **`ResidentFrameRequest | frameResident and showResident`.** True. Both call `residentRequest` (`frame-cache.ts:92`).
- **`RenderedSecondaryCapture | writeRenderedSecondaryCapture`.** True. `secondary-capture.ts:343` calls `refuseUnknownOptions` with that owner.
- **`VideoSourceOptions | loadVideo`.** True on the code. A probe with an extra key got `OcelliError` `UnknownOption`, "VideoSourceOptions has no option "zzUnknown"". It comes as a **rejected promise**, not a synchronous throw (`loadVideo` is `async`, `video.ts:3139`). See D1.
- **`VideoDicomwebRequest | loadVideo ... and openDicomweb`.** Not true as the section reads. See D1.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `npx vitest run frame-cache.test.ts options.test.ts index.test.ts` | staged patch | now | 0, 21 passed |
| TS mutation: `BigInt(Number(series))` at the export call | `frame-cache.ts:172` | now | red, the call strings differ |
| TS mutation: series `& 0xffff_ffffn` | `frame-cache.ts:169` | now | red |
| `wasm-pack build crates/ocelli-wasm --dev --target web`, fresh, into scratch, then the boundary config | staged patch | now | 24 of 27. The F-302 test passes. The 3 failures are the `pkg-volume` describe, which needs a module the header's build does not make (pass 1 N3) |
| Boundary mutation: export passes `(series as f64) as u64` | `session.rs:2174`, rebuilt | now | red, "expected false to be true" |
| Boundary mutation: export masks series to 32 bits | `session.rs:2174`, rebuilt | now | red, "expected false to be true" |
| Boundary mutation: export always returns 1 | `session.rs:2174`, rebuilt | now | red, "expected true to be false" |
| Boundary mutation: no `emit_band` | `session.rs:849`, rebuilt | now | red, "expected [] to deeply equal [ 'cache.pressure' ]" |
| Probe: `loadVideo({ canvas, zzUnknown: 1 })` | scratch test file, removed | now | rejected, `OcelliError` `UnknownOption` |
| `video.test.ts` "the new local refusals stay static and never echo request-controlled text" | staged patch | now | 0, 1 passed. It asserts that `openDicomweb` with an unknown key rejects with `VideoError` code 0, "the dicomweb request was refused" |
| `session.rs`, `frame-cache.ts`, `options.ts`, pin tuple | unchanged since pass 1 (same diff stat) | pass 1 | AC1 to AC3 and AC8 evidence carried |

## Defects

### D1, the `VideoDicomwebRequest` row says the shared refusal rule covers a route that does not use it

**Where**: `docs/lld/public-api.md:157`, the row `VideoDicomwebRequest | loadVideo for its dicomweb option, and openDicomweb`, read together with `:134` ("each entry point calls [`refuseUnknownOptions`] before it reads a field") and "What is refused" at `:164-166` ("throws `OcelliError` code `UnknownOption`. The message is `` `${owner} has no option ...` ``").
**Trigger**: `video.openDicomweb({ ...request, zzUnknown: true })`, or `loadVideo({ canvas, dicomweb: { ...request, zzUnknown: true } })`.
**Expected and actual**: the section says this rejects with `OcelliError` `UnknownOption` and a message naming the key. In fact neither route calls `refuseUnknownOptions`. `normalizeDicomwebRequest` (`video.ts:2731-2746`) does its own `Reflect.ownKeys` scan and throws `VideoError(0, ...)`. `openDicomweb` then rejects with `VideoError` code 0, "the dicomweb request was refused" (`video.ts:855`). The existing video test asserts exactly that, and it passed now. `loadVideo` rethrows it as `VideoControlRefused("dicomweb", "the dicomweb request was refused")` (`video.ts:3184`). The message is static by design, so it never names the key. That is the opposite of the documented message format.
**Related, same rows**: `loadVideo` is `async`, so its `VideoSourceOptions` refusal is a rejected promise. The paragraph at `:178` lists only "the three QIDO searches" as rejecting rather than throwing synchronously. Now that `loadVideo` is in the table, that list is incomplete.
**Contract**: microscope section 3. The pass 1 remediation added these rows, so they are new claims in this diff.
**Smallest fix**: in the row (or a sentence after the table), say that `VideoDicomwebRequest`'s keys are checked against `VIDEO_DICOMWEB_REQUEST_KEYS` by the video route's own normalizer. Give the refusal as `VideoError` code 0 from `openDicomweb` and `VideoControlRefused` code `dicomweb` from `loadVideo`, both with a static message that does not name the key. Add `loadVideo` beside the QIDO searches as an entry point that rejects its promise.

## Nitpicks

- **N1, pre-existing, now visible through the new row.** `loadVideo` refuses against `VIDEO_LOAD_KEYS` (`video.ts:130`, `:3140`), not against `VIDEO_SOURCE_OPTION_KEYS`, the list registered in `OPTION_KEY_LISTS`. The two hold the same seven names today. `OPTION_LISTS_COMPLETE` guards only the registered copy, so a new `VideoSourceOptions` field added to it and not to `VIDEO_LOAD_KEYS` would pass the census and still be refused by `loadVideo`. This is not in F-302's diff.
- **N2, carried.** `writeStack` does not check `StackFrameKey` records. This is now documented and is the lead's decision.

## Verified clean

- Pass 1's AC1 to AC3 and AC8 evidence still applies. `session.rs`, `frame-cache.ts`, `options.ts` and the pin tuple have the same diff as in pass 1.
- The boundary test's series change from `0x1_0000_0005n` to `0x20_0000_0000_0005n` leaves the earlier F-231 steps green on the built module. No other literal in the file depends on the old value.
- `2^53 + 5` rounds to `2^53 + 4` as an `f64`, so the Number-rounded step names a key that is not held. The `f64` export mutation confirms it.
- No em-dash and no prose semicolon in the added lines.

## Limitations

- `gate --floor`, `gate guards`, clippy, fmt and the release size build were not rerun this pass. `session.rs` and the pin tuple did not change, so pass 1's size run stands.
- I did not run the `loadVideo` dicomweb refusal end to end, because the canvas check comes first and fails under Node. The claim rests on reading `video.ts:3178-3185`.
