# F-151 review, pass 2

**Reviewed tree**: `0143531695f98546829b5b13b19894116b360fc9`
**Author / reviewer**: Codex primary and independent Codex reviewer `f151_review`.

## Acceptance challenged

AC2 and AC4, replay agreement between the serialized presentation
declaration and the chain the raster actually executes.

## Evidence

The reviewer traced both paths through the existing presentation transform
provider. Matching MONOCHROME1 default inversion and explicit IDENTITY
produce their expected pixels. The original candidate and the isolated
guard-bypass build both failed the conflicting-polarity fixture. All four
native attestation fixtures passed on the replacement implementation.

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Verified clean

An inconsistent declaration is refused before the raster completes any
output. The check resolves polarity from the same inputs used to rebuild
the snapshot. The frame and the exact serialized state stay together.

## Limitations and handoff

The reviewer inspected pinned source and execution logs and did not build
the candidate. Native and Wasm builds and the feature and sprint profiles
are separate verification steps.
