# F-273 unsigned DX design review, pass 1

Independent review by Codex verified the proposed admission against the
installed 5.8.2 worker and the native stored-value decoder. The unsigned
delegate retains all sixteen allocated bits in its Float32 view. Descriptor
admission alone can render incorrect pixels. The review cleared the
DX-only design with the corrections below, subject to synthetic and equipped
qualification.

The design specifies the Core GPU StackViewport and a physical WebGL canvas.
It validates the entire owned view before any masking, preserving the view
when a late sample is invalid. The nonzero unused-bit case uses separate
encoded words and independently calculated stored-value expectations.
The component control counts one public affine call. The 2047 and 2048
display values differ under the existing pinned lookup. Additional
refusals cover other modalities, widths and inconsistent High Bit.

The approved input copy preserves the original file census and content,
adds the one manifest-bound public file and verifies aggregate input
identity and DX selection under the existing rule. The CT predicate,
measurement definitions and publication policy stay in force. No equipped
acceptance follows from this design review.
