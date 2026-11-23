# F-265 readout numeric API repair independent review, pass2

Immutable full tree `405c291dd48def0fc86a32224d3e0c6b5df9b464` over `2f242dbaf7d1acca9e09acd0dca1733de09e58a1`, worktree `/private/tmp/ocelli-s48-f265-glm`. Read-only two-file delta, final source and author repair handoff against canonical Scope3 and prior review. No execution, tests, probes, builds, browser, measurements, security checks or subagents by this reviewer.

**0 defects, 0 smaller issues, 0 nitpicks. D1 closes.** Bounded shared readout/caliper source is clean. Full renderer, producers, serving/public export, remote and actual browser acceptance remain open.

readWaveformPoint now has exactly the approved seven parameters: samples,header,view,numericx,numericy,width,height. It checks the coordinate scalars directly and passes them to the existing lane and relative-index helpers. No object overload, union, compatibility wrapper, additional export or second API was added. The private readonly WaveformPoint type remains only for the approved caliper endpoints. Its implementation body is unchanged, with only clarifying documentation.

Existing author readout call sites are adapted from object coordinates to separate numbers. Their values, units, sample-time expectations, padding outcomes, clamps and lane golds are unchanged. One new regression calls the approved API over a parsed fs1 two-sample4/9 record with span2, width600 and x300, so index1/time1/value9/mV are independently correct. The former object parameter would receive numeric300 and returnnull, making this a direct consumer contract discriminator rather than an arithmetic or tolerance adjustment.

No sample or calibration semantics change in this delta. Original header identity comes from the compacted visible-lane map, half-open y intervals remain, both caliper endpoints stay in the p0 owner even if p1.y crosses or leaves the canvas, and channel-major lookup reads the original buffer without copies. The relative index formula still cancels common offsets before adding normalized x time. Index-difference elapsed time still preserves the2^53 positive delta. Empty/UNCALIBRATED units stay raw with empty unit, and selected padding NaN still returnsnull. Parser, finite default/grid helpers, constants and all earlier boundary controls remain unchanged.

Author records one intended numeric-API RED at the old source followed by63 passing permanent tests, lint and types. Root's thirteen independently reviewed controls were executing against this frozen repaired signature, with direct permanent/lint/types checks next. These are separate author/root receipts, not executions by this reviewer. The thirteen independent controls retain their numeric calls and literal golds. Potential old-signature null results were correctly not credited as thirteen numeric REDs.

Final immutable SHA256 values:

- waveform.ts: `24a7b618ddfac8b980a794eb2d32bc2042ddf3bc7cee6b543390336680bad55c`.
- waveform.test.ts: `32e641539a08a5b14d8f38539094a0d9c366f00cc4168a9607aeca231e8d94d9`.

This closes the source API defect only. No draw, group-fit, page, worker, HTTP producer, matched browser or measured performance result is supplied by the bounded helper/readout review.
