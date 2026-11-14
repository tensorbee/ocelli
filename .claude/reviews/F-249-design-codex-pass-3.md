# F-249 design independent final confirmation, Codex pass 3

Reviewed SHA-256: `e1550a82373aa1c66f6a5cd36b46fcc6fa272ee25f01a011e317b7a340844fcb`. Product base: `0f6e455843abd6e35ed82b0da1fd1242adba009a`.
Result: ready, no material blockers. Counts: 0 defects, 0 smells, 2 nonblocking cleanup nitpicks.

All three special pixel tags now always produce byte-count notes on both paths. The intentional small Float/Double Float Pixel Data compatibility change is explicit in Scope and actual AC8. The mandatory OF8/OF68 and OD8/OD72 fixtures distinguish both tags and both sides of the64-byte threshold. Non-pixel OF/OD preserves its ordinary text/bulk rule. Original zero length remains VM0, while a removed originally nonempty value remains VM1. The public PixelValueLengths carrier and plural helpers preserve independent tag lengths.

The trap guard is now inside the active remote branch and checks the matching source generation. AC10 explicitly traps remote A, opens local B successfully, returns to A without a worker post and prevents an old generation from blocking new metadata. Pending requests still resolve locally. The metadata export still refreshes live parse_count into facts offset68 after the walk, so metadata-only reparse remains observable without another decode. The operator section is historical and the deferral list includes AC17's remote half.

Cleanup nitpick1: delete the obsolete When pixel_len is Some scope paragraph and update the retained-bytes ownership cell which still budgets one usize. The actual concrete API is now three Option<usize> fields, so the old shorthand should not survive into the LLD. Also qualify generic binary VM1 wording by the explicit zero-length exception already stated in the new controlling rule.

Cleanup nitpick2: the historical operator paragraph still says Decision owner: the operator, at approval despite its answered historical heading. Change to the answered2026-11-14 decision or omit that obsolete owner timing. The current authorization is already unambiguous from its controlling introduction.

Rechecked all pass2 findings and adjacent source APIs, row semantics, compatibility, trap lifecycle, acceptance, memory and decision paragraphs. Static output-bound arithmetic remains36,541,144 bytes. No new material issue was found in that bounded confirmation. No product tests, browser runs, wasm builds, size accepts or gates were performed. No patient data or F-273 plan was opened. No plan/product edits, staging or commits were made. No operator decision is required.
