# F-265 independent readout controls preflight

**0 defects, 0 smaller issues, 0 nitpicks** against the canonical numeric readout API and object caliper API. Source `/private/tmp/F265-root-readout-controls/diagnostic.test.ts`, SHA256 `ebf1e3253e16f83669839ce4800062b12962bdbc7c7f243ce42c623089858090`. The thirteen controls are prepared and unexecuted, as status.json states. No execution by this reviewer.

The readWaveformPoint calls correctly pass numeric x/y/width/height, matching canonical Scope3. Current candidate2f242 instead takes an object and requires API repair first. Keep these calls and golds unchanged. Any pre-repair all-null results would be call-contract failures rather than thirteen independent numeric REDs. Root confirmed no object readout API was authorized.

The half-pixel gold is independently correct:367.5*0.855/600=0.5236875 seconds, relative to0.025 offset gives249.34375 samples, round249. Its sample time is0.025+249/500=0.523 and planted value-1.5. An unwanted+0.5 pixel gives x368 and249.7, round250/value0.5, so it distinguishes the precise wrong implementation. The ordinary x368 control independently rejects floor and ignored offset.

Visibility, half-open internal boundary, original header index, empty/no-lane and padding recovery controls use distinct values and actual different-unit lanes. UNCALIBRATED remains raw7 with empty unit despite a uV code. Caliper x0/500 over501px and1.002s selects samples0/500, value0.5/-1.5, delta1s/2mV while pressure100/125 provides a distinct wrong-owner result. Reversal and finite outside ending y preserve the start owner. Padding is tested independently at both endpoints via the two-case table.

The unclamped-x control is valid: zoomed start0.2/span0.2 at x-width maps to time0/index0, while x2width maps to time0.6/index300. Its own channel samples0.5/-1.5 yield delta0.6s and2mV. Clamping x to the canvas would instead select100/200 and fail. Common2^53 start/offset at fs1 selects sample1/value9 with index delta1s and value delta5, independent of absolute timestamp collapse. These controls do not use a production helper to manufacture expected values.

These are typed helper input fixtures, not native DICOM calibration/parser or rendering/browser evidence. They require no samples copy or arbitrary threshold change. Run only after the source uses the approved numeric signature, or label any deliberate pre-repair contract check explicitly. Full feature acceptance remains separate.
