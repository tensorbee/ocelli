# F-279 design review, Codex pass 1

**Reviewed**: design round 3 in `/private/tmp/ocelli-s48-design`, plan SHA-256
`b404915695492e4badf65c358861ac1eb0c8ec754dd03145c6e9e632f2a5672c`.
Product source HEAD is `0f6e455843abd6e35ed82b0da1fd1242adba009a` in both
that worktree and the canonical worktree. The plan is untracked there.
**Author / reviewer**: GLM authored the revision under Claude's rulings.
Codex independently reviewed it and authored no part of the plan.
**Result**: 2 defects, 1 smell, 1 nitpick. Keep draft pending repair.

## Acceptance challenged

AC9 was challenged through an unchanged consumer, the actual wasm boundary
suite, and through a large metadata extent paired with an empty allocation.
The ordinary 2 by 2 rows do not discriminate overflow-safe arithmetic from
wrapping arithmetic. The boundary suite also tests address reuse and memory
growth using buffers that the new admission policy intentionally refuses.
Those controls need agreeing dimensions while retaining their lifetime tests.

AC2's independently recomputed RGB values were compared with the actual
installed cornerstone functions, rather than a rewritten oracle. AC4's
constructor check order, sample count and returned-buffer design were traced
through the existing types. AC1's copy branch and AC3/AC6's shared-provider
choices were checked against source.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `shasum -a 256` of plan, `git rev-parse HEAD` in both worktrees | Identities above | Executed now | 0, identities recorded |
| `rg` and `sed` over `session.rs`, `boundary.wasm.test.ts`, `bulk.ts` and canonical `verify.md` | HEAD above, literal synthetic test buffers | Executed now | 0, malformed success fixtures and missing explicit target checks confirmed |
| Python integer calculation of `2147483648 ** 2`, times 4 and 12, masked to 64 bits | Independently selected extent, no image data | Executed now | 0, pixel count 4611686018427387904, both byte counts wrap to zero |
| Node import and execution of installed `getLuminanceFromRegion` and `calculateMinMaxMean` | Pinned cornerstone 5.8.2, plan's twelve RGB bytes and corresponding RGBA bytes | Executed now | 0, CPU extremes 18.596 and 117.64999999999999, GPU final sample NaN and all returned statistics NaN |
| Node independent LINEAR evaluation of six channels | Centre 68.123, width 99.054, HLD 18.2 formula | Executed now | 0, bytes `[0,4,30,255,212,82]` |
| GLM self-review notes 4 to 6 and original round 3 brief | Existing scratch files | Read now, prior receipts only | No test execution inferred from their assertions |

No product test or implementation mutation was run in this design review.
The arithmetic probe establishes a defect in the prescribed algorithm, not
an observed failure of code that has not yet been written.

## Defects

### D1, committed shape arithmetic can overflow before refusal

**Where**: plan Approach item 8, lines 849 to 852, and AC9 at line 796.

**What**: item 8 instructs comparison with four or twelve times the extent's
pixel count, computed in `u64`, without a checked multiplication. The extent
fields are unrestricted `u32` values in `FrameMeta`. With both dimensions
2147483648, the pixel product fits `u64`, but multiplying by four or twelve
does not. Both wrap to zero in release arithmetic. The session permits a
zero-byte bulk allocation. A literal implementation can therefore accept an
empty frame for that enormous nonzero extent. Debug arithmetic can panic
instead of returning `SessionError::Shape`.

**Why it is wrong**: the plan promises a named refusal before state staging.
HLD 27's checked arithmetic and the project's no-panic public-path contract
require the refusal to precede overflowing arithmetic. Widening the two
factors to `u64` does not establish the range of the subsequent products.

**Scope and regression**: every commit route reaching `commit_current_frame`,
including exported wasm calls. Require checked byte products, or compare an
exactly divisible sample count using overflow-safe operations. Add a
zero-byte allocation with both dimensions 2147483648, asserting Shape and
preserved prior state, on native and built wasm. Include a normal valid retry.
No large allocation is needed to exercise the refusal.

### D2, new admission policy omits affected native and built wasm controls

**Where**: AC9, Approach item 8, Dependencies write set and Verification.

**What**: the new check changes exported commit behavior, but the plan names
only a native fresh-session test. Existing tests intentionally commit shapes
that become invalid. For example:

- `session.rs:1663` expects four bytes for a 2 by 4 extent to commit.
- `boundary.wasm.test.ts:438` expects eight bytes for 1 by 1 to commit.
- The same file at 443 and 450 uses zero bytes for 1 by 1 to establish
  allocation-address reuse with distinct tickets.
- Its memory-growth `writeFrame` uses the ordinary 1 by 1 `META` with a
  much larger buffer, and line 482 commits 64 MiB for 1 by 1.

Each is rejected by the proposed policy. The plan disposes of the analogous
DecodedFrame fixtures, but not these tests. The boundary file is absent from
its write set and `vitest.boundary.config.ts` is absent from verification.
Canonical `/verify`, Explicit target checks, requires the actual wasm suite
for changed session exports or tickets. A changed success/refusal contract
of those exports needs that check even though the signature is unchanged.

**Scope and regression**: add dispositions for every affected success fixture.
Use agreeing dimensions for allocation, ticket, address reuse and memory-growth
controls so their original assertions remain meaningful. Preserve explicit
zero-byte allocation coverage independently from whether a nonzero extent can
commit it. Add built wasm Shape refusal and valid-retry cases through the real
exports and public bulk adapter. Name the required `wasm-pack build ...
--out-dir target/boundary-wasm` and `npx vitest run --config
vitest.boundary.config.ts` commands from `/verify`. An ordinary native test
or release size build does not execute those controls.

## Smells

### S1, refusal preservation is asserted only before any frame exists

AC9 promises unchanged committed state and the Ownership table promises a
valid retry, but its observations only assert empty `stored_samples` and
`last_meta == None` in a fresh session. An implementation that clears the
last usable frame before returning Shape passes these assertions. Add a
valid commit and draw, malformed commit, then valid retry. Check the prior
samples, metadata, generation, visible output, cache counters and bulk-slot
release after refusal. Include a selected cached commit so returning before
cache admission is established through that consumer too. This is the
workflow's required refusal/recovery composition control, not a new policy.

## Nitpicks

N1, the cache-test line citations are stale despite the header's claim of
re-execution. `frame_bytes_is_the_allocated_buffer` starts at line 86 and
its malformed construction is line 92. `displaced_and_refused_are_not_evicted`
starts at 237 and its 251-byte construction is at 265. The named tests and
proposed repairs are identifiable and correct. Prefer their names over the
incorrect ranges at plan lines 869 onward.

## Verified clean

The round 3 requested repairs are represented. The colour region values and
LINEAR bytes check out. The CPU/GPU stride distinction is real on the pinned
functions and the plan names its limits. The ICC input-domain difference is
stated rather than claimed as parity. The new ICC accessor preserves element
presence separately from a usable byte payload. The palette depths reuse the
same already-computed values. The DecodedFrame refusal returns the owned
buffer and the description, length and plane ordering is explicit. The
three malformed DecodedFrame fixtures have meaningful dispositions. The
F-274 then F-279 then F-280 sequence is stated, and F-248/F-263 follow F-279.

## Limitations and handoff

This is a design review. No browser acceptance, oracle corpus run, GPU
measurement or built wasm test was performed. No patient data was opened.
`F-273-design.md` was not opened or searched. The actual cornerstone functions
were run on synthetic arrays, not a full Cornerstone viewport.

The plan's Open questions section says none, while the sprint handoff still
asks the operator to confirm the colour-region scope change. The coordinator
must reconcile that decision record before approval rather than treating
GLM's draft as operator authorization. D1, D2 and S1 have concrete repairs and
need no new product decision. The next owner is GLM for revision, followed by
an independent review of the changed material. No staging or commits were
performed.
