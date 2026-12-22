# F-130 review, pass 3

**Reviewed**: Staged completion tree `69a4d6fe69694788a86d3aa37eac9f225f914fdf` with the sole working delta in `registration.rs`, SHA-256 `4e52a296c305a7b293daefbc387e626d55615746ffca047eb06e48b064090d59`.
**Author / reviewer**: Codex sprint author and independent Codex registration review agent.
**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

For AC4, the reviewer traced direct `PreparedRegistration::encode` calls
through the renderer generation and liveness check, the `ComputeCtx`
workgroup check, and recording the pass using the original request resources.
The author exercised same-device retry and foreign-device refusal on Metal.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| Staged diff and worker file SHA-256 | Working delta over `69a4d6fe` | Executed by reviewer | Only the checked public entry point and its private borrowed pass changed. |
| `bin/ocelli.sh test ocelli-compute --test gpu registration_ -- --ignored --test-threads=1 --nocapture` | The reviewed dispatch revision on Apple M4 Max with Metal | Executed by author | Exit 0. Both fixtures passed, including the distinct-request and cross-device cases. |

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Verified clean

The public encode method checks the device before creating a borrowed pass.
`ComputeCtx` still checks tier, liveness and workgroup limits. Pass bindings,
workgroup count, output ownership and setup allocation match the prior review.

## Limitations and handoff

The reviewer ran static checks. The author ran the focused GPU fixtures.
Final feature and whole-sprint verification use the staged completion tree.
