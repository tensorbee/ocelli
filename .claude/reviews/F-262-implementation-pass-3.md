# F-262 independent implementation review, pass 3

**Reviewed source** `4911647e683ae9e41f4b4a70f515b818ac0cda41`

**Reviewer** Codex s50_union, independent of the reviewed browser harness changes

**Result** 1 defect, 0 smells, 0 nitpicks

## Defect 1. Hosted Coronal can substitute an unqualified GPU publication for the CPU bind

The hosted branch of `normalizeRemoteMpr` in
`mpr-case-receipts.mjs` tests for an absent qualified provider tier on the
local Coronal case. The ordinary Coronal verifier can return no qualified
tier for a valid GPU publication when its addressed provider is missing or
its physical adapter telemetry is incomplete. Both still carry
`publication.gpu: 1`. In an isolated exact-source control, both records
were accepted as unmeasured by the hosted normalizer. The complete GPU
witness was already rejected. The approved CPU scope requires the current
Coronal packet's validated CPU-bind absence branch.

The private repair requires that typed absence and rejects a provider
mixed into it. The regression passed the true CPU bind and preserved its
unmeasured GPU disposition. It rejected the complete GPU result, missing
provider, incomplete adapter telemetry, an extra CPU flag on a GPU
publication and a GPU provider mixed into the CPU absence. On the
reviewed source the new regression exited 1 because a GPU packet without
its provider was accepted. On the private correction all 17 focused
receipt tests passed. The staged browser sources were not changed by
this review.

## Observed scope

- The earlier hosted attempt at `78b1e5c29a38` ran 54 direct commands and
  failed when the inventory encountered the remote MPR GPU result. On
  the reviewed tree the recorder supplies the hosted flag to the MPR and
  Priors defaults, rejects inherited settings for the named invocations
  and binds the started environment in the normalizer. Ordinary
  invocations retain their original renderer flags.
- I independently read the targeted browser logs addressed by
  `F-262-hosted-cpu-route-control.path`. Both child exit files held zero,
  and the product bookends were byte-identical. The MPR log contained
  six ordinary case packets. Five named source and plane cases had the
  addressed Tier C provider. The local Coronal packet had
  `cpuBind: true` and the named WebGPU absence, with no publication or
  provider. The separate lifecycle packet uses exact addressed CPU
  renderer witnesses. The Prior studies log contained all five cases,
  including both mixed-peer actions. The remote stack workers carry the
  CPU controls. The mixed-peer cases retain their narrower scope.
  These were targeted browser commands. The separate recorder-owned
  hosted run was still in progress at review time.
- The three DICOMweb MPR recipes require the addressed CPU provider
  before recording the declared GPU workflows as pending. The local
  fractional and preset recipes retain their Tier C results. Slab
  retains its typed CPU refusal and rejects a mismatched packet scope.
  The hosted ray actor checks Tier C and its refusal before returning.
  Its normalizer requires the named GPU-pending absence and refuses a
  ray witness in hosted mode.
- The shared wrapper runs the browser-free tests before opening a
  browser. All 514 JavaScript tests and nine Python command receipt
  checks passed independently on the reviewed tree. The wrapper passed
  Bash syntax checking. The current full hosted and equipped gate
  results belong to their exact recorder runs.

Targeted log SHA-256 values are
`197aeaf9d02e3a0aa4b692952a7719f60870972b6d4fd30445a7998aca83a251`
for Priors and
`9b8cd83c2c6ab62a9944abc6625ec59c2a9dba8f99b85cd137d6d707155d6c22`
for MPR. The common product bookend SHA-256 is
`dc78fb329a4b420bf824ccd94370fc738d963950da2804243fd571b2f945798f`.
