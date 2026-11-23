# F265 controls/preflight whole-provider union audit

Disposition:0D/0S/0N for literal composition only. Reviewed prepared treef4afe152b7bf9b50ac8255728d8a849fd24ccd61, base6ccd72e8179a80ddaf31e0a425b0b7202f9dd333, controls parent99179698f284732fb04a1cb9a51a31c1631daa47 and shared-preflight parent79d0593ba75970f32e4b8729c7ef5f4647f41e27. The coordinator supplies independent clean implementation reviews of both parents. This audit reviews root's merge, not my original Core implementation.

Independently compared complete immutable tree entries, including modes/blobs and absence of paths, rather than trusting the preparation summary. Of2972 entries,2965 are identical across both parents,3 change only in controls and4 only in Core. No two-sided path exists, no unexpected non-parent entry, no omitted/deleted provider and no changed mode. All seven union blobs exactly equal their relevant accepted parent.

| Path | Parent role | Final blob |
| --- | --- | --- |
| examples/folder-viewer/src/page.html | controls | d483e3df435cda0f7ec17c411fc0175ccae856fc |
| examples/folder-viewer/src/page-remote.test.ts | controls test | 5e1a3c54aca0553c126d4db2045ba242facf6c16 |
| examples/folder-viewer/src/page-waveform.test.ts | controls test | 191374d422646732c1697975d6b362b213add841 |
| packages/core/src/waveform.ts | shared preflight/draw implementation | 4b07fc5c905c9d715a1acf4e4f1deb386bc5fb36 |
| packages/core/src/waveform.test.ts | shared contract tests | b4557e4abafbe3558ffdfcefd9396edbc2aec280 |
| packages/core/src/index.ts | runtime export barrel | a325656d8e62eccb5973a5c3fa37d177aab0edc1 |
| packages/core/src/index.test.ts | literal export inventory test | 87a09457180679394c13b6c1cc2f815e0f7b76e9 |

Read-only git ls-files --stage over the recorded isolated index independently matches every mode/blob/path of frozenf4afe,2972 entries with no unmerged stages. The preparation.json and its counts therefore match both actual tree and prepared index. No write-tree, read-tree, staging, checkout or materialization was performed by this reviewer.

There was no conflict resolution or file picking in this union. Page and caller policy are byte-for-byte controls parent991, including its reviewed2D repair. Core remains byte-for-byte independently reviewed79d. drawWaveform's existing signature remains the consumer entry and internally uses the same extracted preflight. index.ts exposes the additional named shared function, while index.test.ts is an explicit inventory assertion, not runtime routing or a new provider. No worker/native/build scripts/manifest/size/budget/protocol changes are introduced by the merge.

This does not reapprove either implementation or establish their combined runtime behavior. Root's checks over the actual merged source remain required. Native future-extent, bitmap/storage/commit policy, resize protocol and AC28 remain separate and OPEN. No resize implementation or never-blanks acceptance follows from shared preflight.

No runtime/test/build/native/browser/security/performance/memory/GLM acquisition, product/index changes or nested agents. Only this temporary review report was written.
