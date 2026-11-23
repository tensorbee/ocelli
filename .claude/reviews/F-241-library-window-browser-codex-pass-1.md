# F-241 first library window browser controls, pass 1

Four defects, zero smells, one nitpick at fulltree
`5f431a4f35d72a67567a2416eaf73c5ba14bf9a3`.
Independent report: `/private/tmp/S48-F241-LW1-browser-review.md`.
Root replay passed all55 controls with unchanged source/artifact pins. Results:
`/private/tmp/S48-F241-root-LW1-browser-5f431a4f/results.json`.
These are evidence gaps, with no demonstrated production defect.

- D1: enforce qualified hash and fixed64-square extent on every selected
  pixel read, including post-window/invert/reset and failed/retry reads.
  Prove a wrong expected hash fails that binding assertion.
- D2: retain and assert the accepted native metadata colour declaration or
  exact fixture fallback. UID, BitsStored and geometry alone do not qualify
  partial601. Use existing native metadata, no new getter or ffprobe substitute.
- D3: expose and assert the existing wrapper plantedRan/patchedCalls facts
  before and after the real pre-write throw. The native normalized error
  sentence is not proof that the exact injected branch ran.
- D4: compare each original choice reply's own named ring records against
  its public delivery exactly once, preserving the prior history. Nonempty
  history may come entirely from the seed show and cannot prove this.
- N1: correct the receipt's claim that all existing generated routes are
  literally byte-identical. The shared snapshot diagnostic gained fields.

Preserve the useful real batching, native false/true/throw, exact pixel and
same-index retry controls. No product, tolerance, budget or module changes
are authorized by these findings. LW6 and later controls remain subsequent
work. No feature acceptance, canonical integration, ledger, commit or push.
