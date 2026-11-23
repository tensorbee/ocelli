# F202 camera toolbar browser workflow preflight pass3

Source-only review of full tree6f2a60eeda6a77b31f27d7fefb85c937c7d9b35e against6b515f1b263272f043d31c307f7e02e1316e6082. Counts:0D/0S/0N. No execution.

The complete immutable delta is two lines in examples/folder-viewer/tests/browser/remote-display.mjs:497 and509. Each invokes the actual Show local button and awaits the actual idle status before fetching sourceA or sourceB. All preceding camera/pixel/decode golds and subsequent quad golds and sameSpawn checks are unchanged.

This fixes a test workflow error without bypassing a product refusal. The page's remoteSyncActions intentionally disables Display while an owner exists. The real remote-local handler calls remoteRelease, which retires owner/pending choice/source state but preserves the paired-worker cohort. Fetching after release is therefore permitted and subsequent sameSpawn still checks genuine cohort reuse. No direct state assignment, forced click, suppressed assertion or new source identity was introduced.

Inspected root receipt /private/tmp/F202-root-camera-toolbar-correct-source-workflow-browser/results.json reports own exit0 on exact6f2, product6b, stable browserSHA9175e29e2be528521356c2cf2ae274513e40aba95731689f1ac76167ec2cb059. This is root execution evidence, not my run. Prior sourceA setup failure remains historical. Bounded workflow delta clean, no whole-story acceptance.
