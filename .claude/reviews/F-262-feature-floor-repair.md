# F-262 feature floor repair review

Independent scope review against the failed staged baseline
`1614798244dc352a37419394bff0db3f09f9c663`, covering the four
floor repairs only. Result is 0 defects, 0 smells and 0 nitpicks in the
reviewed edits. The full floor on that baseline had 26 passes, four
failures and no skips.

- Clippy. The XYB comparator unit fixture still checks the same five
  cases. It inserts the initially absent transfer syntax in the actual
  row object and updates the existing colour, syntax and sample fields.
  Fixture field loss now yields an explicit test failure. The producer
  source before its test module is byte-identical.
- Lint. Browser globals are declared for the in-page More parser. The
  receipt module imports Node's built-in Buffer, previously read as
  Node's global, and its tests use the same structured clone through
  `globalThis`. Payloads, predicates and browser actions are unchanged.
- Guards. Live refusal discovery counted 34 oracle runner sites, seven
  stable builder sites and nine portable Scrubber generator sites. Each
  has one owning catalogue entry and the respective budget agrees.
  The 23 injected oracle faults stay at 23. New controls drive an
  incorrect stable lock before creating output, and wrong MPEG-2 GOP
  and independent frame-marker order. The generated runbook distinguishes
  these direct controls from the positive installed build and real
  synthetic preparation. It does not claim individual fault injection
  of every I/O refusal.
- Native grey cap. The actual baseline failure sampled 17,400,000
  in-flight bytes before the test reached its intended idle charge.
  The revised test first requires a filled reply cap and zero in-flight
  charge and then waits for the fresh cached frame with the same filled
  cap and zero charge. It repeats that condition after 300 ms. The
  original 20 stalled clients, workspace ceiling, two-grey cap, release,
  accepted reply statuses, 15-second reply deadline and final drain
  remain. The server source before its test module is byte-identical.

The direct-zero hosted and equipped browser archives on 1614798 cover
54 and 60 standing commands respectively, with 76 validated workflow rows.
These repairs leave that observed behavior applicable as prior evidence.
The repaired tree still requires its own standard feature verification,
and the final consolidated suite must exercise its exact equipped tree.
The focused native grey-cap run was pending at review time.
