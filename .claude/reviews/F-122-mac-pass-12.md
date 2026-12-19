# F-122 review, pass 12

**Reviewed**: staged tree `0145bf48f1a699587a4496afd64553ef769f111d`.
**Author / reviewer**: Mac coordinator and volume lane / independent Mac graph reviewer for graph changes. The coordinator reviewed the lane's geometry fixture and the lint-only test edits.
**Result**: 0 defects, 0 smells, 0 nitpicks

Empty and peer-only speculative releases leave retirement untouched.
Closing the last owner releases the shared key. The no-bound settle
return excludes retained speculative keys. Only ray rows reserve
speculation scratch. A late presentation refusal clears the refused
row's candidate lookahead before its prior binding is restored.

On the equipped Mac the new two-row GPU test passed. The requesting row
released its exclusive key and retained the peer's shared key until the
peer released it. The seven LOD tests passed, including the PS3.3
C.7.6.2.1.1 oblique fixture in both depth directions. The original
formula returned 45.254833995939045 mm for the 64 mm X expectation.
Cache Clippy and all 28 residency tests also passed.
