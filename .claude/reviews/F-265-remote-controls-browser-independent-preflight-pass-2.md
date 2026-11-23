# F265 remote interactive browser source preflight, pass 2

Result: **0 defects, 0 smells, 0 nitpicks. Pass 1 D1 closed.**

Reviewed corrected outside-repository draft `/private/tmp/F265-remote-controls-browser-draft.mjs`, SHA-256 `1aff7175372f39a92c5f39e4c736314df262939df2fa3e39755283cd33d1a5d8`, against preserved original `/private/tmp/F265-remote-controls-browser-preflight-pass1.mjs`, SHA-256 `cff4e6b558d8c9b5bb8019b2cdc07e560d22bc384b1aae84ae2a1d887a6b348c`.

The only functional change replaces the nonexistent checkbox action with the actual Caliper button role/name and a normal click, then asserts `aria-pressed` true. Before toggling it captures the observed draw ACK count. Before the actual pointer drag it requires a later ACK, matched by the latest outgoing ecg-view request ID, with true success/drawn and the second source's default1.002-second view. The real toolbar handler queues a view on toggle, so this is a valid new-operation readiness condition. It does not force input, mutate internal caliper state or reuse an unmatched old draw reply.

All prior fixture values, physical painting assertions, DPR mappings, wheel/pan golds, native1s/2mV start-lane result and held-local restoration checks remain unchanged. No further material source issue found. The original pass 1 report and draft retain the initial defect history.

Source preflight only. No tests, builds, browser/native/GLM execution, product/index changes, measurements or nested agents. Approval permits the matched actual browser run, not a claim that it already passed. AC28 resize remains open.
