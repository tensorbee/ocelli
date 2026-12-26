# F-157 review, pass 3

**Reviewed**: Staged tree `fab00e542b6ee18c6befb8dfa1342c1a7fede196`.
**Author and reviewer**: Codex primary and independent Codex reviewer
`s70_review`.
**Result**: 1 defect, 0 smells, 0 nitpicks.

## Defect

The relay recorded a participant ID against its authenticated member
and subscription, then forwarded presence envelopes that did not match
it. Those envelopes could refer to another participant and would not be
covered by the recorded participant's terminal departure.

## Evidence and limitations

All four pass 2 repairs were verified against the staged code. The
final display browser log passed in Chromium 151.0.7922.34 and the
held-response regression passed in the adapter suite. The remaining
finding was a control-flow inspection of the relay's binding and
forwarding loops. The reviewer did not start a concurrent browser or
inject messages into a running viewer.
