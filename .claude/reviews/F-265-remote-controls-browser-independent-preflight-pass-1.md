# F265 remote interactive browser source preflight, pass 1

Result: **1 defect, 0 smells, 0 nitpicks. Draft requires repair before execution.**

Reviewed `/private/tmp/F265-remote-controls-browser-draft.mjs`, SHA-256 `cff4e6b558d8c9b5bb8019b2cdc07e560d22bc384b1aae84ae2a1d887a6b348c`, against the accepted first-remote-waveform control and frozen controls implementation `99179698f284732fb04a1cb9a51a31c1631daa47`. This is source preflight of an unexecuted outside-repository draft, not browser acceptance.

## D1. Caliper interaction targets a checkbox that does not exist

Draft line 212 calls `controls.getByLabel("Caliper", {exact:true}).check()`. The actual shared toolbar builds `button("Caliper", ...)` with `aria-pressed`, not a checkbox or labelled input. This action cannot enable the real caliper and prevents the subsequent native start-lane proof from executing.

Use the actual button role/name and a normal click. Assert its `aria-pressed` becomes true and wait for the resulting current matched `ecg-view` draw ACK before starting the pointer drag. Keep physical hit testing and existing numeric golds, without force clicking or substituting an internal toggle. Preserve this original draft identity before correcting it.

## Remaining source preflight

The synthetic trace and caliper sources use native Explicit VR Little Endian Part 10 and distinct matching SOP Instance UIDs. The remote caliper source explicitly overrides its series UID to match the synthetic DICOMweb service. Three interleaved signed16 channels, 501 samples and 500Hz have a 3006-byte waveform value. Calibration is native: stored1000 times .002 minus1.5 is .5mV, stored0 minus1.5 is -1.5mV. Endpoint indices0 and500 differ by1s and2mV. End y is in laneIII while the expected result's original channel index0 requires laneI ownership. No page-side sample calibration is substituted.

The default trace's .5mV plateau maps to .6 of its lane. Hiding one of three channels compacts the remaining two into new .6-lane positions. Halving amplitude moves this fixture's plateau to .8h, with zero lines fixed. The distinct .8 result is appropriate for this unshifted trace fixture, rather than the calibrated local fixture that previously required .7. Grid colour reduction and wider-trace blue pixel growth discriminate actual painting. The source retains the accepted first draw trace/off-trace/label discriminator and attached visible canvas check.

Ctrl-wheel delta400 halves the approved zoom factor, so original span501/500 becomes2.004 and a centre anchor changes start to-.501, leaving amplitude1. A 40CSS-pixel right pan subtracts `40*dpr*2.004/deviceWidth` seconds. A20CSS-pixel downward pan sets amplitudeOffset to `-20*dpr`, moving the plateau downward by that device offset. Device extent is checked against the actual canvas DOM rectangle at DPR1 or2. These literals test one coordinate conversion rather than deriving expected values from the page's current view.

The worker wrapper forwards original arguments and transfers, snapshots plain outgoing views and observes real successful draw ACKs. `waitRemoteView` requires the last posted view to match the requested fields and an ACK with its exact request ID and true drawn result. Source lifetime, one decode per source, actual parseCount1, no additional native waveform HTTP requests and no image commands/Settle are asserted. The held local record/view/load/full bitmap and remote wrapper removal checks remain. Nested cleanup covers browser, viewer, upstream and fixture directory. No new tolerance is introduced.

No runtime, tests, builds, browser/native/GLM execution, product/index changes, measurements or nested agents were performed. Physical Source panel reachability and real pointer delivery remain actual-run obligations. This preflight does not claim resize AC28, adapter instrumentation or whole-feature acceptance.
