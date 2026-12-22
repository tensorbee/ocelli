# F-129 review, pass 5

**Reviewed**: staged tree `e4391b9fb715d8266460ad205cd082e2cf53853c` against `efbca08cb60a2ae8ef8b82eaef183a24a227ba0c` for the CI repair
**Author and reviewer**: Codex sprint implementation, independently reviewed by the Codex agent assigned to F-129 review
**Result**: 0 defects, 0 smells, 0 nitpicks

## Acceptance challenged

AC6 for the layout fixture and the direct dependency contract. This pass
checked the existing 64-byte record's provider, presentation and reserved
bytes. It checked that each volume build probe still has a healthy
control or a controlled missing dependency, and that indirect reachability
cannot substitute for the volume worker's direct reslice provider.

## Evidence

| Command or selected cases | Source and input | Evidence | Exit and observation |
|---------------------------|------------------|----------|----------------------|
| `cargo test -p ocelli-wasm --no-default-features --features volume-worker the_facts_record_layout_is_fixed --lib` through `bin/ocelli.sh` | Native fixture with a presented CPU slot | Executed in this review | 0, 1 passed |
| `python3 -m unittest discover -s scripts/tests -p test_decode_graph_check.py` | Build graph unit fixtures including both direct dependencies and indirect-only compute | Executed in this review | 0, 25 passed |
| `python3 scripts/decode_graph_check.py` | Actual workspace feature and package graphs | Executed in this review | 0 |
| `python3 scripts/guard_probe.py --profile floor` filtered to the volume worker feature-set and absence probes and the six volume graph probes | Scope and healthy controls for the reviewed graph changes | Executed in this review | 0, all 8 refusal probes had their declared reason and 2 healthy controls passed |
| `python3 scripts/guard_census.py` and `python3 scripts/guard_census.py --check-runbook` | Current census budget and generated runbook | Executed in this review | 0 for both |
| `git diff --check` against the pass base | Pinned staged CI repair | Executed in this review | 0 |

## Defects

None found in the reviewed scope.

## Smells

None found in the reviewed scope.

## Nitpicks

None recorded.

## Verified clean

The fixture checks CPU provider at byte 53, successful presentation at
byte 54 and zero at reserved byte 55. It retains the checks for the
unchanged record length, window and trailing slab maximum. No encoding or
renderer behavior changed in this repair.

The exact feature guard retains the same reviewed feature set and now
names the required direct compute edge in its refusal. The healthy graph
contains both volume and compute. The indirect-edge probe keeps both
packages in the full tree and removes the direct edges in separate
classifications. The probe requires the dedicated compute reason before
letting the runner validate the separate volume reason. Unresolved depth
walks and missing renderer, parser or volume dependencies still refuse.
The census update accounts for one additional named decode-graph site.

## Limitations and handoff

This was a bounded CI repair review. Browser and GPU checks were outside
this pass. The targeted CPU checks and controls do not replace a complete
sprint verification run.
