# F-241 consumer identity amendment review, pass 1

**Author**: root Codex coordinator, author of the consumer identity
clarification appended on 2026-11-15. **Reviewer**: separate Codex agent
`/root/review_f241_identity`, independent of the amendment author and the
GLM implementation author.

**Result**: 0 defects, 0 smells, 0 nitpicks in the bounded design
clarification. Approved for implementation. This is design-only approval.
It does not approve the implementation checkpoint, clear pass 11 findings,
supply runtime acceptance or complete F-241.

## Reviewed identity and scope

Read the complete 1,050-line candidate plan at
`/private/tmp/ocelli-s48-f241/.claude/plans/F-241-design.md`, SHA-256
`91c7daa655f07d8cf23e168aacbb086b13af926574263adb13160c87d19f4d7a`.
The assessed amendment is the final section, "Coordinator consumer identity
clarification, 2026-11-15", lines 1012 to 1050. Earlier sections were read
to check compatibility with the accepted latest-intent, retained-image,
copy-lifetime and provider contracts.

Read the complete canonical
`.claude/reviews/F-241-consumer-codex-pass-11.md`, SHA-256
`0294d001ca27934b1b06d191a65373c89e74b508d4f26ede8484ef68874c1923`.
Read AGENTS.md, CLAUDE.md and the complete `.claude/WORKFLOW.md` before
writing this report.

Inspected the existing candidate worker and provider boundary directly:

| Source under `/private/tmp/ocelli-s48-f241` | SHA-256 |
|-------------------------------------------------|--------|
| `packages/core/src/video.ts` | `66dbff7ba8419b5a45789d9cf79fd08952af33b79f95191ca2e635dc15820403` |
| `packages/core/src/video.worker.ts` | `d47d8d5a3323473ca8a9e8b8a9b26cc8f0f7321301f85fe48e364b38d1940596` |
| `crates/ocelli-wasm/src/video/video_glue.rs` | `b7745c549a5744145c8cb66b1a76797078a90b509d2be6d680c2e9415e7cdea4` |

The assessment concerns the amendment's lifecycle identity and duplicate
policy, not the whole feature or a broad provider refactor. No product,
plan, index or sprint record was edited. Only this report was written.

## Independent reasoning

The amendment distinguishes two necessary facts. Current open intent
controls whether a candidate may install after asynchronous configuration.
Accepted epoch identifies the source actually installed. A newer refused
attempt therefore prevents an older pending candidate from installing,
while allowing the accepted source's callbacks and displayed image to
remain valid. This is compatible with the prior failed-open-retains-source
contract. Merely filtering shell responses would leave the provider able
to replace the source, so the explicit provider installation guard matters.

Successful replacement retires the old playback and index-dependent state
and clears the replacement's shown-index claim. The prior bitmap may remain
visible, but cannot satisfy a same-index request for the new source. The
required different-image, same-index control distinguishes actual new
presentation from a metadata-only replacement.

The existing Rust provider resets generation to zero on open. Its output
and error callbacks currently reach the live singleton. Its copy task
captures the numeric generation but obtains the live stack epoch only when
landing. The amendment correctly requires callbacks to carry their source
epoch and the copy to capture it before awaiting. Consider A generation 1
held in copyTo, B installed, then B generation 1 showing the same index.
Matching only index and generation can land A's bytes into B. Comparing the
captured source epoch as well rejects that alias. Obsolete output still
closes under the existing lifetime rule. The same identity scope must cover
wait settlement and error callbacks, so an old error cannot refuse B's
waits. These are explicit requirements, not an inference that closing a
decoder cancels already spawned copy tasks.

The duplicate rule resolves the second lifecycle combination: A shows
index 0, index 3 is pending, then the caller chooses 0 again. The last
choice must retire and settle the pending 3 even when 0 needs no decode.
Requiring this in both the library worker and shared Rust provider prevents
a shell-only repair from leaving the provider fast path vulnerable. The
held-copy control checks both late publication and late frame events.

No material ambiguity was found in these requirements. The amendment
leaves implementation choices for internal token representation while
requiring non-reused accepted epochs and source-qualified generations.
It adds no public option, conversion policy, tolerance or budget. Its
permanent controls target reverse candidate completion, retained source
on refusal, same-index replacement, late copies, late errors and duplicate
supersession. They refine the existing acceptance contract without claiming
that the controls have already passed.

## Evidence and disposition boundary

This review used independent source reading and lifecycle reasoning. No
runtime tests, browser, GPU activity or timing acquisition ran. Pass 11's
Node and Chrome observations are historical evidence attributed to that
reviewer, not rerun observations by this reviewer. The source hashes above
match the relevant unchanged checkpoint files named there.

Pass 11's original 22-path checkpoint remains unapproved with 10 defects,
0 smells and 1 nitpick. In particular, this amendment specifies the D1 and
D2 repair but does not implement it. The present-on-base D10 synchronous
copyTo invocation-throw cleanup defect also remains unfixed. The amended
epoch checks must not be treated as a substitute for that cleanup repair.
GLM remains the implementation owner, and fresh independent review of the
exact repair plus its permanent controls is required before checkpoint
acceptance. Missing whole-feature deliverables retain their existing
owners and dispositions rather than becoming new findings in this narrow
review.

No patient data, corpus/data or F-273 plan was opened. No forbidden source,
commit, push, staging operation or verification receipt was used.
