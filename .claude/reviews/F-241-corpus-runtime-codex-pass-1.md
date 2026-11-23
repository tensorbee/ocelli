# F-241 full physical corpus, runtime pass 1

**Scope**: physical manifest, decode and native compatibility checks. No
reference comparison, performance acquisition or feature acceptance.

Candidate worktree `/private/tmp/ocelli-s48-f241-accepted-review-union`, staged
tree `9965198a7055dbf48255dcd1996fd5e7f8e3bd87`. The ignored local corpus
combines the 133 existing manifest-backed files with the eight accepted
synthetic video inputs. Tracked files contain no corpus data. The original
manifest rows and their digests are unchanged.

All five commands returned own exit0:

- Coverage includes all19 image syntaxes and the required eight stream
  codec/container cases. It makes no sixteen-profile conformance claim.
- Presence and digest verification reports141 verified, no missing or
  mismatched files.
- The46 recorded image syntax decode digests match. All eight synthetic video
  streams pass actual locked-release native extraction and independent host
  decode audit, with one identified native producer artifact.
- Technical metadata audit agrees over141 manifest rows.
- All nine actual native ignored corpus tests pass, including manifest-wide
  parsing, structural checks and the existing image decoder controls.

The corpus still has no real colour case exercising chroma. The existing
synthetic layer supplies that coverage. The check does not turn that limitation
into real-data evidence.

Receipt `/private/tmp/F241-root-full-physical-corpus-9965/results.json` names
every actual command and exit. Input composition is recorded separately in
`/private/tmp/F241-root-full-corpus-composition.json`. Native audit identities
are in the receipt directory. Logs and receipts are preserved under
`.claude/scratch/S48-durable-handoff-20261116/F241-full-physical-corpus-9965`.

Builds used one job and serialized targets. The tracked working diff remained
empty and the staged tree remained9965 after all commands. These checks are
the functional corpus selection, not a full sprint gate or verification ledger.
Reference comparison, Safari, deferred measurements, benchmark repairs and final
feature review remain separate requirements.
