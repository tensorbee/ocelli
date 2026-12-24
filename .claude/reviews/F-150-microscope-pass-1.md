# F-150 review, pass 1

**Reviewed tree**: `46e728653562e9bd7c1c3a5e5573dc329e43bbe2`
**Author / reviewer**: Codex primary and independent Codex reviewer `f150_review`.

## Acceptance challenged

AC1 and AC2, whether a change to the actual compiled stack pipeline
changes the ID recorded by the native candidate.

## Defects

1. The graph reconstructs its descriptor when reporting the ID. The
   compiler can therefore diverge from the reporter at its stack call
   site while both the fingerprint helper and native test remain green.
   Derive the ID from the actual compile inputs and keep it with the
   compiled graph across creation and recovery.

## Smells

None.

## Nitpicks

There is an extra blank line before the audit heading in the LLD.

## Evidence and limitations

The independent review traced the compiler inputs and the candidate
record. The CPU identity contract and explicit GPU nearest setting
were intact. It did not run the browser or GPU. Exercise a
production-only descriptor mutation that preserves fixture pixels.
