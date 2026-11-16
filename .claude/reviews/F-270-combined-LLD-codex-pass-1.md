# F-270 combined LLD independent review, pass 1

Reviewer: Codex /root/review_f279. Date: 2026-11-15.

**0 defects, 0 smells, 0 nitpicks.** The combined installed JPEG 2000 section is ready for the bounded documentation publication. No corrections requested. This is not whole-story completion or quiet AC12 acceptance.

## Reviewed identity

- Installed docs/lld/codecs.md SHA-256: `c5d61220ceb06b2387dcccabbbfb7784dd459b68ee531b8d366eed589e471a6d`.
- Exact staged candidate: `6f60ffff606cda083409c4818cda7fd98f83aa71`.
- Actual measured decoder tree: `a9787d5411018fd15e029174aa01444bd9d3be71`.
- Approved plan SHA-256: `d63b1f1a64f2bf1f50a73bd46ebfe9fa482da01d8bcb51cf2759acbe96a6b06e`.
- Final matrix JSON SHA-256: `f4925116e55f9855f4e46986223268430e1a2bfc23fae3ac925d9f518804b401`.
- Current marker reconciliation SHA-256: `342daa1e8897f24139168f79b9798cba17d423795c3b785c82e15cdc3c8cf3d8`.

Own cached comparison to the exact candidate and unstaged tracked comparison both returned 0. Own diff against measured tree a978 confirms that codecs.md is the sole changed path. The separate identity record is corroborating evidence, not a substitute for those comparisons.

## Bounded independent checks

Read the complete installed JPEG 2000 section, its surrounding registry and JPEG-LS transition, the relevant approved amendments and source providers, retained final matrix and current marker reconciliation. The installed reconstruction-through-marker body equals the separately reviewed draft after normalizing its deliberately reparented subsection headings. The draft banner was replaced with accurate noncompletion status. Contributor/date edits and the F-239 historical qualification are the other substantive installation adjustments.

Own read-only Python comparison returned 0 for all 42 comparison rows, all 42 final dispositions/digests and all 42 four-operand hash rows. Every decoded per-channel signed-sum identity agrees. Refusals remain explicit and have no fabricated decoded digest. The 16/26 before and 41/1 final decoded/refused counts, 25 newly decoded cases, three-code matrix maximum and 4095-versus-4096 sample distinction agree with the retained record. These are comparisons of retained evidence, not new decoder execution or independent regeneration of raw pixel operands in this pass.

Own marker comparison/count-conservation check returned 0. The six-fixture marker population is 2671: 2667 changed plus 2 identical successes and 2 further refusals. The ten-fixture marker population is 4857: 4841 changed plus 14 identical successes and 2 further refusals. XOR totals, check-on totals, OpenJPEG splits and 11036 truncation lengths agree with reconciliation. Historical 2669-changed evidence is clearly separate, with no invented causal explanation. Changed/Identical refer to each decoder's own pristine output. Success on damaged input is explicitly not pixel correctness. Raw truncation trace/error retention limits remain disclosed.

Source inspection corroborates the current E-5 pair expansion, per-coefficient interval reconstruction, exact-integer exception, reversible E-8 path, both stored-range clamps, finite/integral/exact-length adapter validation and atomic caller commit. The 31-plane positive-pass support boundary remains distinct from syntax legality and the zero-pass shortcut. Reduced zero domains are distinct from existing empty precincts. The default multi-precinct gap and target-width-safe level-32 handling are explicit. No wording revives the removed marker heuristic or claims complete damage detection.

The older mono corpus numbers still match permanent fixture assertions. The F-239 43-of-18432 one-code observation is now explicitly that prior named-codestream qualification. Neither it nor the new matrix is presented as a universal current decoder bound. The old checkpoint prose was removed rather than left as a contradictory second contract. Other codec families remain outside this publication's changed scope.

No required correction was identified. Quiet AC12, the final feature profile and integration remain open in the installed text and remain coordinator obligations. No tests, codec/build/catalogue execution, corpus data access, timing, GPU/browser, GLM, nested agents, source/index edits or canonical report writes occurred. An exploratory JSON schema read first used an absent key and failed before comparison, then the actual rows schema was used successfully. A zsh unmatched listing glob similarly failed before reading source. Neither setup error is a product failure or acceptance result.
