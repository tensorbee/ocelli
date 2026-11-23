# F-241 Part 10 public surface follow-up, pass 1

One defect, zero smells, one nitpick. GLM repair required before Part 10
completion. This follow-up does not revoke the earlier executed CPU and
browser observations.

Codex root reviewed the unchanged public module at accepted CPU tree
`6e7d9351267e240a9e2f65d79d3293614c1b17ff` and browser checkpoint
`9b0e70a820e3895b6cb42ee7acb99d4393c46665`. Native refusal definitions and
the approved Part 10 refusal surface supply the expected contract.

## Findings

### D1, the public refusal catalogue omits Instance20

`packages/core/src/video.ts` exports `VIDEO_ERROR_CODES` with codes 1 to 19
and derives the public `VideoErrorCode` union from that object. The new
native Part 10 path returns the named Instance refusal20, exercised by the
actual browser empty-instance case, but neither the named constant nor its
literal type is represented in that public catalogue.

Add `Instance: 20` without renumbering existing codes. Add a focused public
surface regression that checks the named value and its membership in the
exported error-code type. Retain the actual native refusal controls. A
mocked reply alone does not qualify the new native path.

### N1, the module introduction describes the implemented seam as missing

The introduction of `packages/core/src/video.ts` says the Part 10 worker
entry is missing and the API accepts extracted streams until it exists.
The implemented API now accepts instances. Describe both inputs and keep
the existing single native parser and stream-authority ownership clear.

## Next owner and evidence boundary

GLM owns the repair under a later explicit TypeScript edit grant. Its
current browser-only grant does not permit changing this module. Root will
review the exact repair and rerun focused type, export and video checks
before rebuilding the browser artifacts. No product change, test execution,
measurement, whole-feature approval or integration is claimed here.
