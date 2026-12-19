# F-121 review, pass 1

**Reviewed**: temporary staged tree `60fc1a864a5d129085fc45b4400d6696610b8631` over `c9a09778ebce384aaeed9a2e7cf87878714659f2` in the worker checkout. Scope includes the 19 tracked changes. The separate index preserved the author's working index.
**Author / reviewer**: DeepSeek through OpenCode / Codex. Codex coordinated design and independently inspected the diff and exercised GPU and viewer paths.
**Result**: 2 defects, 0 smells, 0 nitpicks

## Acceptance challenged

AC1 to AC4. Followed physical level geometry from selection through the
binding, rollback and shader. The original full-voxel expectation failed
when a plane split a camera chord in half. The camera test now computes
the retained length for each sign. Fixed-axis centre sampling remains
separate. Checked against attempts that reversed the clipping side and
selected a moving opacity reference. Earlier receipts below precede the
latest capacity and browser edits and need replay.

## Evidence

Linux, NVIDIA Quadro P400, Chrome 159.0.8154.112 and Node 24.23.0.
Only synthetic rays and browser fixtures were used.

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| bin/ocelli.sh test ocelli-render --test raycast --test ray_gradient -- --ignored --test-threads=1 | Earlier worker GPU revision | Independent development run | 0, 27 ray and six gradient readbacks. 18 ordinary cases filtered |
| Same raycast selection with first-bind reservation test | Revised worker | Author development run | 0, 28 GPU cases, 18 ordinary cases filtered |
| node examples/folder-viewer/tests/browser/volume-ray.mjs | Equipped WebGPU, capacity and culling | Author run observed during review | Earlier runs failed at the coarse-first rebind and an inverted fingerprint check. The corrected A run reached the remote return after level change, rollback, seams and recovery. B still pending |
| git grep and source trace on reviewed tree | VolumeWorker scratch and rayCulling | Current | First allocation occurs in staging. Reset prose contradicts the assertions |

## Defects

### D1, ray scratch grows on the draw path

**Where**: crates/ocelli-wasm/src/volume.rs:1840 and crates/ocelli-wasm/src/volume/ray.rs:907
**What**: empty descriptor and flag vectors are first extended or resized during binding. Neither has a prior reservation. Progressive growth and a finer selected grid may exceed the capacity of a previous frame.
**Why it is wrong**: HLD 20 and the F-121 scratch contract require sizing at registration.
**Evidence**: the worker starts with a single bound brick. Tier A proved 38 visible at zoom 2. Inspection shows no initial reservation for the new vectors.
**Scope and regression**: multilevel and progressive binds. Reserve for the admitted grid and device slots, then verify stable capacities through coarse and fine binds.

### D2, successful reset reported as a refusal

**Where**: examples/folder-viewer/tests/browser/volume-ray.mjs:1585
**What**: the log claims a refused reset and describes level-zero bricks drawn for the coarse view.
**Why it is wrong**: AC1 distinguishes level choice from binding and AC4 distinguishes failure from recovery.
**Evidence**: the reset assertion accepts a new reply and matches the coarse fingerprint. A later pan is the refused operation.
**Scope and regression**: equipped acceptance evidence. Report the two bound counts and the actual refused operation.

## Smells and nitpicks

None. The complete feature profile and integrated comparison remain outstanding.
