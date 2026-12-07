# F-262 independent implementation review, pass 2

**Reviewed source** `78b1e5c29a388c6ee58a9183d61922323c9ed01c`

**Reviewer** Codex f262_clearance, independent of the reviewed changes

**Result** 1 defect, 1 smell, 0 nitpicks

## Defect 1. The hosted CPU profile runs GPU-backed MPR and Priors actors

The hosted registry retains `mpr/default` and `priors/default`.
MPR launches the ordinary GPU actor for the remote Plane, remote preset,
remote fractional plane and local Coronal checks. All four recorded Tier A
in the earlier equipped proof. On the reviewed tree a hosted actor with
that renderer can pass directly, then fail the inventory rule that rejects
A/B evidence in the hosted scope. Priors also launches a GPU-capable actor
for unrelated plane preservation and remote preset replacement. Its named
CPU stack and mixed-peer records do not identify the derived volume
renderer, so the hosted gate can use the GPU without reporting it.
These paths conflict with the approved CPU-only hosted scope.

The isolated correction binds the two invocations to the recorder's
hosted profile. It uses the actual CPU actor, preserves the local preset,
fractional and lifecycle results and leaves the three declared remote GPU
results pending after exercising their actual CPU controls. The normalizer
rejects a hosted MPR packet that claims a GPU or has no addressed CPU
provider. Ordinary equipped MPR and Priors retain their original launch
arguments. With the isolated correction, six MPR receipt tests passed.
The recorder gave the four mixed CPU invocations their expected hosted
bindings and left their ordinary bindings unchanged. Both amended Node
entry points rejected a hosted flag supplied without a named run before
launch. The hosted browser replay was still running on the reviewed
source at the time of this pass.

## Smell 1. Standing verification never runs its negative controls

The viewer gate preflights the declaration and then runs and verifies a
valid browser workload. Its Node and Python rejection controls have no
standing invocation. The root Vitest include list covers only TypeScript
product tests. A future change can admit a missing observed case, a
mislabelled comparison profile or an incoherent planned-to-available
transition while an otherwise valid viewer run remains green. This leaves
the AC2, AC3 and AC8 rejection paths dependent on manual discovery.

The isolated correction calls the browser-free Node tests and the
workflow-command Python tests from the shared wrapper before it opens the
browser. The existing 57 Node files ran 513 tests with zero failures or
skips. The nine Python registry tests passed. Shell syntax and application
of the isolated patch both passed.

## Verified clean within scope

- Complete sprint and release selectors retained the same declared gates.
  They refuse absent or malformed equipped settings before dispatch.
  Standalone named dispatch remains available. Three focused shell
  controls passed.
- The hosted ray case retains the typed CPU refusal and returns before
  launching a GPU actor. Its receipt accepts only the scoped GPU-pending
  result for a hosted binding. The explicit physical ray tests remain
  reachable through the ordinary gate.
- Inventory reconstructs named viewer and scoped observations from the
  ordered, exact raw packets. Focused mutations that replace a normalized
  witness or drop its refusal are rejected.
- In the earlier exact equipped tree, all 60 direct commands were observed
  and all 76 rendered catalogue workflows verified. The four terminal
  native cases were present. The later tree changes the harness and
  documentation and needs its own gate receipt.
- The qualified AC7 reports on the unchanged product and oracle source
  agree across all 133 shared views. The incumbent produced 74 passing and
  59 unmeasured views with no absence. The development role supplied seven
  additional unmeasured views and returned coverage-loss. Both missing
  view and wrong-frame controls returned nonzero in both roles. The
  separately acquired latency report has 1,693 inputs, 27 measured trials
  across three roles and a passing 16-sample host qualification.
- The tested positive inventory and contract branches include source,
  tier, terminal native, generated and approved MPEG-2 fixture
  attribution, missing evidence, stale route, changed reference profile
  and future planned-to-available behavior. Independent focused runs on
  the reviewed tree passed 133 browser-harness JavaScript, 27 oracle
  argument JavaScript, nine registration Python and three selector
  controls. The shared glob also passed as recorded above.

## Handoff

The reviewed tree needs the two corrections and independent review of
their final composition. The local hosted measurement and the exact
equipped browser verification still need qualifying direct receipts on
the resulting tree.
