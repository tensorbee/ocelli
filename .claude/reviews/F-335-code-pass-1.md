# F-335 review, pass 1

**Reviewed**: `8d88281d` and the first working F-335 implementation.
**Author / reviewer**: Codex integrator and independent Codex reviewer
`s69_review`.
**Result**: 2 defects, 1 smell, 1 nitpick.

## Acceptance challenged

AC1 and AC3. A concurrent build or config edit could attach an input claim
to different pixels. Independent CLI invocations need to demonstrate
symmetry at the output boundary.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| Read-only capture and comparator inspection | First working F-335 version and exact capture schema | Reviewed in this pass | Two capture consistency defects and two evidence or documentation findings |

## Defects

### D1, mutable source assets

The runner hashed a shared build directory that a later invocation could
replace during the browser capture. The page, worker or codec bytes served
after that replacement could disagree with the recorded input digest.

### D2, late declaration hashes

The browser received the parsed declarations before rendering. The report
re-read the same paths after rendering. A file edit between those steps
could change the capture's recorded identity.

## Smells

AC3 needed a black-box CLI run in both argument orders, since the standing
Rust regression directly calls the measurement function.

## Nitpicks

The alternate executable guidance needed to specify a new output directory
under an existing parent.

## Verified clean

The comparator rejected matching missing volume data when the recorded
coverage remained intact, and both candidate writers cleared the capture
identity marker.
