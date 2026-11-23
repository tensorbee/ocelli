# F-241 Folder worker D2b review pass 2

Result: 0 defects, 0 smaller issues, 0 nitpicks. The test-only bridge preserves the pass 1 production review.

Reviewed immutable tree `f35111fded9828f253b868dff529b49eff2b5be2` against reviewed `af1195397010981bb8df1ba63ae3ab1752d676af`. Literal Git-object byte comparison confirms all four production files are identical. SHA-256 identities:

- `packages/core/src/video-folder.ts`: `b48812a4f5b542e5b0481e6d3885cbf92ee879b8b4fdf8b787f0d44f63eea03a`
- `packages/core/src/video-folder.worker.ts`: `1fba0339f67faa43d542ac2d766927e7a097cae8fcec786b62a0ad560faa4d5b`
- `packages/core/src/video-outcome.ts`: `5b3213806be14ab39cedf9c21801f977c113a557a24dee991348a78986f21cad`
- `packages/core/src/video.worker.ts`: `77b7902f623b647f4daec9251cde1aa1d0a80f7373e337561eb390288f85c3d7`

The only diff is packages/core/src/video-folder.worker.test.ts, nine inserted and three removed lines. The replacement B now has an actually current, awaited show. A stale A callback receives issue42, slot2, sample3 and epoch7, every scalar matching B's wanted tuple. Thus its expected refusal16 can no longer succeed merely because no show is active or an issue differs. It must distinguish A's immutable destination context from B. The same control then invokes B's actual captured callback, requires its upload to succeed, resolves B's native outcome and verifies B's public scalar success. The transport-call count ensures the rejected A callback did not issue HTTP.

Root separately reports two intended semantic negatives: removing only callback context identity makes the A callback incorrectly resolve true, and replacing operation-local show refusal with a shared global16 yields actual16 where the own result requires7. Root also reports exact restoration and all26 new CPU controls green. Those execution claims remain root's evidence rather than executions by this reviewer. No source edits, tests, Cargo, browser/GPU, performance or memory acquisitions occurred for this independent bridge review. Final scoped checks and real matched native/browser composition remain separate acceptance evidence.
