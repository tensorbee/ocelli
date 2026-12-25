# F-154 review, pass 1

**Reviewed tree**: `83a567320ecf3b032a36e8f2c367f6a471070cdd`
**Author / reviewer**: Codex primary and independent Codex reviewer `s70_review`.

**Result.** Four defects, zero smells, zero nitpicks.

- A linked series change forced the recipient's independent camera into Fit.
- A received record could change the replica before its source was admitted.
- A popup could move during the lazy load after its saved bounds were checked.
- The test stopped counting outbound updates before the receiver painted,
  leaving an echo unobserved.

The next candidate needs same-room camera, source refusal, moved restore,
and post-paint message evidence from the actual linked window route.
