# F265 browser harness canonical-location independent review

Reviewed immutable tree `a8af54422237fc8fe2f1de924f4f018c8fafb35c` against accepted page repair `0ddbeaf6bcfa2e5e2ac2196662324a1d1fe0eefb`. The only added path is `examples/folder-viewer/tests/browser/waveform.mjs`, SHA-256 `c124f64751a4c760ca07d510a466a7d927eef06f45eab27dda0cdb1a27e56ee1`. Read-only git-object review. No harness/native/browser execution or source/index edits.

Result: **0 defects, 0 smaller issues, 0 nitpicks** for the location bridge.

Literal comparison with the pass-3 reviewed draft SHA-256 `d49ff24314b9328746ca261e57ad6e8f3472b5f4751427d29b64126b9aa8c928` finds exactly two changed lines: importing fileURLToPath from node:url and replacing the private worktree fallback with fileURLToPath(new URL('../../../../', import.meta.url)). All fixture, drawing observation, WeakMap identity access, optional white-trace suppression, assertions and cleanup body bytes are preserved.

From the canonical examples/folder-viewer/tests/browser directory, four parent components resolve to the repository root. new URL resolves this relative to the actual module location, and fileURLToPath correctly converts escaped filesystem characters. Existing pathToFileURL imports remain used for helper imports. The possible trailing separator produces an innocuous repeated path separator before tools/examples, not a changed root. F265_REPO override behavior is unchanged.

ROOT reports the prior d49 negative run failed exactly on three trace=false lane results while label/background stayed true, followed by restored positive own0. This review does not itself execute or independently certify that runtime receipt. ROOT's separately planned canonical positive with F265_REPO unset is the appropriate actual default-resolution proof. Scope remains synthetic local first draw/image return and instrument sensitivity, without claiming deferred ECG controls or full acceptance.
