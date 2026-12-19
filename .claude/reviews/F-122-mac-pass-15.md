# F-122 accepted Depth state review, pass 15

**Author / reviewer**: Codex coordinator / independent Codex reviewer.
**Result**: 0 defects, 0 smells, 0 nitpicks.

An older ray response may arrive while the next Depth input is still
queued. Capture the sent camera controls for the accepted snapshot.
During a worker trap, keep the most recently accepted Depth alongside
the worker's camera facts before clearing the stale snapshot.

The refusal regression distinguished a sent value of 0.25 from an unsent
0.75, and the trap regression distinguished accepted Depth from a missing
value. Both failed on the incoming code. The repair passed all 137 page
volume tests and their lint check.
