# F-261 acceptance observations

The reconciled source tree `8a926f879fd89e3afae4bab68b7a73d9074c12f4`
passed all 30 floor gates and verified all 145 approved Mac corpus
files. Independent
[pass 3](../reviews/F-261-independent-pass-3.md) cleared the source
composition and documentation follow-up. Passes 4 and 5 independently cleared the toolbar layout and the
Tier B test assertion. The final worker tree `93a1df2bc9ca7e83f3e643d30d2c51508b46545b` passed
all 30 floor gates and verified all 145 corpus files. Integration
`762772f93ffee2417f0d9b9b0a008e4da4235b00` has the same tree.

| Row | Observed result |
| --- | --- |
| AC1 | The native midpoint fixture produced 50 at the patient position (10, 20, 31.5) with 0.5, 2 and 3 mm spacing. |
| AC2 | At spatial position 0.25 the opposite fixture corner produced 36 at (10.5, 22, 30.75). |
| AC3 | The missing upper neighbour yielded an absent midpoint, and the complete-only worker draw refused before publishing. |
| AC4 | Both spatial endpoints drew. Negative, past-end and nonfinite indices returned the named refusal. |
| AC5 | With display order z20, z0, z10, the ordinary first image showed z20. Spatial position 0.5 blended z0 and z10 and published z5 with its patient origin. |
| AC6 | The nonuniform 5 and 15 mm patient-position gaps refused despite a declared spacing of 10 mm. |
| AC7 | Stack interpolation kept its independent control. Fractional ownership refused named-plane, slab and cursor-target movement. Earlier combined physical SEG checks witnessed both same-cell refusals and allowed a peer. |
| AC8 | Four wheel inputs before one animation frame produced one fractional position request. The spatial range and resulting half-step were checked. |
| AC9 | At the midpoint of stored samples 100 and 103, the physical canvas read byte 191 and the probe returned 101.5. The separate nonidentity modality control exercised both presentation paths. |
| AC10 | Earlier physical runs verified held pixels through refusal, resize, windowing, recovery and a stale source reply. Tier C late resize and Tier B late Window refusal retained the accepted publication or withdrew its authority before exact retry. The exact WebGPU recovery and same-source WebGL2 remote resize runs returned zero. |
| AC11 | Standalone physical cases observed WebGPU and WebGL2, plus forced tier C CPU presentation. The prior `c831d9d4` composition passed SEG on A, B and C and linked fusion, peer Window and fractional cursor on A and B. The final scoped A, B and C MPR and SEG controls and A/B fusion returned zero. |
| AC12 | The approved quiet-host pair recorded five fresh pages and 60 accepted requests per mode on every tier. The viewer, volume worker, glue, WASM and the 128 by 256 by 256 synthetic CT were identical across selected arms. The registered timing procedure supplies no elapsed-time pass threshold. See below. |
| AC13 | README, More and Use document the control, supported tiers and the workflow for returning to an ordinary plane before applying a segmentation overlay. Independent pass 3 cleared that wording against the observed same-cell refusals. |

| Selected release receipt | Tier | Whole median ms | Half-step median ms |
| --- | --- | ---: | ---: |
| `run-A.KzDFWE8W` | A, Apple M4 Max Metal WebGPU | 3.700 | 2.200 |
| `run-B.Sx2fLuuL` | B, Apple M4 Max ANGLE Metal WebGL2 | 3.950 | 2.500 |
| `run-C.BISe9q8B` | C, CPU | 60.350 | 60.450 |

The selected timing operand is standalone stage `a91dbdb6` at
`d547a1eb`. The earlier standalone registered browser gate ran on
`0e32e839`. Only review metadata differs between those two standalone
trees. The selected B-clean receipt supersedes the earlier B diagnostic.
The archive retains process samples and the recorded preflight activity.
The registered full browser gate returned zero on `a512b1cc`.
The later tree changes only the explicit Tier B test assertion and its
review record. The explicit Tier B replay on the final tree returned zero.
The final volume module measured 3,468,660 bytes within its existing
4,583,005-byte cap. The built boundary suite passed 27 cases and the
physical CPU canvas script returned zero.
