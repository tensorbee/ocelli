# F-265 design review, pass 2

**Reviewed**: coordinator's numeric-range repair in the shared design
worktree, based on `0f6e455843abd6e35ed82b0da1fd1242adba009a`.
Final plan SHA-256:
`66d88d49a9762038b133d4eb4d593e4e56117f5db1f6ab685fb4b0028cd554ff`.
**Author / reviewer**: Codex coordinator authored the repair. A separate
Codex review agent independently reviewed it and made no plan edits.
**Result**: 0 defects, 0 smells, 0 nitpicks in the reviewed repair. Pass 1
D1 is closed at the design level. Open question 2 remains unresolved.

## Acceptance challenged

AC8 and AC9 now require finite usable timing and finite representable
non-padding samples. Replayed pass 1's finite-input counterexamples and
adjacent negative, in-range and underflow cases. Followed the rule through
the Rust reader, the native record, remote stage-time record and shared JS
record reader. The parser's numeric refusal controls are now explicit, so
Rust validation cannot substitute for exercising that independent entry.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| Read repair, AC8, AC9, AC22 and parser contract | Final plan hash above | Now | 0. Numeric checks, refusal codes and lifecycle observations are specified |
| Independent Python arithmetic with `ctypes.c_float`, `math` and `struct` | Literal synthetic values below | Now | 0. Original failures refuse under the revised predicates and positive controls remain finite |
| SHA-256 before report | Final plan file | Now | 0. Identity above |

The arithmetic replay used stored 32767 and -32768 with sensitivity `1e38`,
correction 1 and baseline 0. Both produce finite f64 values outside finite
f32 range, so the repair refuses `waveform-calibration`. Sensitivity `1e30`
with those same stored values stays finite in f32 and supplies positive
controls. Stored 1 with sensitivity `1e-100` rounds to finite zero, which the
repair explicitly permits. Frequency `1e-320` and two samples give infinite
duration and refuse. Frequency 500 and two samples give 0.004 seconds.
Finite offset summands `1e308 + 1e308` overflow and fail the revised finite
sum requirement.

The shared reader's stated tests inject an Infinity sample, non-finite
header time, overflowing final sample time and zero or non-finite interval
in otherwise valid WFM1 records. A padding NaN and a subsequent valid record
are positive and recovery controls. These are designed tests, not tests
executed during this review.

## Defects

None in the repair.

## Smells

None in the repair.

## Nitpicks

None recorded.

## Verified clean

The writer rejects non-padding numeric failures before narrowing or
publication, keeps padding NaN distinct and names underflow behavior.
`waveform-calibration`, `waveform-frequency` and `waveform-skew` cover the
stated classes of refusal. The shared reader independently validates the
record before creating a drawable signal. AC9 specifies the remote valid
signal, rejected replacement and valid retry sequence, including prior
canvas preservation and staged-handle release. AC22 retains the explicit
reader-refusal cleanup and next-allocation control. The repair does not
change sample type, memory limit or tolerance.

## Limitations and handoff

No waveform implementation, profile, native or wasm test, browser draw or
mutation was executed. This pass reviews the coordinator's changed numeric
policy and its acceptance mapping. It does not recertify every historical
claim in the full draft or establish completed acceptance.

The benchmark subject decision in Open question 2 still requires the
consolidated operator round. The draft remains draft. Implementation must
execute the named local, remote and independent parser controls. F-202 is
still the remote implementation prerequisite. No patient data or F-273 plan
was opened. No staging or commits were performed.
