# F-270 independent decoder checkpoint, pass 4

Reviewed 2026-11-15. Formatting-delta review, not whole-story approval.

**Author**: GLM, substantive implementation and tests. Root Codex ran the
mechanical `bin/ocelli.sh cargo fmt -p ocelli-codec` command after pass 3
returned. **Reviewer**: independent Codex agent `/root/review_f241_identity`,
with no implementation or formatting authorship.

**Result**: 0 defects, 0 smells, 0 nitpicks in this bounded checkpoint.
Pass 3's formatting defect is closed. Earlier reviewed behavior remains
closed on unchanged substantive material. This does not complete F-270.

## Exact source and formatting proof

Reviewed full 123-path staged tree
`a9787d5411018fd15e029174aa01444bd9d3be71` in
`/private/tmp/ocelli-s48-f270`, base/HEAD
`bcb40b67de72f7682c7499105e0a81e369389726`. Independently compared all
read-only index entries with that tree before checks and at the end.
They match. No unstaged or nonignored untracked files were present.

The complete tree comparison against pass 3's
`999cdd401355ebf5e89feecba03f863b390c55fc` changes exactly one path,
`crates/ocelli-codec/tests/jpeg2000.rs`, with 75 insertions and 23 deletions.
Every vendor production/test file, fixture, generator, plan, provenance
record and pin script is byte-identical to pass 3.

Inspected every hunk. Independently passed the old test blob through
`rustfmt --edition 2024 --emit stdout`. Its output is byte-identical to
the new blob. This proves the claimed formatter-only transformation.
The assertions, fixture names, numeric pins, checked accesses, error
propagation and big-endian QCD construction remain intact. Joined `let`
statements are separated and long expressions are wrapped. No manual
logic or expectation change was found.

The supplied `/private/tmp/S48-F270-format-only.patch` exactly matches
`git diff --full-index` between the two trees. Patch SHA-256 is
`eca5a36e3da32515bf0db256b7230abbc401634d973c9928e24e3ed9cb02ee36`.
An initial comparison against git's abbreviated-index patch text differed
only in the index metadata. Comparing full-index output confirmed exact
identity. That diagnostic setup difference is not a product finding.

New test blob SHA-256:
`7ab7871e480dff56e2932378733be476b94351bf884a38794443089673981412`.
Scratch copies, formatter proof, patch and own logs are retained under
`/private/tmp/F270-pass4-review`.

## Own checks

Each exit is the command's actual process status. No source or index
mutation was needed.

| Command | Exit | Observation |
|---|---|---|
| `bin/ocelli.sh cargo fmt -p ocelli-codec -- --check` | 0 | The previously failing scoped format check passes |
| `bin/ocelli.sh clippy ocelli-codec` | 0 | Complete codec all-target selection passes |
| `bin/ocelli.sh test ocelli-codec --test jpeg2000` | 0 | 27 tests pass |
| Same with `--release` | 0 | 27 tests pass |

The existing vendored dead-code warnings remain warnings. No lint waiver,
gate edit, fixture change or tolerance change was introduced.

## Prior evidence and disposition

Pass 3's native 350-test vendored debug/release runs, full asset regeneration,
pin checks, isolated G1/G2/M1/M2/M3 mutations and actual Node wasm32 proof
remain prior evidence on byte-identical providers and assets. They were not
rerun or newly claimed in this formatting pass. In particular, the reviewed
level-32 wasm32 caller and direct-helper width/maximum-value observations
remain attributable to pass 3's retained source, modules and logs.

The fresh adapter runs execute all 27 tests after formatting, including
coefficient refusal and retry, decomposition-field refusal and retry,
zero-domain packet cases, existing-empty-precinct controls and unchanged
consumer assertions. They preserve the earlier findings' closure without
claiming general malformed-stream safety or validity for the edited
robustness streams.

The bounded checkpoint is clean. Final three-column 42-case LLD record,
marker-only damage catalogue, quiet AC12 timing, full feature profile and
integration remain open with their existing owners. No whole-story or
sprint readiness is inferred.

Only scratch evidence and this canonical report were written. The report
was not staged. No author source, plan, index, commit or publication was
changed. No browser, GPU, nested agent, patient data, corpus/data, F-273
plan or prohibited source was used.
