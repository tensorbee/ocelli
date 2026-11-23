# F-265 remote worker protocol design review, pass 1

Original draft result: 1 defect, 0 smells, 0 nitpicks. The coordinator repaired D1 during review. The corrected disposition is recorded separately in pass 2.

Reviewed `/private/tmp/F265-remote-worker-protocol-draft.md` against frozen native/worker/page tree `3da57e5ab7e6085cfbbb2d9eff0321cbdfe9cf29`, shared waveform providers and canonical Scope6/AC22/AC23. Original draft SHA-256 reconstructed by removing the coordinator's sole added generation-budget paragraph from the corrected text is `b23cf203e8d00ab342bebf94310702944669f26e9fcbb0c00cbbc20e86d7bbff`. This is a reconstructed identity, not an original pre-edit file-hash receipt.

## D1. Required u32 decode generation lacks a stage exhaustion rule

The proposal makes every decode require a captured u32 generation and retains the existing u32 release qualifier. Actual decode-worker runStage increments generation without a ceiling after native acquisition. At0xffffffff, another successful stage can therefore announce0x100000000, which neither required decode nor release can address. An old source may already have been retired before this is noticed.

Specify the body-stage generation budget check before retiring source/catalogue/port/native ownership or invoking a native export. Refuse at the ceiling without wrapping or acquiring an unaddressable source. Preserve the old source and its valid release generation, allow port-only bootstrap without an increment and require a fresh cohort for a further source after exhaustion. Add a seeded boundary control proving success from0xfffffffe to0xffffffff, further stage zero-export refusal with metadata preserved and successful release at0xffffffff. The coordinator applied this clarification before implementation.

Read-only design and frozen source review. No product/index edits or builds, tests, native/browser/security/performance/measurement/GLM execution or nested agents. Only this report was written.
