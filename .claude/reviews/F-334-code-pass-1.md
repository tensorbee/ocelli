# F-334 review, pass 1

**Reviewed**: `65930f74` and the first working version of
`tools/oracle/examples/diagnose_stack.rs` and its Cargo registration.
**Author / reviewer**: Codex integrator and independent Codex reviewer
`s70_review`.
**Result**: 4 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

AC1 and AC2. Follow the declared reference rows and both producer inventories
into diagnostic output. A pair of producers agreeing on an incorrect
exclusion must not establish coverage.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| Read-only source and test inspection | First working version, synthetic RGBA and disposition fixture | Reviewed in this pass | Four defects below |

## Defects

### D1, workspace lint failures

The enabled example tests used unwraps and unchecked access. The workspace
lint policy applies to the example and tests.

### D2, exclusions trusted producer agreement

Both disposition lists could agree on excluding a selected reference stack
row. Independently apply the reference's stack selection and refusal rules.

### D3, reference frame bytes went unchecked

Structural loading alone did not verify the full reference's frame bytes.
A changed byte could pass through to an otherwise valid diagnostic.

### D4, missing disk-backed contract test

The private inventory test could not catch wiring that skipped the
inventory or admitted a wrong native tier. Exercise a complete bundle
through the diagnostic entry point.

## Verified clean

The reviewer found the RGBA region partition and aggregate output
consistent with the design. This pass did not execute a browser or GPU.
