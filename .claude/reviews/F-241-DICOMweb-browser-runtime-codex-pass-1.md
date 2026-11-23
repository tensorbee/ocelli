# F-241 DICOMweb library browser runtime, pass 1

**Scope**: isolated candidate functional evidence. No integration or feature acceptance.

Candidate worktree `/private/tmp/ocelli-s48-f241-accepted-review-union`, staged tree
`9965198a7055dbf48255dcd1996fd5e7f8e3bd87`. Actual release video artifacts remain
those of the previously reviewed native implementation. The new delta over
`aa1b99b70b218aabba42d09cfca22aa1bc8d00b6` changes the library browser harness,
the DICOMweb encoder's descriptive comment, npm script registrations and
a dedicated functional Chrome CI job.

Actual Chrome completed all 91 controls with own exit 0. The Core build also
returned 0 and recorded scoped source hashes remained stable. Receipt:
`/private/tmp/F241-root-DW-Chrome-9965/results.json`. Browser output:
`/private/tmp/F241-root-DW-Chrome-9965/browser.log`.

The 16 new controls establish:

- DW1 initial URI and RS, each followed by the opposite replacement. Each
  source shows every one of 60 shuffled physical identities. Native parsing
  and the same worker/module own all preparation and publication.
- DW2 wrong requested identity, zero and two RS parts, and a contradictory
  part transfer syntax. Each returns its exact existing static native cause
  under VideoError20 and preserves metadata, range, presentation and actual RGBA.
- DW4 a real HTTP response held while a local replacement adopts. Honored
  and ignored abort both settle the old operation once at16 and cannot post
  or adopt after their held response is released.
- DW5 an already accepted native A whose actual successful reply is held,
  while newer B remains in HTTP. A adopts its own success. B's injected
  transport failure after real HTTP preserves A and posts no native open.
- DW6 already aborted replacement performs no HTTP or native request.
  Aborting after actual native acceptance does not undo its own success.
- DW7 actual initial ready held during abort, both caller-supplied and
  loader-owned workers. Startup listeners and owned handlers clear, no HTTP
  or native open occurs, and cleanup posts its existing release message.
  Only the loader-owned worker terminates. Releasing the supplied worker's
  original late ready cannot start another fetch or native open.

- DW8 actual same-module kind2 owned acceptance, malformed envelope version20
  and foreign bulk ticket13. The foreign call preserves the replacement slot.
  A direct native installation bypasses worker adoption deliberately, then a
  public query carries its old epoch past the worker gate into actual native
  validation and refuses16. Normal remote open adopts a fresh source and
  recovers the physically decoded frame5. One native initializer remains.

The registered npm library command passed the complete91 selection. The
functional Folder and colour entry points also have explicit npm registrations.
The CPU entry point passes, and the workflow YAML and embedded fixture/audit
Python parse. The dedicated CI job creates only the small synthetic eight-case
inputs, audits actual native extraction and uses real Chrome. Hosted CI has
not run. The library fixture output now uses an explicit configurable path or
node's temporary directory, rather than a machine-specific absolute path.

## Harness corrections and retained failures

The initial multipart fixture omitted Content-Location and Content-Length.
The positive RS controls correctly refused malformed framing. The fixture was
corrected without changing the native parser. Original failure:
`/private/tmp/F241-root-DW-Chrome-dc3b/results.json`.

The strengthened cause assertions initially omitted the space in the existing
Part 10 refusal prefix. Retained failure:
`/private/tmp/F241-root-DW-Chrome-29bc/results.json`. The assertions now name
the four distinct native causes rather than treating any20 as sufficient.

The initial startup controls exposed the standing test probe replacing callback
identities. Its onmessage getter returned a wrapper and its event subscription
wrapper prevented ordinary removal by the original callback. This interfered
with loader cleanup rather than proving a product defect. The probe now adds
one passive observation listener in the actual Worker constructor and leaves
application callback identity and removal untouched. Both failed diagnostic
runs remain under `/private/tmp/F241-root-DW-Chrome-f4c5` and
`/private/tmp/F241-root-DW-Chrome-a5aa`.

The actual old probe source fails the callback identity assertion with own1.
The corrected source passes identity, null assignment, removed-listener
non-delivery and one observed incoming delivery with own0. These are labelled
CPU controls, not browser observations. Receipt:
`/private/tmp/F241-main-probe-identity-results-actual.json`. The earlier probe
extractor syntax failure is separate and is not semantic mutation evidence.

The first direct kind2 wrapper omitted the existing support/count
instrumentation and failed before its stimuli. That setup failure is retained
at `/private/tmp/F241-root-DW-Chrome-ce2b/results.json`. The corrected wrapper
passed foreign/version controls. Its owned case initially asserted a native
epoch gate on public show, whose gate is worker-local. That incorrect test
expectation is retained at `/private/tmp/F241-root-DW-Chrome-84e8/results.json`.
The final test uses the query's documented native epoch qualification. No
product implementation changed to accommodate either setup correction.

Library outer cleanup now attempts both browser and server closure even if
one rejects, retaining a named failure. Startup constructor restoration cannot
skip its row cleanup. Actual old cleanup source fails the skipped-server
assertion with own1, corrected source passes with own0. Receipt:
`/private/tmp/F241-library-cleanup-results.json`.

## Remaining acceptance

Independent final source review of this delta is pending. DW2's wider malformed
attribute/context matrix and DW3 bounded capture retain their existing distinct
CPU/native evidence. The new browser observations do not silently expand those claims. Safari, deferred
measurements, reference disposition, benchmark repairs and final feature review
remain open. No measured figure, scored oracle row or feature completion was
recorded by this run.
