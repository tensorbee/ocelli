# F-281 design independent confirmation, Codex pass 2

Reviewed SHA-256: `917654fdb7eb43242afa2174e4001adae4cc61cdaf0fa7e9ab3916f78ed8eca5`. Product base: `0f6e455843abd6e35ed82b0da1fd1242adba009a`.
Result: revisions required. Counts: 1 defect, 0 smells, 1 nitpick.

Pass 1 D2 remains partially open. The write ownership paragraph at 974 to 976 still says the last two files are the two corrected sentences only. The following added sentence correctly says release.md changes executable preflight commands. Delete the old sentence-only qualification for release.md, retaining the bounded lint-policy prose correction and explicit adapter synchronization. This is the only remaining material scope contradiction.

Pass 1 N1 remains partially open. The Compatibility section correctly adds CARGO_BUILD_RUSTFLAGS and untracked build.rustflags without creating new refusal conditions. AC14 still says PWD=str(source) only inside its scratch-harness observation. No concrete production cold_digests environment instruction was added elsewhere. Require that environment value for the actual temporary-checkout build subprocess, then have the scratch test observe it. Otherwise a leaking production build may use an inherited unrelated PWD as a remap input while the harness is correct.

Pass 1 D1 is closed. Open questions now explicitly identifies all options as historical, answers the operator round and preserves the separate lazy F-241 module. Landing measurements remain implementation evidence. Pass 1 D3 is closed. The native cargo invocation now redirects to a log instead of piping into tee, and explicitly requires reading that command's exit before log observations. The compatibility note in N2 is closed: target-directory scope and historical zero are bounded and are not represented as a new receipt.

Reviewed original findings and adjacent release preflight, cold-build, ownership, operator and verification clauses. The two preflight commands and redistribution refusal remain present. No implementation tests, native builds, wasm builds, size accepts or new measurements ran. Source reasoning from pass 1 is unchanged. No patient data or F-273 plan was opened. No product or plan edits, staging or commits were made. No new operator decision is required.
