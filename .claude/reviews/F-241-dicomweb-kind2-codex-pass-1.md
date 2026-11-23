# F-241 native kind2 DICOMweb adapter review, pass 1

Reviewer: Codex /root/review_f241_identity. Author: GLM. **1D / 0S / 0N**. Bounded source checkpoint needs a strict-schema repair. No actual wasm/HTTP/browser or whole-feature acceptance is granted.

Reviewed immutable full tree `90e19ccdca56b31682fdca64cf2f2db3e48f3d55` against accepted `7a5932adeb4ef04fa592686410274231892110a1` in `/private/tmp/ocelli-s48-f241-dicomweb-identity-glm`. Exactly six changed paths: Cargo.lock, crates/ocelli-wasm/Cargo.toml, src/video.rs, src/video/dicomweb_input.rs, src/video/video_glue.rs and scripts/decode_graph_check.py. Read the canonical final DICOMweb proposal, task, corrected author receipt, immutable adapter/routing/tests and existing composer/claim/install boundaries. Private approved plan d266d42ab2279c4f09073f8a8af9476a3144375b3e927f870dd98404dc6d3213 remains the component authority.

## D1: serde admits forbidden JSON representation shapes

`crates/ocelli-wasm/src/video/dicomweb_input.rs:55-67` derives Deserialize for the unit enum EnvelopeRepresentation. In serde_json this accepts an externally tagged object such as `{"uri":null}` as well as the required string `"uri"`. The derived structs EnvelopeExpected at74 and EnvelopeContext at117 also accept positional sequence arrays, despite the declared expected-object and context-object schema. `deny_unknown_fields` does not impose map-only representation.

An isolated CPU probe using the exact frozen adapter's actual `split_envelope` function accepted all these contexts:

- Legal control: `{"representation":"uri","expected":{"study_uid":"2.25.101","series_uid":"2.25.102","instance_uid":"2.25.103"}}`.
- Forbidden enum object: `{"representation":{"uri":null},"expected":{"study_uid":"2.25.101","series_uid":"2.25.102","instance_uid":"2.25.103"}}`.
- Forbidden expected array: `{"representation":"uri","expected":["2.25.101","2.25.102","2.25.103"]}`.
- Forbidden whole-context array: `["uri",["2.25.101","2.25.102","2.25.103"]]`.

Each probe has a valid LE envelope header and a one-byte borrowed body. All four return Ok from the actual splitter and produce the same URI/expected-identity request. A valid body therefore encounters no later shape check in compose_video_instance, which receives only the typed request. This is a concrete contract violation in the source codec, not a claim that current TS emits malformed shapes or that the one-byte probe body is a valid DICOM instance.

Repair narrowly: require JSON string representation and map/object forms for context and expected while retaining the typed schema, duplicates/unknown fields/null refusal, bounded parsing and existing composer. Add native controls with the valid conformant body that distinguish the three forbidden shapes from the legal URI/RS controls. No policy, API, tolerance, budget or generic parsing framework change is needed.

Probe evidence is `/private/tmp/S48-F241-kind2-review-probe/`. `adapter.rs` is copied from immutable git source with only split_envelope visibility changed from private to public. `main.rs` supplies the surrounding refusal enum and unused preparation-error stub so the exact splitter can be called directly. It links existing serde/serde_json/ocelli_dicom rlibs, not a rebuilt author target. Compile own exit0 and run own exit0. Compile warnings concern the intentionally unused preparation function/stub. `run.stdout` records all four accepted results. This runs the actual splitter and its serde derives, not wasm glue, full composer acceptance or an actual native Session install. Author source/index/artifacts were not changed.

## Sound boundaries and adjacent sequence reasoning

The envelope reads four explicit LE words after the16-byte guard, bounds context1024/body33554432, checked-adds the exact total under33555472 and refuses truncation/trailing bytes before context parsing/body slicing. The body borrows the owned Vec in place. UTF8/JSON errors become a static Instance20 sentence. Request values are not echoed. URI boundary is forbidden even as null, RS boundary is required as a string, and unknown/duplicate fields retain serde's checks. The defect above is about additional accepted representations, not those checks.

`video.rs:294-296` calls the existing composer then open_instance once. The accepted composer still owns UID VR/VM/value normalization, MIME one-part limits, File Meta contradiction and part transfer-syntax agreement. Prepare failures retain instance_refusal's established classes. The raw envelope drops when prepare_owned returns, before asynchronous install support waiting. Only the prepared stream/source survives. There is no whole-body copy merely to strip the envelope, second parse, retained context/cache or new result channel.

The actual five-argument export at `video/video_glue.rs:916-929` claims before kind/auxiliary validation, calls the shared router and existing open_claimed, and serializes this operation's local result. Kinds0/1 preserve their previous routing/conversion and auxiliary policies. Claim_owned_bytes at video.rs370-385 consumes an owned ticket and advances one nonzero intent before length validation. Foreign/missing/reused tickets stamp nothing and steal no live slot. Preparation never stamps.

Independent adjacent sequence challenged: accepted source Z remains while A waits for support. A foreign-ticket kind2 call, even with invalid kind/auxiliaries, stops at claim and cannot retire A. In contrast an OWNED kind2 call with a schema/body/auxiliary refusal stamps a newer intent before that refusal. A's later supported/unsupported/rejected support result is requalified at glue286 before propagation and settles16, without overwriting the newer refusal or touching Z. A subsequent valid retry claims a fresh intent and may install normally. The synchronous preparation paths touch neither accepted Session selection nor committed samples. Existing release also advances the same intent. This reasoning follows the actual production composition rather than the modeled arithmetic test being credited as an install replay.

## Tests, graph and evidence qualification

The nine added tests use real envelope/preparation/demux positives and static refusal controls, but omit the shapes in D1. The older-intent test explicitly models the install comparison after real claims. It does not execute a pending wasm support/install or prove accepted-source retention dynamically. This qualification in the corrected receipt is accurate.

Read `/private/tmp/f241-mutation-version.log`: removing only the version guard makes the otherwise valid conformant body prepare successfully, so the intended assertion fails with left None instead of the expected version refusal. Read `/private/tmp/f241-mutation-intent.log`: omitted stamping fails the intended0-versus1 assertion. These are meaningful author/root negatives, distinct from the discarded semantic-no-op attempt. The final source contains the version guard and intent.set. The author receipt distinguishes the earlier video.rs restoration hash from the later added test/format hash.

Root results `/private/tmp/S48-F241-root-dicomweb-kind2-90e19ccd/results.json` record11 direct own-exit0 checks and stable source pins, not reviewer executions. Root graph audit records six own-exit0 tree commands, render77/decode30/video112 with unchanged resolved package sets. Manifest/lock add only the named existing-version optional serde/serde_json edges for video-worker. The checker adds only those two expected feature pins, with no package allowlist or budget expansion. This matches the separately approved root audit scope.

No C1 query module declaration exists in this provider tree. Root must preserve the incoming separate C1 declaration when reconciling complete provider trees. No claim is made that this checkpoint already preserved it.

## Identities and own work

Final immutable source SHA-256:

- video.rs: `3069d2789d20552f1f9885dcc537f52cd693b435703eafbee25847ab47210ce7`
- dicomweb_input.rs: `aab594f83bc32d2abb6b4fb513224c639099b00ea97a1244ee66744b77a649b4`
- video_glue.rs: `da527af4227be5fc1e44d0186c05582eebabf32fc78b5e0acfcbefd5be181873`
- Cargo.toml: `069c6ab7e59656d228eddc4541db56f0b7618b0f9bdd69118abef6e3d0a3d3fc`
- Cargo.lock: `364daaedaf942cc6cbaea4d5130a025eca549ec1e34de6e885af0fbef3291e87`
- decode_graph_check.py: `4c3800b7477759aad3583ec9ed7ad7f7aa4e007a211a933b2ec7519b8480c3a0`

Own immutable git reads and isolated probe compile/run succeeded. An ancillary final `git write-tree` attempt was denied index.lock creation, exit128, causing its enclosing Python command to exit1 after the hashes/results were printed. No lock/index/source change occurred, no permission escalation was sought, and no current-index certification is claimed from it. This review pins immutable trees supplied above. No authored-checkout build/test, browser, actual wasm run, HTTP, measurement, security profile, canonical or product/index edit occurred.

Native source repair remains required for D1. Actual built owned/foreign/kind2 wasm controls, matched TS/core sender and worker, HTTP/startup lifecycle, browser identities/races, unchanged size acceptance, deferred combined-memory/performance acceptance and whole F-241 completion remain later obligations.

Coordinator disposition: D1 requires the narrow JSON-shape repair before acceptance. Root independently completed the eleven scoped checks on immutable90e19 with all own exits0 and stable source. These passing checks do not close the reproduced schema defect. GLM receives the repair in the same isolated provider checkout. No canonical product integration, ledger, commit or push.
