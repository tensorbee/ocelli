# F-202 decode worker repair independent coordinator review, pass2

Reviewer: Codex root. Author: GLM. Frozen full tree `9aeb82893154d14c12ccfde889563182bd4b0b11` over `a0ed24b6201c79621c8a9aa768728a1fdc135090`. Read all three changed paths and their actual contract consumers. Verdict: 0 defects, 1 smell, 0 nitpicks in the bounded repair. This does not approve feature completion.

The three first-pass defects are repaired: the actual worker lazily imports its glue inside the initializer, decode fixtures use their own exact identity vocabulary with an explicit boundary-field rejection, and the recovery test receives the actual realm and binds its previously missing port. Refusal waits now correlate the requested reply instead of selecting an older same-code message. Successful status/facts generation wording is accurate and no generation is promised on refusal/trap. The original strict field validation remains. The typed worker joins the single enforcement block and keeps both memory-view rules and the original allowance lists.

Root independently executed the new worker plus adjacent bulk/load/retry/video-worker suites:108 tests pass. Scoped ESLint and typecheck also pass, each own exit0 and stable source hashes in `/private/tmp/F202-root-decode-worker-repair-checks/results.json`. GLM's additional full lint result is a separate author observation. No real worker transport or WASM trap execution is established by these mocks. No actual colour-positive producer or page/render integration is inferred.

## S1, optional export lookup adds production complexity for a mocking quirk

`optionalGlueExport` catches every property-read error and converts it to absence solely because Vitest's mock namespace throws on unknown exports. Real ESM namespaces have own named export properties and absent names can be checked without reading them. Two inline `Object.hasOwn(glue, name)` checks followed by the existing function-type check preserve production feature detection and avoid a new helper with a broad silent catch. Keep optional-absence and production-no-probe unit controls. This is a local clarity repair, not a failed real production behavior. Required export and trap guards must stay unchanged.

Independent review and checks are bounded to this recorded tree. The next root-authored cleanup requires a separate reviewer. No profile, merge, external acceptance or security/performance check is claimed.
