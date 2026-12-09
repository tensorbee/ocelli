# F-300 slices E and F, review pass 4

Reviewer: independent agent, not the author.

Tree reviewed: staged `628ad24b48eb8668f580be33992a9b2ec917016f`, read as a
delta against pass 3's tree 9a46c0de. Mutations ran in a private worktree
under the scratchpad, since removed. The canonical index was not touched.

**Count: 0 defects, 0 smells, 1 nitpick.**

## Scope of the delta

`git diff 9a46c0de 628ad24b` touches three files and nothing else.

- **`stack-decode.worker.ts`:**
  - `refusalKind`, which answers `release`, `stage` and `decode` refusals with their own kinds.
  - The release pre-check in `dispatch`.
  - The header lines.
- **`stack-workers.ts`:** `refusedPending` without the id fallback, and the doc comments.
- **`stack-workers.test.ts`:** the keyed C1 test, the id-only test and the Q1 test.

## Pass 3 S1 is resolved

| Mutation | Result |
|---|---|
| M1, the id fallback restored in `refusedPending` | red, the id-only test |
| M2, `refusalKind` answering `refused` for every kind | green |
| M3, the release pre-check removed | red, Q1: the stray release aborts the pending fetch again |

M2 stays green because the fallback is gone. With no fallback, a `release-refused` and a plain `refused` with only an id settle nothing either way. The kind split is defence in depth, which is the nitpick below.

The core suite passes 1,417 tests with exit 0.

## Every decode reply kind and its reader

The pool's listener (`stack-workers.ts:378-401`) reads `fetched`, `refused` and `trap`. The other kinds are `staged`, `decoded`, `released`, `release-refused`, `stage-refused` and `decode-refused`. Each answers a message that no pool function sends at this tree (`stage`, `decode`, `release`), and nothing else in `packages` or `examples` imports the worker.

The two kinds the pool reads by key still settle what they should:
- A fetch the worker refuses still carries its numeric `portId` and `generation`, so it settles.
- A `refused` with no key comes only from `start`, `connect` or `disconnect`, which have no promise to settle.

No real fetch refusal is missed.

## The malformed-release check

The pre-check repeats `onRelease`'s own rules exactly: keys `kind` and `id` plus an optional `portId`, `id` a u32, and `portId` a u32 when present. So it refuses nothing `onRelease` would accept. An explicit `portId: undefined` is untagged in both places. The AC23 tagged and untagged release tests stay green.

## Nitpick

- **N1**: no test pins the new reply kinds, since M2 stays green. The Q1 test asserts `{ id: 5, code: "UnknownOption" }` but not `kind: "release-refused"`. `listen` also does not say that `staged`, `decoded`, `released` and the three `*-refused` kinds are deliberately ignored, and F-302's `releaseBodies()` will need a reader for `released` and `release-refused`. Add `kind` to Q1's assertion and one comment line in `listen`.

Not exercised: browser rows, wasm builds, gates.
