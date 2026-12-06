# F-261 review, pass 1

**Reviewed**: `d547a1ebd0ca9104eda39ca7ca42de7d1e5c9834`
**Author / reviewer**: Codex implementation and independent reviewer qual_review
**Result**: 3 defects, 0 smells, 0 nitpicks

The reviewed tree was `587c403d28ef2ac962cce519645319236d456434`.
The reviewer checked the registered browser, feature and corpus receipts
and recomputed the release identities. The quiet Tier C runner recorded
60 warm steps per mode with medians 59.8 and 60.4 ms respectively.
The approved procedure has no elapsed-time threshold.

## Defects

1. AC10, Tier C resize publication. The generic CPU resize
   changes the cell and clears the physical canvas before the fallible
   retained ImageData and blit calls. It also blits from the shared
   held-plane re-presentation and then blits from the resize handler.
   A refused publication can leave the previous draw authority visible
   after its backing is lost. The standing successful resize case
   does not exercise either late refusal. See
   `crates/ocelli-wasm/src/volume.rs:7531-7589`.

2. AC10, Tier B Window publication. The worker sets the graph VOI
   and the generic WebGL copy can subsequently refuse. The error
   restores the host's prior window but leaves the new VOI staged in
   the graph. A later tick can publish the refused window. A copy
   failure on a peer can also occur after the requested cell's pixels
   change. The prior Window test proves a successful re-presentation
   after a failed resize. A valid changed Window with a late refusal
   needs its own actual publication, peer-draw and retry proof. See
   `crates/ocelli-wasm/src/volume.rs:3358-3383,8132-8169` and
   `crates/ocelli-wasm/src/canvas.rs:476-482`.

3. AC13, feature table. The More row marks Between slices as planned.
   Its feature detail, the product README and Use describe the current
   workflow. The row needs the implemented status and actual usage
   constraints. See `examples/folder-viewer/src/more.html:160`.

## Outstanding observations

The release timing receipt qualifies the observed Tier C run at the
reviewed tree. Physical Tier A and Tier B timing and regression
evidence for late CPU resize and WebGL Window publication are open.
The reviewer read the sources and evidence and did not run a browser
or change the tree.
