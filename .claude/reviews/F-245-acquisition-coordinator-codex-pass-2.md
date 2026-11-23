# F-245 coordinator independent confirmation pass2

Disposition: changes required. Counts: 1 carried defect, 0 new defects,
0 smaller issues, 0 nitpicks. No acquisition approval is given by this report.
The conditional idle window is a separate root-controlled acquisition grant.

Root-authored source reviewed: /private/tmp/S48-F245-reviewed-acquire.py,
SHA2561f3cf0fde11b48419440fecf7c5302bc8ec3d0cbfbc7159f9cfc5236f0a58a0f.
Exact prior source: /private/tmp/S48-root-coordination-repair/F245-before.py,
SHA256442bb90135609e6f256ebb11432f5d69c770628aa9c79736bd19587bcfe49bf6.
Reviewed the full delta and adjacent lifecycle/validator branches. Final source
hash was rechecked unchanged before this report. Preserve pass1 witnesses.

## Carried D1, all validation problems still do not invalidate

The repair changed the early instrument guard at447 to
if problems or not instrument_ok. That branch adds an instrument-missing
problem but leaves instrument_ok true when an instrument dictionary exists.
The final guard at499 still checks only not instrument_ok. The missing-host
problem is added after the modified guard in any event.

Own pure controls reproduce the original failure at this new hash:

- Wrong tool plus exact valid instrument and five measured release figures
  returns two problems, including a spurious instrument-missing diagnostic,
  then comparison_clean and final0.
- Missing host_class_key with otherwise valid record returns that problem,
  comparison_clean and final0.
- Valid record returns no problems and final0 as a positive control.

The intended final guard must invalidate any problems as well as a bad
instrument. Restore the early guard to its actual instrument check so it
does not misdiagnose a present instrument. Re-run these exact witnesses
through final classification before using the helper for acquisition.

## Closed original defects and independent evidence

D2 closes. Own pure matrix proves moved+exit0 returns invalid1,
moved+exit1 returns qualified4 and incomparable+exit0 returns qualified4.
This agrees with the actual pinned harness compare branch returning1 on a
moved subject. No benchmark was executed.

D3 closes within the tested lifecycle boundary. Sampler construction, initial
observation and start are now inside the outer try after execution state and
handlers exist. Actual Sampler.drain returns without joining an unstarted
thread. Drain and after-observation are separately guarded. Five wholly
in-memory full-path controls exercised acquire with fake files, fake process
objects, fake signal registration and fake identity providers. They wrote
only into an in-memory dictionary and launched nothing:

- Clean valid result returns0 and records final_exit0.
- Sampler constructor exception returns3 and records the concrete exception.
- Sampler start exception returns1 and records the concrete exception.
- After-sample failure returns3 and records the failed observation.
- Browser-executable drift returns3 and records identity drift.

Each control reached metadata finalization and preserved return/metadata exit
agreement. The constructor failure's cleanup-uncertain classification is an
invalid result, not successful evidence. No real thread failure or child
cleanup was provoked. Existing real owned-group behavior remains historical
pass1/source evidence rather than an independent rerun.

D4 closes. The post-run path now calls check_browser_identity at986, adds
browser_stable to identity_stable and records the actual executable check.
The fake browser-drift control above demonstrates it is consumed by final
classification even when record pins and other identity providers pass.

## Limits

Own review commands returned0 and performed AST/module loading, six pure
validator/classifier cases and five all-fake lifecycle cases. No actual
acquisition, timing/HWM observation, preflight fixture re-hash, real process,
viewer/browser/GPU, build, corpus payload, source/index edit or security suite.
Only this temporary review report was written. Root may repair D1 and request
a bounded confirmation. Product and whole F-245 acceptance remain separate.
