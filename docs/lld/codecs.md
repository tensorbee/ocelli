# Codec registry

**F-IDs that contributed:** F-023, F-024, F-025, F-026, F-027, F-028, F-030, F-X021, F-217, F-229, F-239, F-243, F-241, F-242, F-270, F-202, F-259
**Last updated:** 2026-12-07

`ocelli-codec` owns decoder capability, registration, and exact Transfer
Syntax UID dispatch. Concrete adapters cover native Implicit and Explicit VR
Little Endian, native Explicit VR Big Endian, RLE Lossless, JPEG Baseline
`.50`, JPEG Extended `.51`, JPEG Lossless `.57`, JPEG Lossless SV1 `.70`,
JPEG 2000 `.90` and `.91`, JPEG-LS `.80` and `.81`, HTJ2K `.201`, `.202`
and `.203`, and the JPEG XL syntaxes `.110`, `.111` and `.112`.
The crate builds for native and `wasm32-unknown-unknown` from the same Rust
implementation.

`bin/ocelli.sh gate native` proves both native and wasm compilation, and the
focused `cargo check -p ocelli-codec --all-targets --target
wasm32-unknown-unknown` isolates the codec half of that proof. This is compile
evidence. Adapter fixtures execute natively. `bin/ocelli.sh wasm` builds
`ocelli-wasm`'s default render module, which does not depend on
`ocelli-codec`. The worker features enable it as an optional dependency, and
no browser runner executes the JPEG adapter in F-024.

## Ownership and extension point

HLD section 21 defines `Decoder` as a `Send + Sync` runtime extension point.
Each decoder declares a static list of exact Transfer Syntax UIDs and decodes
one frame into a caller-provided output slice. The registry stores shared
decoders as `Arc<dyn Decoder>` so one adapter can serve every syntax it owns.

The public `Decoder::decode` contract reflects D-21. Registry lookup and
dispatch add no allocation of their own. Raw plus RLE implementations remain
allocation-free per call. Concrete JPEG, JPEG 2000, JPEG-LS, HTJ2K and JPEG XL
adapters may allocate bounded dependency-owned decoded storage and may copy
encoded input when a safe packet API requires owned bytes. Every adapter
retains caller-owned output and must not modify it before complete success.

Registration is setup work. It may allocate the hash tables and clone `Arc`
handles. Capability lookup and one-frame dispatch borrow existing state and do
not allocate. JPEG decode uses bounded dependency-owned frame storage before
one atomic copy into the caller's buffer. Deviation D-21 records why the safe
dependency APIs cannot meet section 21's no-allocation sentence.

## JPEG 2000 Part 1

F-026 registers separate adapters for `.90` and `.91`. A bounded main-header
inspector owns SIZ geometry, precision and signedness checks, COD transform and
MCT checks, QCD quantization-style and segment-length checks, and terminal EOC
plus necessary DICOM NULL padding. The supported domain is one MONOCHROME1 or
MONOCHROME2 component in an 8-bit or 16-bit signed or unsigned container with
identity rescale, and, since F-239, a three-component colour codestream whose
photometric is RGB, YBR_FULL, YBR_RCT or YBR_ICT in an 8-bit or 16-bit
container. Per DICOM PS3.5 A.4.4, `.90` requires reversible 5/3 and QCD
no-quantization style. `.91` accepts reversible 5/3 or irreversible 9/7 with
any valid Part 1 QCD style. Missing or duplicate QCD, invalid style lengths, a COC coding override, and a
QCC quantization override are refused before decode. Lossless-only `.90` also
refuses a tile-part COD, COC, QCD or QCC.

**F-239's colour decode, deviation D-31.** The vendored `ritk-codecs` decoder
refused `Csiz != 1` and `MCT != 0` outright, so a colour JPEG 2000 codestream
could not be read at all. The recorded patch generalises the LRCP packet walk
to three components of one shared geometry and applies the codestream's own
inverse component transform inside the decode, before the DC level shift is
restored: the reversible 5/3 kernel pairs with the RCT and the irreversible
9/7 kernel with the ICT, ISO/IEC 15444-1 Annex G, because the forward
transform runs after the shift. The ICT consumes the unrounded float
reconstruction, and its one rounding runs after the transform. The adapter
reports `DecodePhotometricInterpretation::Rgb` for `YBR_RCT` and `YBR_ICT`
descriptors, which PS3.5 8.2.4 makes the two codes that name the codestream's
own transform, and `Preserved` for everything else, so an RGB data set stays
RGB through the colour stage. A codestream that applied the transform under
any other descriptor, an RGB one included, is refused rather than decoded.
The monochrome entry point is unchanged: its
own refusal of a three-component codestream is what the published package's
test suite still asserts.

What the adapter refuses for colour, and why: two components, because no
photometric of Table 8.2.4-1 has two samples and no colour transform is
defined over them. Components of unequal depth or signedness or any
sub-sampled component are refused, because one DICOM descriptor describes all
three, as openjph-core's own validity check also requires. A three-component
codestream against a one-sample descriptor and the reverse is refused,
because the codestream would contradict the data set. `MCT 0` under a
`YBR_RCT` or `YBR_ICT` descriptor is refused, because PS3.5 8.2.4's note
names those two codes as the transform's markers, and `MCT 1` under any
other descriptor is refused the same way, because that note permits no
other photometric once the transform is on and the decode would hand back
RGB samples the descriptor does not declare. A progression other than
LRCP is the vendored reader's own refusal. A `PALETTE COLOR` codestream under
`.90` stays refused: the palette
belongs to the colour stage's descriptor path and no row needs it.

### F-270, measured JPEG 2000 reconstruction

The named final-source numerical record and marker catalogue have passed
independent review. Quiet AC12 remains unacquired. The record below establishes
fixture behavior, not a generic pixel tolerance or completed feature claim.

Reconstruction keeps each coefficient's own decoded magnitude-plane count,
`N_b(u,v)`, rather than one last pass plane for the entire block. T.800 E-2
sets `M_b = G + eps_b - 1`. E-3 sets the step to
`2^(R_b - eps_b) * (1 + mu_b / 2048)`. Scalar-derived QCD expands both
members by E-5, `(eps_o - N_L + n_b, mu_o)`, for every band. With
`p = M_b - N_b(u,v)`, the nonzero E-6 reconstruction adds the signed
`r * 2^p` bias before multiplying by the step. The selected `r` is zero for
a fully decoded exact integer and one half otherwise. Zero stays zero.
E-7 preserves fully decoded reversible integers. E-8 applies the same
interval reconstruction to truncated reversible coefficients with step one.
The existing 9/7 coefficients are unchanged.

Tile-component origins reach the subband and wavelet geometry. B-14 and
B-15 define the reduced domains and B.7 anchors code-block partitions.
F.3.3 and F.3.6 select lifting parity from the actual origin. A zero-width
or zero-height reduced resolution has no precinct and consumes no packet
header. An empty precinct that exists still consumes its header. Singleton
axis controls distinguish these cases, including x-only and y-only origins.
A tile resolution crossing a default precinct boundary remains unsupported
and receives the named refusal. OpenJPEG decodes that pinned case, so it
is an explicit interoperability gap. Decomposition levels above T.800
Table A.15's maximum 32 refuse before geometry. Target-width-safe ceiling
division also covers the maximum legal level on wasm32. Positive-pass
code blocks support at most 31 magnitude bit planes, whose largest magnitude
is 2^31 - 1. Larger positive-pass budgets refuse atomically as an unsupported
domain before shifts or signed conversion. The zero-pass all-zero shortcut
is not rejected merely for a larger nominal budget. This is a conservative
capability limit, not a claim that every larger header budget is invalid syntax.

The reconstructed samples are clamped to the descriptor's stored range for
signed and unsigned output, including truncated reversible reconstruction.
The adapter still requires a complete, finite, integral output of exact
length, builds canonical little-endian bytes separately, and commits only
after all validation succeeds. The caller's buffer remains unchanged on a
refusal. The corpus row's earlier one-code agreement covers that one pinned
codestream. It is not a bound for every JPEG 2000 codestream.

The synthetic matrix uses the committed generator and its provenance record.
Before is commit `bcb40b67de72f7682c7499105e0a81e369389726`.
After is actual staged decoder tree
`a9787d5411018fd15e029174aa01444bd9d3be71`. The final replay used a separate
probe and target directory and recorded every refusal as a refusal.
OpenJPEG 2.5.4 binaries have SHA-256
`faaaf7fb212b40f07989ff12c5a9e8a6a30b917b7a54c3603dad0be36d9f98f9`
for compression and
`29f46b837c299a9001d73ec07ec39f157d80c3fa482c3b91121189302ce0282a`
for decompression. No OpenJPEG source was read. The generator SHA-256 is
`299c11574fac4af28b33d1bc0653cd85cef8256228b6352c2a1f48c1a85c7b96` and its record SHA-256 is `6cc0fa7e36baa6c13662976c87cc21a2197ce2cbd0f488084a38dc4fb5eb2e16`.
The maximum final difference against OpenJPEG in this matrix is three stored
codes. This is a decision D14 observation, not a new HLD 25.1 tolerance or
a claim of bit-exact decode. The three comparisons separate the decoder's
residual from lossy encoding and the reference decoder's own reconstruction.
For example, the untruncated zero-level monochrome rows equal their synthetic
sources, while OpenJPEG differs by one code on some samples. Neither
reference agreement nor disagreement alone establishes source accuracy.

Each triple is `different samples / maximum absolute difference / signed sum`, computed per channel in stored integer codes. Colour cells list `[R, G, B]`. All channels have 4096 samples except `odd65_rev_n3`, which has 4095. Each arrow is **pre -> final post**. The OpenJPEG-versus-source column is identical pre/post because its pinned operands do not change. Refusals have no decoded pixel metrics and remain explicit.

Cases: 16 decoded and 26 refused before, 41 decoded and 1 refused after. All 12 input-source hashes and 42 encoded/reference pairs match the approved record. All 41 final decoded outputs also match the earlier frozen post output hashes, established only after the actual final replay.

| Case | Ours versus OpenJPEG, pre -> post | Ours versus source, pre -> post | OpenJPEG versus source, pre = post |
|---|---|---|---|
| `m8_n1_full` | `2017/1/21` -> `2017/1/21` | `0/0/0` -> `0/0/0` | `2017/1/-21` |
| `m8_n1_r8` | refused UnsupportedPixelFormat -> `0/0/0` | refused UnsupportedPixelFormat -> `3925/26/-803` | `3925/26/-803` |
| `m8_n1_r4` | refused UnsupportedPixelFormat -> `0/0/0` | refused UnsupportedPixelFormat -> `3808/10/217` | `3808/10/217` |
| `m12_n1_full` | `1994/1/34` -> `1994/1/34` | `0/0/0` -> `0/0/0` | `1994/1/-34` |
| `m12_n1_r8` | refused UnsupportedPixelFormat -> `0/0/0` | refused UnsupportedPixelFormat -> `4076/163/-7016` | `4076/163/-7016` |
| `m12_n1_r4` | refused UnsupportedPixelFormat -> `0/0/0` | refused UnsupportedPixelFormat -> `4060/64/-2344` | `4060/64/-2344` |
| `m16_n1_full` | `2010/1/30` -> `2010/1/30` | `0/0/0` -> `0/0/0` | `2010/1/-30` |
| `m16_n1_r8` | refused UnsupportedPixelFormat -> `0/0/0` | refused UnsupportedPixelFormat -> `4095/2621/-139374` | `4095/2621/-139374` |
| `m16_n1_r4` | refused UnsupportedPixelFormat -> `0/0/0` | refused UnsupportedPixelFormat -> `4085/256/-15086` | `4085/256/-15086` |
| `c8_n1_full` | `[2649/2/479, 2398/1/-574, 1890/2/899]` -> `[0/0/0, 0/0/0, 0/0/0]` | `[2424/2/1247, 2424/2/-477, 2794/2/952]` -> `[2540/1/768, 173/1/97, 2547/1/53]` | `[2540/1/768, 173/1/97, 2547/1/53]` |
| `c8_n1_r8` | `[3530/2/567, 3565/2/478, 3530/2/592]` -> `[0/0/0, 0/0/0, 0/0/0]` | `[3543/8/5369, 3317/7/-1693, 3739/11/5475]` -> `[3604/6/4802, 3715/5/-2171, 3569/9/4883]` | `[3604/6/4802, 3715/5/-2171, 3569/9/4883]` |
| `c8_n1_r4` | `[3767/1/283, 3770/1/284, 3802/1/194]` -> `[0/0/0, 0/0/0, 0/0/0]` | `[3605/4/1112, 2600/3/280, 3250/4/1190]` -> `[2666/3/829, 3217/2/-4, 2980/3/996]` | `[2666/3/829, 3217/2/-4, 2980/3/996]` |
| `c12_n1_full` | `[1756/2/853, 2440/2/-470, 2094/2/497]` -> `[0/0/0, 0/0/0, 0/0/0]` | `[2418/2/962, 2645/2/-809, 3503/3/1516]` -> `[1219/1/109, 457/1/-339, 2827/1/1019]` | `[1219/1/109, 457/1/-339, 2827/1/1019]` |
| `c12_n1_r8` | `[3780/16/3826, 3841/16/3043, 3819/16/2574]` -> `[0/0/0, 0/0/0, 0/0/0]` | `[4018/87/137669, 4082/74/-57592, 4057/76/60381]` -> `[4027/72/133843, 3956/58/-60635, 4014/60/57807]` | `[4027/72/133843, 3956/58/-60635, 4014/60/57807]` |
| `c12_n1_r4` | `[4030/2/418, 4031/2/390, 4020/2/442]` -> `[0/0/0, 0/0/0, 0/0/0]` | `[3703/11/917, 3627/9/-2620, 3867/13/12595]` -> `[3588/9/499, 3547/7/-3010, 3779/11/12153]` | `[3588/9/499, 3547/7/-3010, 3779/11/12153]` |
| `c16_n1_full` | `[2034/2/449, 2411/2/-617, 2118/2/479]` -> `[1/1/-1, 0/0/0, 0/0/0]` | `[2158/2/-175, 2822/2/-1465, 3962/3/1836]` -> `[2615/1/-625, 956/1/-848, 3469/2/1357]` | `[2614/1/-624, 956/1/-848, 3469/2/1357]` |
| `c16_n1_r8` | `[3947/128/28428, 3967/128/26255, 3945/128/28523]` -> `[0/0/0, 0/0/0, 0/0/0]` | `[4060/549/312695, 4079/486/-314464, 4067/600/586252]` -> `[4047/454/284267, 4070/369/-340719, 4060/473/557729]` | `[4047/454/284267, 4070/369/-340719, 4060/473/557729]` |
| `c16_n1_r4` | `[0/0/0, 0/0/0, 0/0/0]` -> `[0/0/0, 0/0/0, 0/0/0]` | `[3994/46/-43373, 3929/29/9164, 4018/42/55433]` -> `[3994/46/-43373, 3929/29/9164, 4018/42/55433]` | `[3994/46/-43373, 3929/29/9164, 4018/42/55433]` |
| `c16_n1_mct0_r8` | `[3582/1024/-2048, 3837/512/-3584, 3837/512/-1536]` -> `[0/0/0, 0/0/0, 0/0/0]` | `[4093/3071/-143029, 4091/1535/-70088, 4091/1535/-67919]` -> `[4094/2621/-140981, 4092/1024/-66504, 4092/1024/-66383]` | `[4094/2621/-140981, 4092/1024/-66504, 4092/1024/-66383]` |
| `m16_n2_full` | refused UnsupportedPixelFormat -> `6/1/2` | refused UnsupportedPixelFormat -> `202/1/-6` | `204/1/-8` |
| `m16_n2_r8` | refused UnsupportedPixelFormat -> `12/1/4` | refused UnsupportedPixelFormat -> `4021/188/1157` | `4021/188/1153` |
| `m16_n6_full` | refused UnsupportedPixelFormat -> `771/1/469` | refused UnsupportedPixelFormat -> `238/1/-44` | `880/2/-513` |
| `rev16_n1_full` | `0/0/0` -> `0/0/0` | `0/0/0` -> `0/0/0` | `0/0/0` |
| `rev16_n1_r8` | `3835/2048/2048` -> `0/0/0` | `4094/4095/-137326` -> `4095/2621/-139374` | `4095/2621/-139374` |
| `style1_n2_r8` | `956/35/-41` -> `16/1/6` | `4068/498/-1080` -> `4069/463/-1033` | `4069/463/-1039` |
| `style1_n6_full` | refused DecoderFailure -> `714/1/394` | refused DecoderFailure -> `4017/1041/134709` | `4016/1041/134315` |
| `ct12_n1_r8` | refused UnsupportedPixelFormat -> `0/0/0` | refused UnsupportedPixelFormat -> `1259/253/-26315` | `1259/253/-26315` |
| `ct12_n4_r30` | refused UnsupportedPixelFormat -> `47/1/19` | refused UnsupportedPixelFormat -> `1877/2954/74595` | `1877/2954/74576` |
| `ct16_n4_r30` | refused UnsupportedPixelFormat -> `905/2/34` | refused UnsupportedPixelFormat -> `1849/50086/276488` | `1849/50085/276454` |
| `sc16_n1_r8` | refused UnsupportedPixelFormat -> `[0/0/0, 0/0/0, 0/0/0]` | refused UnsupportedPixelFormat -> `[1264/307/114419, 1260/212/-92966, 1264/288/65570]` | `[1264/307/114419, 1260/212/-92966, 1264/288/65570]` |
| `ct16c32_n4_r30` | refused DecoderFailure -> `929/3/32` | refused DecoderFailure -> `1837/45878/712014` | `1837/45878/711982` |
| `ct16c32_n4_r20` | refused DecoderFailure -> `953/3/26` | refused DecoderFailure -> `1822/34387/791023` | `1822/34388/790997` |
| `ct16c32u_n4_r30` | refused DecoderFailure -> `929/3/32` | refused DecoderFailure -> `1837/45878/712014` | `1837/45878/711982` |
| `odd_rev_n3` | refused UnsupportedPixelFormat -> `0/0/0` | refused UnsupportedPixelFormat -> `0/0/0` | `0/0/0` |
| `odd_irv_n3` | refused UnsupportedPixelFormat -> `18/1/4` | refused UnsupportedPixelFormat -> `226/1/16` | `220/1/12` |
| `tileodd_rev_n3` | refused UnsupportedPixelFormat -> `0/0/0` | refused UnsupportedPixelFormat -> `0/0/0` | `0/0/0` |
| `odd_irv_n1_r8` | refused DecoderFailure -> `0/0/0` | refused DecoderFailure -> `4031/2621/-7342` | `4031/2621/-7342` |
| `odd65_rev_n3` | refused DecoderFailure -> `0/0/0` | refused DecoderFailure -> `0/0/0` | `0/0/0` |
| `odd_rev_n3_d32` | refused UnsupportedPixelFormat -> `0/0/0` | refused UnsupportedPixelFormat -> `0/0/0` | `0/0/0` |
| `odd_irv_n3_d32` | refused UnsupportedPixelFormat -> `10/1/2` | refused UnsupportedPixelFormat -> `218/1/42` | `222/1/40` |
| `mtile_rev_n3` | refused DecoderFailure -> `0/0/0` | refused DecoderFailure -> `0/0/0` | `0/0/0` |
| `prec_rev_n3` | refused DecoderFailure -> refused DecoderFailure | refused DecoderFailure -> refused DecoderFailure | `0/0/0` |

#### Final output digests

| Case | Final disposition | Final decoded output SHA-256 |
|---|---|---|
| `m8_n1_full` | decoded | `c5a5a760c50b661fefe3fed71068260e5d5b926c31516a304a31fb37239e03f6` |
| `m8_n1_r8` | decoded | `c8650a8f9bd954ce3532b42145ec6f50d87e69ab8a850188a7c4175775be047c` |
| `m8_n1_r4` | decoded | `07de63a2bf36dc96718ee00565536a307661f037fe36fec4ddde2d4f462f8872` |
| `m12_n1_full` | decoded | `ed278a84dc5c20ae6182e4d1be4f16e0581965fabe96ab8c0971b0ce006d836f` |
| `m12_n1_r8` | decoded | `dba325c176506f7c114a2f599cc61dcf81644b2fb390914e329afcb65176e7c9` |
| `m12_n1_r4` | decoded | `7fd0196a549271ad4e82b42fa8a99108a28d5c5e811a41cc0431fc0759eadcc6` |
| `m16_n1_full` | decoded | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` |
| `m16_n1_r8` | decoded | `9d2bc2cd56c23a8e397b32076b44324f8bee160552f143452518229106f308f5` |
| `m16_n1_r4` | decoded | `24561d41684aed7753262ebc81edbafe144f28fcabb2bc0c6dcc54af380522c8` |
| `c8_n1_full` | decoded | `1fdc49e2139574b2f164a74d4bf488496659c31affea1c94bd4b74bf80702458` |
| `c8_n1_r8` | decoded | `d9d79f3fada222fdc13406fcf0944b02e110fb3c30328ee79152ac8d85256021` |
| `c8_n1_r4` | decoded | `cf9ce4c0d3492a130baf6133024ecd7ffa8b2e6e73ec554a28f2b01cc6322526` |
| `c12_n1_full` | decoded | `ed0a87378c258bbac63a43f3e2374055aa5cee45e2f64804982e35966edf1fc0` |
| `c12_n1_r8` | decoded | `29bc878dbe980f35a49f1814fdec7969818d1d72eaa9247d4a14eb8fd5f9cce9` |
| `c12_n1_r4` | decoded | `0e4011772ed24384550eb5cd905c87cfdad3b830277bd2c1fee8d0e482025251` |
| `c16_n1_full` | decoded | `ce0753cd1ce9144658abc03d8c73e13424d28c1acf483ac46aa61bb0ed20854a` |
| `c16_n1_r8` | decoded | `02f27845287896f0d6294822a2e181988488094e2155d53288e703aa6a99181a` |
| `c16_n1_r4` | decoded | `27b31b3eff9aa9bf8629fefadf396f4177eea3004c7379ccdeba22f084341173` |
| `c16_n1_mct0_r8` | decoded | `9bc94ef9d19e69608a629e7b15eec391a2dfcf91d89340a718a6ceabed1a6828` |
| `m16_n2_full` | decoded | `50ab80aeef172f5914a569c9bc4473d1151867f0fea19c8f335d61066fa94c12` |
| `m16_n2_r8` | decoded | `08dcd4eb557385efdbc9d53bb441ca60b214521bcd311b7ccde16c92b34b615a` |
| `m16_n6_full` | decoded | `edafd4067cfb94abb8f901cbf5800fc7a70b364bab7b0f4d031db6d9119ae101` |
| `rev16_n1_full` | decoded | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` |
| `rev16_n1_r8` | decoded | `9d2bc2cd56c23a8e397b32076b44324f8bee160552f143452518229106f308f5` |
| `style1_n2_r8` | decoded | `3774fd5dac3678ae61df48c69eaae6ae9f86e65fbfab03b88b18dfb79fc0ddda` |
| `style1_n6_full` | decoded | `29637bee4b986b1d23cb8c70038b5fc87d83e2985be8a3def7d66653223df346` |
| `ct12_n1_r8` | decoded | `9e0728e37f3a1f3497fb8fdbd4fcf07533034d93e218873edf465e04c2a55ee7` |
| `ct12_n4_r30` | decoded | `465792b2b7dedc1c2b57288eec0b5eff4252cb16aa54290730c7de0e5a600038` |
| `ct16_n4_r30` | decoded | `4e8e45a3021081532247e0bcdd00edea451bc3227c0897d65fa0b76b16b3351e` |
| `sc16_n1_r8` | decoded | `70c86db053ee4b3178c0b7406db119d2b5b8e35396341a4b702d3fc6f7dbfa22` |
| `ct16c32_n4_r30` | decoded | `c1327b620926756e34dfa102b721c6ed2150308ec3c11fd5dac4ba3f95a58f21` |
| `ct16c32_n4_r20` | decoded | `4917fdba9b6f578da2985361126496fffd183eba99bf4191cbb1430598e72b5a` |
| `ct16c32u_n4_r30` | decoded | `b02d8d348a8e18a786533549fcf9beff47d1dcf7da211c8ebf27fa90df88348a` |
| `odd_rev_n3` | decoded | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` |
| `odd_irv_n3` | decoded | `276319d2010c320c3594301a9361babcd89afc99e4abf2332b1db3c4477fd5d8` |
| `tileodd_rev_n3` | decoded | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` |
| `odd_irv_n1_r8` | decoded | `e761d568c3a65d041524292fcadc6faabef7572850f13385d944f8c70dadfdc1` |
| `odd65_rev_n3` | decoded | `c271456fa8b2c771fbc00320e2324be7f9ff532321df804d6cfb31a98eca5874` |
| `odd_rev_n3_d32` | decoded | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` |
| `odd_irv_n3_d32` | decoded | `415e71cfbf0a79bba3a3c195e24e19a61b7bea34578cd379cf0663d34055b2b3` |
| `mtile_rev_n3` | decoded | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` |
| `prec_rev_n3` | refused | No decoded output |

#### Qualified interpretation

The remaining `prec_rev_n3` refusal is the named unsupported default multi-precinct domain. It is not counted as pixel agreement. The 25 newly decoded cases were refusals at the public adapter before the patch, even where lower-level exploratory decodes had numeric observations. Such lower-level observations are not substituted for pre-adapter pixels in this table.

The exact-integer reconstruction choice remains visible on the untruncated zero-level monochrome rows: Ocelli equals the source while OpenJPEG differs. The other residuals retain their exact measured figures and output hashes under D14. These data describe named fixtures, not a new generic decoder tolerance or a proof of a single cause for every difference.

The separate unqualified varied 65 by 63 edge-tile source assertion is not one of these pinned matrix source/reference comparisons. No failed strip or endian setup is used as gold. The marker-only damage catalogue is independently reviewed. AC12 timing, full feature verification and integration remain separately open.


The following SHA-256 values pin the measured outputs. A refusal has no output digest.

| Case | Codestream | OpenJPEG output | Before output | Final output |
|---|---|---|---|---|
| `m8_n1_full` | `3cae2c1d41823e95175024651a6f11b7022ec0abfe0798f8676d22ae64888919` | `fe35db241ad63c518049d7b43a659f22398fce68904ef232e90757ed26df59ec` | `c5a5a760c50b661fefe3fed71068260e5d5b926c31516a304a31fb37239e03f6` | `c5a5a760c50b661fefe3fed71068260e5d5b926c31516a304a31fb37239e03f6` |
| `m8_n1_r8` | `35cccf814a446ef31be0beeb07a84147d1222588d61b0960518b772bca47a70d` | `c8650a8f9bd954ce3532b42145ec6f50d87e69ab8a850188a7c4175775be047c` | `None` | `c8650a8f9bd954ce3532b42145ec6f50d87e69ab8a850188a7c4175775be047c` |
| `m8_n1_r4` | `18beac389fc781aa63d639f0c897a0c4b6e4cd198a69d90315bc5228a4011ee2` | `07de63a2bf36dc96718ee00565536a307661f037fe36fec4ddde2d4f462f8872` | `None` | `07de63a2bf36dc96718ee00565536a307661f037fe36fec4ddde2d4f462f8872` |
| `m12_n1_full` | `5b6707fbf91c627defd343d729ee77267e0792f0485df63ab1dddd2dafb6b115` | `eb807371839158d06da82509dfcef72a9655d9976dc64a0400088fbc787b2816` | `ed278a84dc5c20ae6182e4d1be4f16e0581965fabe96ab8c0971b0ce006d836f` | `ed278a84dc5c20ae6182e4d1be4f16e0581965fabe96ab8c0971b0ce006d836f` |
| `m12_n1_r8` | `ee0028aa8efd91a91be28bd41393d4c9ceddae9e35b3398aaa25d2bdc442899d` | `dba325c176506f7c114a2f599cc61dcf81644b2fb390914e329afcb65176e7c9` | `None` | `dba325c176506f7c114a2f599cc61dcf81644b2fb390914e329afcb65176e7c9` |
| `m12_n1_r4` | `cb075ce517f70cfcefe970bdd6faa6bd643a910efaf375736401fdc73a30a0de` | `7fd0196a549271ad4e82b42fa8a99108a28d5c5e811a41cc0431fc0759eadcc6` | `None` | `7fd0196a549271ad4e82b42fa8a99108a28d5c5e811a41cc0431fc0759eadcc6` |
| `m16_n1_full` | `e5827e91cf382a41cc8817cc5151ff3d7f481965d2f0cf886b81675dbab37ecb` | `80b46f86731eb3892b9d1a026d838bd362b67cb6262beede5d699ad03b478769` | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` |
| `m16_n1_r8` | `129e3480809bb64102c2d7a17fdce25d5be1fbcee4b0e3a28aea692cadd66c30` | `9d2bc2cd56c23a8e397b32076b44324f8bee160552f143452518229106f308f5` | `None` | `9d2bc2cd56c23a8e397b32076b44324f8bee160552f143452518229106f308f5` |
| `m16_n1_r4` | `fe02fcc9144cb51a4261420c36cee97bd6d4e6fcc86808b8dbef100f67375c10` | `24561d41684aed7753262ebc81edbafe144f28fcabb2bc0c6dcc54af380522c8` | `None` | `24561d41684aed7753262ebc81edbafe144f28fcabb2bc0c6dcc54af380522c8` |
| `c8_n1_full` | `45db8c71d151df3337f93a0a70ce2ed935f06503c18d633739539283c3fb31db` | `1fdc49e2139574b2f164a74d4bf488496659c31affea1c94bd4b74bf80702458` | `7946d7837c3b0d8964a95e856fac242a5778c02e967b1b70c9c84144acaa011c` | `1fdc49e2139574b2f164a74d4bf488496659c31affea1c94bd4b74bf80702458` |
| `c8_n1_r8` | `8ea53ff3965258bb6b2da3eb4d6c52ff2d41a9bd42671e7003c0039f00545784` | `d9d79f3fada222fdc13406fcf0944b02e110fb3c30328ee79152ac8d85256021` | `111e03272aa78af466502d2733f4bcc00cea4e460d1c1d22d3b4c71f3aed1ccf` | `d9d79f3fada222fdc13406fcf0944b02e110fb3c30328ee79152ac8d85256021` |
| `c8_n1_r4` | `a50e00f89fb211a561e7ef9c8eb12e2f82a72f876bff74790a326c3a953c768d` | `cf9ce4c0d3492a130baf6133024ecd7ffa8b2e6e73ec554a28f2b01cc6322526` | `20372254e9298384cd9e6ab53af643d77b2a424fd7343d2bf9be89ae71866a3c` | `cf9ce4c0d3492a130baf6133024ecd7ffa8b2e6e73ec554a28f2b01cc6322526` |
| `c12_n1_full` | `4f7a3288fa96beb75ce229c9b7617aaae320e23385e24d75a57e9fa50fd72343` | `ed0a87378c258bbac63a43f3e2374055aa5cee45e2f64804982e35966edf1fc0` | `730b62b95291401a993e0f37134ee49bc3dc47305106b64582d976a94dc48fda` | `ed0a87378c258bbac63a43f3e2374055aa5cee45e2f64804982e35966edf1fc0` |
| `c12_n1_r8` | `aa679b94858cba9659766ac439c8dda6805befaa9d363c07c50953e7f18d8359` | `29bc878dbe980f35a49f1814fdec7969818d1d72eaa9247d4a14eb8fd5f9cce9` | `8347fac2cc48298404d32b467c95812212d2757a1fcb5956ed4d6b6c99671272` | `29bc878dbe980f35a49f1814fdec7969818d1d72eaa9247d4a14eb8fd5f9cce9` |
| `c12_n1_r4` | `16b1933baae4c3e8efdf70e7e4cc3f8f612e8d9a2fb5f0ac79ec64b8662615ad` | `0e4011772ed24384550eb5cd905c87cfdad3b830277bd2c1fee8d0e482025251` | `2c481ca31bfcb8082dc5e02844876564ed6c9cc398104b61e0fd74a14748fcac` | `0e4011772ed24384550eb5cd905c87cfdad3b830277bd2c1fee8d0e482025251` |
| `c16_n1_full` | `f1418c9783bd98158b7d88374b36d192bcca4335dc67b43cb08711dfe20966ed` | `f2a9d6c0eea9ff5992bf9c894f4f9b4769da9a332051f4c890336e97610850c2` | `a5e0938afcc84fa6a070a66610d3d9da0b7f7b7e76416d3608b76cf63d131e6d` | `ce0753cd1ce9144658abc03d8c73e13424d28c1acf483ac46aa61bb0ed20854a` |
| `c16_n1_r8` | `345113ab393c902b24d9a7f926a8eded80d2881b47bbe836041a90165562151f` | `02f27845287896f0d6294822a2e181988488094e2155d53288e703aa6a99181a` | `ef353173336e25b55b4394a5d23dc1bfcec5c164aafe58cb896abac22c0b163b` | `02f27845287896f0d6294822a2e181988488094e2155d53288e703aa6a99181a` |
| `c16_n1_r4` | `03a539e140904bb4d74fda0adc26bbc165b1de885d141a58d20b220b7efe34bb` | `27b31b3eff9aa9bf8629fefadf396f4177eea3004c7379ccdeba22f084341173` | `27b31b3eff9aa9bf8629fefadf396f4177eea3004c7379ccdeba22f084341173` | `27b31b3eff9aa9bf8629fefadf396f4177eea3004c7379ccdeba22f084341173` |
| `c16_n1_mct0_r8` | `fa19d17286521ea8d4b6bc6f309ccd1d2534ca1080fb8928d5a443e4bd03cc8a` | `9bc94ef9d19e69608a629e7b15eec391a2dfcf91d89340a718a6ceabed1a6828` | `0a60b8c5c24fc458b941285dd0d13cbc622073d700c6d3577a8de65a384b24de` | `9bc94ef9d19e69608a629e7b15eec391a2dfcf91d89340a718a6ceabed1a6828` |
| `m16_n2_full` | `08ced814450dc30b89524ba2fda468e30d3cc685b4a4964fbf47b18c0ef78bcb` | `0147803b2e3d9123c92f9576dd4110338371e65d94c28fd6e8b59e3422963165` | `None` | `50ab80aeef172f5914a569c9bc4473d1151867f0fea19c8f335d61066fa94c12` |
| `m16_n2_r8` | `2c35744a027693ce5e8b696cc46a9f50f105f2c5b9fe43a9c95d7e378550b753` | `03bbe303ec4dd8147eae91c1bec3570ecf1e613c1428e4df35d1eeee56735c7a` | `None` | `08dcd4eb557385efdbc9d53bb441ca60b214521bcd311b7ccde16c92b34b615a` |
| `m16_n6_full` | `ebecb68fc5c558cccf3f57f7f1ea2b9dc6b5bcecc7f3102d1555d9d69a870d3c` | `a7c7f9f09eb9a7855c62a9722b02d9042208f1091b21349183e9080ecf7eb1fa` | `None` | `edafd4067cfb94abb8f901cbf5800fc7a70b364bab7b0f4d031db6d9119ae101` |
| `rev16_n1_full` | `0fe861af7fb297ee6fb5abf0988e58af261a07d45fc4acf090cfcba55ac22967` | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` |
| `rev16_n1_r8` | `b868bb6ef373dee938e7e86ddc0663b8024792d523b37838415bba0f145ec09b` | `9d2bc2cd56c23a8e397b32076b44324f8bee160552f143452518229106f308f5` | `000aa725fab17590fc2f6d83759605672024260f476124afe16cf73d2d681c2b` | `9d2bc2cd56c23a8e397b32076b44324f8bee160552f143452518229106f308f5` |
| `style1_n2_r8` | `31ebaedc79cefa1dd082a5e1af904b8a1eb18431803dc8dda462b68fb04bb951` | `f1a0349856e3a5b455bd0a490cbd140f0e46089b98a021fbc20370d230f7a700` | `0f0e0a10f20a079a824368c2a794dbb3d0a270da5c36a33b3948fddfbbd41388` | `3774fd5dac3678ae61df48c69eaae6ae9f86e65fbfab03b88b18dfb79fc0ddda` |
| `style1_n6_full` | `293db4a4f3089f14068c7b8fb3358db97445a72083815a9a83630fee09b2e072` | `9aa4d789530410fc431e27970c1d31b8fb1fc9da1d802e3b1eaa5dc6bf5f6e7c` | `None` | `29637bee4b986b1d23cb8c70038b5fc87d83e2985be8a3def7d66653223df346` |
| `ct12_n1_r8` | `7c768243eaa4f5f1c0f146a3243ff935286b15d75e06cbdc9e70528dc89732d5` | `9e0728e37f3a1f3497fb8fdbd4fcf07533034d93e218873edf465e04c2a55ee7` | `None` | `9e0728e37f3a1f3497fb8fdbd4fcf07533034d93e218873edf465e04c2a55ee7` |
| `ct12_n4_r30` | `e7645e5b112ba435890882d072c42bd419229190bfe46e6a313aa72c4bb98ddf` | `e064636e2673010eb0a6068c3f085ab57eafc544eb1f4aaaae650fa286e80949` | `None` | `465792b2b7dedc1c2b57288eec0b5eff4252cb16aa54290730c7de0e5a600038` |
| `ct16_n4_r30` | `99e2d6e887df3765863ef89eac46faac2b0f47c488ea0f2430d1fcf0e0bf7d7a` | `5e1e190681d4737e2eb672eafbf3708d26c714c9c2cc042cecb1268edc685cc0` | `None` | `4e8e45a3021081532247e0bcdd00edea451bc3227c0897d65fa0b76b16b3351e` |
| `sc16_n1_r8` | `84100d6fb88fc9cc5dd361d8eb3220ceafcf714b1f2b9f581088d1182451bf80` | `70c86db053ee4b3178c0b7406db119d2b5b8e35396341a4b702d3fc6f7dbfa22` | `None` | `70c86db053ee4b3178c0b7406db119d2b5b8e35396341a4b702d3fc6f7dbfa22` |
| `ct16c32_n4_r30` | `6cc39100a307f90af6af60c603d354df4c212a56d6b7edc2fa280e80b5bdea19` | `b5abf0d88adb3779326ebdc8c1738d52df263caba1d9076870e209f2fddbf400` | `None` | `c1327b620926756e34dfa102b721c6ed2150308ec3c11fd5dac4ba3f95a58f21` |
| `ct16c32_n4_r20` | `0857779f6922a425e746f27cf7fbfbb78675e901b07bc3b3fe80a2719e30f300` | `fdbf0416bd8015052d3a6268c78205dba90e7a94cc8bf68bae525c8bf76c2835` | `None` | `4917fdba9b6f578da2985361126496fffd183eba99bf4191cbb1430598e72b5a` |
| `ct16c32u_n4_r30` | `0c078f9f944c0dd6c3c010dc6728583fe71e3087e4cd3e8245707a42a034703b` | `9858047c31131d47bc69f702f6324dcf429dc24cdc4152945a1b05571ded869b` | `None` | `b02d8d348a8e18a786533549fcf9beff47d1dcf7da211c8ebf27fa90df88348a` |
| `odd_rev_n3` | `cb568baa3c1b796fa14c89f99922fca55d4f015877e343b77f59fe6c08232af6` | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` | `None` | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` |
| `odd_irv_n3` | `f0c49243fedd35c2cbcf5dc639868ba9693464ce443e49c49e06d3f6861f3c40` | `f1fc7a0ff6df10d467109647e36460328f0f3a9d579addec86613ac3d9bbc266` | `None` | `276319d2010c320c3594301a9361babcd89afc99e4abf2332b1db3c4477fd5d8` |
| `tileodd_rev_n3` | `b73c81b0a16a86d2d7b8cb3b48a567e0b1df3bd1c576b4d1c8790c088194d725` | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` | `None` | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` |
| `odd_irv_n1_r8` | `f3100372f09521fdcccfedf1d65c74f957d5fa647e76b57e48b26a08c3c3ae6a` | `e761d568c3a65d041524292fcadc6faabef7572850f13385d944f8c70dadfdc1` | `None` | `e761d568c3a65d041524292fcadc6faabef7572850f13385d944f8c70dadfdc1` |
| `odd65_rev_n3` | `31f0d28560d35a74121b3761abffd2ae0a98e964bd0b842cdfdd2054972b6239` | `c271456fa8b2c771fbc00320e2324be7f9ff532321df804d6cfb31a98eca5874` | `None` | `c271456fa8b2c771fbc00320e2324be7f9ff532321df804d6cfb31a98eca5874` |
| `odd_rev_n3_d32` | `f2ef9239341768e9caab9873249656328cb7302a061a3c398f446e523e54138f` | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` | `None` | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` |
| `odd_irv_n3_d32` | `d4cd02f64af604069769d19f468bfdcc88850e0d70038c63f41725fb65dcc939` | `0f9f0a1cf20c8009ed64c6a6d0c5db2f8b3f458b25b7a5ac683b95f27830e271` | `None` | `415e71cfbf0a79bba3a3c195e24e19a61b7bea34578cd379cf0663d34055b2b3` |
| `mtile_rev_n3` | `55ea2b6d8e0fdf24336ba4c3a36c464f73d7665d56cfce040f25fcddde02fb3d` | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` | `None` | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` |
| `prec_rev_n3` | `e2265864dff49540285cbeac8c18493b082ce431fc88dfb265cce2c5205e586f` | `a7dfd4f27a7ae215ea99eee7539e253543950804cdb99e7f2d9a7cf0a2454a3c` | `None` | `None` |

#### Marker-only damage catalogue

Production removes the synthesized-marker re-read counter and its rejection
heuristic under the operator's selected option (a). T.800 D.4.1 requires fill
to continue until the declared symbols have been decoded. Under C.3.4, BYTEIN
feeds 1-bits after the marker without consuming further bytes. Counting those
reads cannot distinguish legal rate-truncated segments from corrupted data.
The prior approved design records 29 of 360 legal test encodes refused by the
heuristic. That prior legal-encode survey is not reexecuted by the ten-fixture
catalogue below. Structural validation remains, including the 3P-2 pass bound,
empty-body refusal and positive-pass plane checks. Removing this partial
detector makes no claim that every damaged codestream is refused.

Changed and Identical below compare each decoder's damaged output with that
decoder's own pristine output for the same fixture. They are not comparisons
against the source image or against the other decoder. A successful damaged
decode is not a correctness result.

Two isolated copies of the final decoder source carry identical restored MQ
counter and diagnostic trace instrumentation. Their sole functional difference
is the restored marker check. The actual public adapter and full pristine
frame descriptions are used on every input, including empty truncations. The
source and binary isolation proof is retained separately from the measurement
records. The extra untruncated parent ct16c32_n4_full is outside the 42-case
matrix and has SHA-256
bf5decfd34efbff5a1485a3f21f59ddc67d1602d1c12c7db9bab868f0069ee8b.

| Population | XOR cases | Marker refusals | OFF successes within marker cases | Changed | Identical | Further OFF refusals |
|------------|-----------|-----------------|-----------------------------------|---------|-----------|----------------------|
| Historical six-fixture population, measured on final source | 6251 | 2671 | 2669 | 2667 | 2 | 2 |
| All ten fixtures, measured on final source | 9706 | 4857 | 4855 | 4841 | 14 | 2 |

The six-fixture set is ct16_n4_r30, ct12_n4_r30, ct12_n1_r8, m16_n2_r8,
m8_n1_r8 and ct16c32_n4_full. Its check-on decoder refuses 2695 XOR cases
in total. OpenJPEG decodes 6239, split into 6225 changed and 14 identical,
and refuses 12. Across all ten fixtures, check-on refuses 4897. OpenJPEG
decodes 9679, split into 9650 changed and 29 identical, and refuses 27.
Exactly three pristine rate-truncated reproducers are refused by check-on.
The untruncated parent is accepted.

The prior design record distinguishes round 5's status-only catalogue from
round 6's independent pixel comparison. Round 6 records 2669 changed decodes
among 2671 marker cases on the six-fixture population. This is a prior
recorded claim, separately preserved from the current 2667 changed plus
2 identical successes and 2 further refusals. No controlled study of the
cause of this historical difference was performed here.

All 11036 physical truncation lengths have retained joint per-length statuses
and digests. Both decoder copies refuse them. Actual caller execution and
independent replay establish the descriptor and sentinel guarantees. The
records do not retain a raw error, trace or named refusing guard for every
truncation. The signed-colour fixture's corrected full descriptor admits
2921 XOR cases, including 1687 marker cases whose OFF outputs split into
1685 changed and 2 identical. The earlier zero-count setup is rejected.

Current per-case classifications and count conservation for both decoders
are independently checked before historical common population and refusal
comparisons. Clean and restored data exit 0. Isolated summary changed+1,
OpenJPEG changed+1 and marker+1 each exit 1 against unchanged raw records.
The publication repair changes no raw data, product code or tolerance.
Independent publication review pass 4 reports 0 defects, 0 smells and 0 nits.


AC12 benchmark: pending the required quiet host observation.

A deterministic fixture generator rewrites the tracked reversible fixture's
expounded QCD segment into a legal scalar-derived segment and asks OpenJPEG
2.5.4 for the independent reference bytes. The resulting `.91` fixture proves
QCD style 1 is decoded, while the `.90` mode refuses the same codestream before
decode because A.4.4 requires no quantization. The colour fixtures are
extracted from the manifest rows by `generate_colour.py` beside them, with
the saturated RGB reference and OpenJPEG's own decode of the two lossy rows.

The vendored decoder returns owned `f32` samples. The adapter accepts only a
complete output of exact length whose samples are finite, integral and in the
declared stored-value range. It builds canonical little-endian bytes away from
the caller buffer and copies only after every sample passes. This is the
bounded allocation D-21 permits and preserves atomic caller output.

The manifest-backed `.90` frame equals the uncompressed synthetic truth. The
`.91` frame differs at 418 of 6,144 samples, with signed sum 30, maximum
absolute difference 1 and no difference over 1. Against the independent
pydicom and OpenJPEG decode it differs at 1,232 samples, with signed sum 730,
maximum absolute difference 1 and no difference over 1. Both satisfy the
unchanged HLD 25.1 mono16 predicate. The native gate executes these checks
natively and in Node from plain and `+simd128` wasm modules. The wasm gate does
not exercise this codec.

**The F-239 colour rows, and what they measured.** The four rows are encoded
from `syntax/reference_rgb8_saturated.dcm`, whose first four pixels are pure
red, pure green, pure blue and the plan's worked `200 100 50` triple, so the
component transform's edge cases are in the decoded bytes. Both lossless rows
reproduce that reference byte for byte, and they agree with each other byte
for byte: two independent encoders' decodes, one anchor. The F-239 qualification recorded the `.91` lossy row against OpenJPEG's
own decode of that codestream at at most one code per channel, differing
at 43 of 18,432 samples, and the `.203` lossy row agreeing byte for byte.
That named-codestream observation is not a generic JPEG 2000 bound. F-270's
separate final-source matrix above reports its own input population and
per-channel residuals. With the inverse left out the same
comparison differs at 18,345 of 18,432 samples on the `.91` row and 18,353 on
the `.203` row, by up to 255 codes per channel. That comparison is a
recorded bound and not a coefficient pin: the coefficients are pinned at
AC25's hand values by the vendored patches' own unit tests.
The pydicom read-back route for all four rows is `pylibjpeg`, because OpenJPEG
applies the codestream's own inverse, so the plugin hands back RGB.

## JPEG-LS

`1.2.840.10008.1.2.4.80` lossless and `1.2.840.10008.1.2.4.81` near-lossless,
through the already-vendored `ritk-codecs` 0.6.0 `jpeg_ls` module under
deviation D-20. Appendix A gate A2 resolved the route as pure Rust and
recommended `pure_jpegls` 2.0.0. The S09 design round selected the vendored
package instead, because gate A2's one advantage for `pure_jpegls` was
multi-component support and
`vendor/ritk-codecs-0.6.0/src/jpeg_ls/decoder.rs` refuses `Nf != 1` explicitly
too, leaving a second vendored package as the only remaining difference.
The vendored dependency is single-component only and refuses rather than
producing a wrong pixel. The adapter decodes one further shape itself: 8-bit
RGB, `NEAR` zero, three components, sample interleaved. Every other
multi-component codestream is still refused.

### Run mode, the context reset, the end of the scan and the default thresholds, F-243

The published single-component scan decoder returned `Ok` with wrong samples on
flat or banded frames and on frames encoded from real CT slices. F-243 patches
five source files and one published test of the vendored `jpeg_ls` module,
recorded in `vendor/ritk-codecs-0.6.0/PATCH-PROVENANCE.md` and hashed by the
pins gate under D-20. The T.87 clauses named here were checked against ITU-T
T.87 (06/1998) from itu.int, recorded in
`.claude/reviews/F-243-ac14-standard-check.md`.

- **Run mode, ITU-T T.87 F.1 step 18.** A run hit adds
  `min(2^J[RUNindex], samples left on the line)`, and RUNindex rises only when
  that count is the full segment. The published loop raised it on the hit that
  only fills the end of a line, so every later run read the wrong `J` and the
  scan lost synchronisation. That needs content flat across several runs, so
  the ramp every earlier fixture and corpus row carries never reached it. The
  reported Enhanced CT frame, two bands of 224 and 1064 across 32 by 32,
  decoded with 916 of 1,024 samples wrong. Ocelli's own colour scan,
  `sample_interleaved.rs`, already followed the rule. The vendored encoder,
  which no shipped path calls, carries the code segment A.16 mirror so the published round
  trips pair it with the fixed decoder.
- **The context RESET.** When a context's N reaches RESET, A, B and N are
  halved. B is halved with an arithmetic shift, which floors, as CharLS was
  measured to, since every undamaged stream that CharLS opens decodes to its
  samples. The published `/ 2` rounded an odd negative B toward zero, which
  moved the bias correction and desynchronised almost every realistic frame.
  On the original
  tree `aba1cb09` a synthetic CT-like 64 by 64 slice at P 12 decoded with
  `Ok` and 1,596 of 4,096 samples wrong, and 2,035 at NEAR 2. Review pass 1
  measured frames encoded from real corpus CT slices at up to 114,504 of
  115,600 wrong on the base.
- **A miss past the line** is refused rather than clamped. CharLS refuses the
  hand-built case too.
- **Damaged scans.** A decoded prediction error outside the range an encoder
  reduces it to is refused, in regular mode and at a run interruption, where
  the published code wrapped or clamped it to some sample. A limited-length
  Golomb code whose prefix runs past `LIMIT - qbpp - 1` zeros is refused. No
  encoder writes either. Review pass 2 measured CharLS opening some streams of
  both kinds, so these are refusals where CharLS draws a picture.
- **The end of the scan.** The bit reader used to return zero bits past the
  end of the data, which decode as plausible samples, so a scan that runs out
  is refused. After the last sample the bits left before the marker must all
  be zero and at most 7, the rest of one byte, and that marker must be EOI,
  after any 0xFF fill bytes, which T.87 D.2 allows before a marker. A
  non-zero bit there is how a damaged final data bit shows, and a whole byte
  more is how a damaged scan that reads as a valid scan one byte shorter
  shows. Review pass 2 measured 71 such streams opening to wrong samples under
  a 15-bit allowance. Bytes after the first EOI are the adapter's to judge.
- **What is and is not claimed.** Every undamaged stream of the generated
  corpus that CharLS opens, 149 of 150, decodes to the samples CharLS 2.4.4
  gives. A damaged scan can read as a valid scan of another image, which no
  decoder can detect, so Ocelli does not claim to refuse every damaged scan.
  On the generated corpus no damaged case decodes to samples that are neither
  CharLS's nor the stream's own.
- **The generated corpus.** `tests/fixtures/generate_jpegls.py` writes 150
  streams, 148 encoded by CharLS over P 8, 12 and 16, NEAR 0 and 3, four
  shapes and six contents plus the F-243 fixtures, and 2 built by hand, and
  applies 61 mutations to each, giving 9,259 cases. Each records its damage
  class, CharLS's verdict and CharLS's sample digest. The test pins how many
  cases of each class agree and how many fall in each kind of difference, and
  fails if any count moves. The named differences, all refusals where CharLS
  draws the stream's own samples, are 136 with one 0x00 byte inserted before
  EOI, 79 with zero bytes inserted inside the scan, 8 with final bytes
  dropped and 8 with an EOI inserted before the last scan byte. A further 124
  are refusals where CharLS draws a damaged stream to other samples.
- **Default thresholds, C.2.4.1.1.1.** `CLAMP(i, j, MAXVAL)` is `j` when `i` is
  above MAXVAL or below `j`, not a saturating clamp. At P 8 and NEAR 34 that is
  T3 177 where the published function gave 255, and CharLS writes no LSE for
  such a stream, so the defaults are its thresholds.
- **LSE presets.** The vendored decoder always takes MAXVAL as `2^P - 1` and
  RESET as 64, and uses all three thresholds when T1 is non-zero and all three
  defaults otherwise. The adapter refuses every LSE ID 1 segment asking for
  anything else as `CodecError::UnsupportedPreset`, naming the parameter, on
  the single-component path and before any sample is written. Zero MAXVAL,
  zero RESET and all three thresholds zero select the defaults per C.2.4.1.1
  and decode. The colour path still refuses any LSE.

### The two UIDs are not interchangeable

PS3.5 A.4.3 and A.4.4. `.80` is lossless, which ISO/IEC 14495-1 defines as
`NEAR = 0`, and `.81` is near-lossless, which is `NEAR > 0`. The adapter reads
`NEAR` from the SOS marker segment and refuses the wrong pairing as
`FrameMismatch` in both directions. Without that check either decoder would
accept either codestream and the lossless claim would be unfalsifiable.

**`NEAR` sits two bytes per component past `Ns`.** ISO/IEC 14495-1 C.2.3 gives
the segment as `Ls Ns (Cj Tmj)*Ns NEAR ILV Al/Ah`. Reading it from the end of
the segment instead lands on `ILV`, which is zero for every non-interleaved
frame and therefore looks like a lossless `NEAR` on a near-lossless codestream.
A unit test pins the exact payload `pyjpegls` 1.5.1 emits, including a row where
`ILV` is non-zero, so the correct index is separated from the plausible one.

### What is refused, and where

| Condition | Where | Error |
|-----------|-------|-------|
| Samples per Pixel other than one, except three for 8-bit RGB | descriptor | `UnsupportedPixelFormat` |
| Bits Allocated other than 8 or 16 on a monochrome frame | descriptor | `UnsupportedPixelFormat` |
| Bits Allocated other than 8 on an RGB frame | descriptor | `UnsupportedPixelFormat` |
| A palette interpretation, or a colour interpretation other than RGB | descriptor | `UnsupportedPixelFormat` |
| Other Word Pixel Data | descriptor | `UnsupportedPixelFormat` |
| SOF55 and SOS other than one component at `ILV = 0`, or three at `ILV = 2` | codestream | `UnsupportedPixelFormat` |
| An RGB codestream with a monochrome descriptor | codestream | `UnsupportedPixelFormat` |
| Dimensions or precision disagreeing with the descriptor | codestream | `FrameMismatch` |
| `NEAR` disagreeing with the UID | codestream | `FrameMismatch` |
| A stray SOI or EOI where a marker segment belongs | codestream | `InvalidCodestream` |
| Bytes after a complete image | codestream | `TrailingData` |
| An LSE MAXVAL other than 0 or `2^P - 1` | codestream | `UnsupportedPreset(MaxVal)` |
| An LSE RESET other than 0 or 64 | codestream | `UnsupportedPreset(Reset)` |
| One or two LSE thresholds zero beside a non-zero one | codestream | `UnsupportedPreset(PartialDefaultThresholds)` |
| Non-zero LSE thresholds outside `NEAR + 1 <= T1 <= T2 <= T3 <= MAXVAL` | codestream | `UnsupportedPreset(ThresholdOrder)` |
| A run miss whose remainder passes the end of the line | scan | `DecoderFailure` |
| A scan that runs out of entropy-coded data | scan | `DecoderFailure` |
| A prediction error outside the coded range, or a limited-length code whose prefix does not end with a 1 | scan | `DecoderFailure` |
| Non-zero or more than 15 bits left after the last sample, or a marker other than EOI after the scan | scan | `DecoderFailure` |

**The descriptor and codestream checks are not redundant.** The descriptor check
catches a frame declared as colour. The codestream check catches a
**single-sample descriptor paired with a multi-component codestream**, which is
the file that claims to be monochrome and is not, and no descriptor check can
see it.

**The multi-component corpus row gate A2 recorded as owed is decoded.**
`syntax/jpegls_lossless_rgb8.dcm` is the RGB reference encoded to
`1.2.840.10008.1.2.4.80` by `pyjpegls` 1.5.1, declaring `Nf = 3` and `ILV = 2`.
The syntax is lossless, so the decode must equal the uncompressed reference.
The adapter does that for precision 8, `NEAR` zero, three components and sample
interleave, and it does not call the vendored decoder for that scan. A
monochrome descriptor against the same codestream stays
`UnsupportedPixelFormat`. An LSE preset or any other marker between SOI and SOS
is refused rather than ignored, because those markers change the coding
parameters.

The row is not a duplicate of `tests/fixtures/jpegls_rgb8_ilv1.jls`. That
fixture is repository-local, 16 by 16, and **line**-interleaved, `ILV = 1`. The
corpus row is manifest-backed, 64 by 96, and **sample**-interleaved, `ILV = 2`.
`ILV = 1` stays refused. A test at one value does not speak for the other, and
only one of the two is manifest-backed. Removing the header check makes the
line-interleaved fixture decode as if it were a supported shape, and that test
goes red.

What remains refused is every multi-component shape other than this one:
line interleave, a precision other than 8, a non-zero `NEAR`, and a component
count other than three.

### The modality rescale is pinned to the identity

`decode_jpeg_ls_fragment` takes a `PixelLayout` carrying `rescale_slope` and
`rescale_intercept`, so the dependency can apply the modality LUT. HLD section
18 requires that arithmetic to exist exactly once, in `ocelli-pixel`. The
adapter pins slope `1.0` and intercept `0.0` at its one call site, which is the
same pin `jpeg2000.rs` uses, and a fixture asserts that decoded sample `n` is
exactly `n` over a full ramp, and a fixture fails if either value moves.

### The stored-domain boundary

The dependency returns `Vec<f32>` and the stored domain is integer. The
conversion back lives in `sample_convert`, shared with the JPEG 2000 adapter
rather than copied, and refuses any sample that is not exactly an integer inside
the descriptor's declared stored range. A colour frame carries three samples
per pixel in that slice, sample-interleaved, so the expected count is the
pixel count times Samples per Pixel.

**The round trip is proven over the full range rather than over a sample.** A
256 by 256 fixture carries all 65,536 unsigned 16-bit values exactly once, and
the test asserts both that the decode is byte-identical to the constructed ramp
and that every distinct value appeared exactly once. Every integer through 24
significant bits is exact in `f32`, so 16-bit stored values are exact by
construction, and the fixture asserts that rather than assuming it.

### Anchors, and which are independent of CharLS

`pyjpegls` 1.5.1 wraps CharLS and encoded both corpus rows, so agreeing with
another CharLS reading is not independent evidence. Two anchors are:

- **`.80`**: the uncompressed `syntax/explicit_vr_le.dcm` Pixel Data, which is
  the same synthetic ramp from `scripts/corpus_synth.py` and comes from no
  codec. The syntax is lossless, so the decode must reproduce it exactly.
- **`.81`**: ISO/IEC 14495-1's guarantee that the maximum absolute error is at
  most `NEAR`, which is the standard rather than an implementation. The test
  asserts zero samples over the bound **and** that the maximum error equals it,
  because a decode that came back bit-identical would satisfy the first half
  while meaning the near-lossless path had not run.

`.81` is lossy by design, so "the output differs from the source" is expected
there and is not evidence of a defect. The same statement about `.80` would be.

F-243's run-mode fixtures add a third anchor for `.81`: CharLS 2.4.4's own
decode, stored beside each near-lossless fixture and written by the generator
with the CharLS version pinned. CharLS is what cornerstone3D 5.8.2 decodes with,
and its output is deterministic, so equality to it is the parity floor while
the NEAR bound against the two-band formula stays the specification's anchor.

## HTJ2K

`1.2.840.10008.1.2.4.201`, `.202` and `.203`, JPEG 2000 Part 15, through
`openjph-core` 0.1.0 vendored under deviation **D-22**. Appendix A gate A1
measured `openjp2` 0.6.1 as a failure on `wasm32-unknown-unknown`, and F-X013
priced this candidate as the one route using the same Rust implementation on
browser, desktop and server. No package in the vendor tree implements HTJ2K
otherwise: `ritk-codecs`'s `jpeg_2000` module carries `mq_coder` and
`wavelet_9_7` with no HT block coder and no CAP handling.

### CAP is what makes a codestream HTJ2K

The CAP marker `(0xff50)` is the extended capability descriptor, and its
presence is what separates an HTJ2K codestream from JPEG 2000 Part 1. The
adapter parses it itself rather than asking the dependency, because
`openjph-core` keeps its `ParamCap` `pub(crate)` and because trusting a library
to have read the marker that decides what the file *is* would be trusting it
with the question. A codestream without CAP is `FrameMismatch`, asserted with
the Part 1 `.90` corpus fixture, which is the same synthetic ramp and passes
every other check. A COC or QCC in the main header is refused. `.201` and
`.202` also refuse a tile-part COD, COC, QCD or QCC, so a later header cannot
replace the reversible wavelet. Those two syntaxes also refuse a main-header
QCD whose style is not no-quantization. `.202` refuses a POC in the main
header or in a tile-part header, because that marker replaces the RPCL order.

### The three syntaxes, and the asymmetry between two of them

| UID | Transform | Progression |
|-----|-----------|-------------|
| `.201` | reversible 5/3 required | unconstrained |
| `.202` | reversible 5/3 required | **RPCL required** |
| `.203` | unconstrained | unconstrained |

PS3.5 A.4.10 requires RPCL for `.202`. A.4.9 constrains nothing about
progression for `.201`. **So a `.202` codestream is also a valid `.201` one,
and the two are not mutually exclusive.** That asymmetry is the standard's and
is not smoothed over: inventing a non-RPCL constraint for `.201` to make the
pair disjoint would refuse conformant files. The fixtures make both directions
visible, the `.201` corpus row being LRCP and the `.202` row RPCL, and a test
asserts that `.201` **accepts** the RPCL row.

What separates the two lossless syntaxes from `.203` is the wavelet transform,
not the progression order. The corpus `.203` row is RPCL as well, so progression
does not partition the three at all.

### `.203` and decision D14

`.203` is irreversible, so the uncompressed reference is not an anchor for it:
against the ramp this decode differs at 5,377 of 6,144 samples, which is what a
lossy codec does. What is pinned instead is the candidate's own output digest,
`ce4a2bb9d75b897292a4e9e9e7455447e976f5ff1e18b4ecb3219bb17d4d062c`, which
F-X013 recorded identically for its native, plain wasm and `+simd128` builds and
which the production adapter reproduces exactly.

**Pinned rather than bounded, and no tolerance is introduced.** A tolerance
would pass if the output moved within it. The digest fails if the decode changes
at all, which is the stronger statement and is what D14 means by claiming a
measured divergence. F-X013's further comparison against OpenJPH 0.31.0, 41 of
6,144 samples differing by one, used `ojph_expand`, an external tool this tree
does not carry, so that figure stays in the spike record and would have to be
re-measured rather than assumed if the digest ever moved.

### Cross-target identity is standing, not a spike result

`bin/ocelli.sh gate native` steps 12 to 15 run `examples/verify_htj2k.rs` over
all three syntaxes natively, as plain wasm and as `+simd128` wasm. That is the
standing version of F-X013's central claim, through the production adapter
rather than the throwaway harness, which is deleted.

### The allocation cost, which is D-21's largest instance

`openjph-core` 0.1.0 has no API that decodes into a caller-provided slice. Each
`pull` returns a fresh `Vec<i32>` for one image row, so a 64-row frame costs at
least 65 allocations. Every row is validated before the caller's output is
touched and the write is one `copy_from_slice`, so an error leaves the buffer
byte-unchanged. The `decode.transfer_syntax.htj2k` benchmark measures the cost
rather than describing it.

### The colour decode, which is D-31's patch

F-239 teaches `openjph-core`'s decode path the codestream's own inverse
component transform: `read_tile_data` defers the DC level shift and its
clamp when the COD declares the transform and three components are present,
calls the crate's existing `gen_rct_backward` or `gen_ict_backward`, whose
inverse coefficients the patch pins to equation G-6's literals, across
those components, choosing by the wavelet per PS3.5 8.2.4, and then finishes
the deferred shift. Annex G applies the forward transform after the level
shift, so the inverse runs before the shift is undone, and the shift's clamp
would otherwise cut RCT's chroma, which spans one bit more than the depth.
The adapter pulls the three components row by row into one sample-interleaved
buffer and reports `Rgb` and `Interleaved` for the two transform-naming
photometrics. The patch is recorded in the package's `PATCH-PROVENANCE.md`
and in the pins gate, and the published package's own 151 tests pass
unmodified with it, beside the three tests the patch adds to `tile.rs`.
The encoder path is untouched: `openjph-core` 0.1.0
never applies a forward colour transform, and the F-239 hand-value fixtures
rely on that to push already-transformed components through it.

### Sample conversion, and why there is no cast

The dependency returns `i32`. `Stored`'s representation is `f32`, which carries
24 significant bits, so an arbitrary `i32` can round. The adapter accepts Bits
Allocated 8 or 16 only, so every legitimate sample lies in
`-32_768 ..= 65_535`, the union of the signed and unsigned 16-bit stored
domains. `exact_f32` converts through `i16::from` and `u16::from`, both
lossless, and refuses anything outside that union. `i32 as f32` would round
silently on exactly the values the function exists to catch, and a unit test
sweeps all 98,304 values of the union rather than sampling them.

### The redistribution condition

`openjph-core` 0.1.0's published archive carries no `LICENSE`, `LICENCE`,
`COPYING` or `NOTICE`, and crates.io reports no repository URL to obtain one
from. Its metadata declares BSD-2-Clause, which permits redistribution with
its notice conditions retained.

F-217 placed the upstream OpenJPH LICENSE from tag 0.26.3 at
`vendor/openjph-core-0.1.0/LICENSE` and copied those bytes into
`THIRD_PARTY_NOTICES`. `python3 scripts/pin_and_size_check.py
--require-redistribution` passes. No development profile runs that flag,
because `--floor`, `--sprint` and `--all` gate development and this gates
publication. Probe `pins.openjph-notice` deletes the vendor LICENSE and must
refuse. Probe `pins.openjph-notice-hash` appends a newline and must refuse on
the recorded hash.

The package's 104 `unsafe` constructs are a recorded number rather than an
invisible one. `scripts/unsafe_allowlist_check.py` refuses a vendored package
whose count moves, one with no record, and a record for a package not in the
tree. The per-file audit is in `docs/SOURCE-POLICY.md`.

## JPEG XL

PS3.5 A.4.12 gives three syntaxes. `.110` is JPEG XL Lossless, `.111` is JPEG
XL JPEG Recompression, and `.112` is JPEG XL, the general form. The adapters
live in `crates/ocelli-codec/src/jpegxl.rs` under deviation **D-28**:
`jxl-oxide` 0.12.6 renders and `jxl-render` 0.12.4 carries the grids, both
with default features off, because dicom-rs reaches this family through its
inventory registry, which section 21 says does not work on WebAssembly.

### JPEG XL JPEG Recompression

`register_jpegxl_decoders` preflights all three JPEG XL UIDs before
registering the two raster decoders and the reconstruction adapter.
The `.111` route restores an admitted original 8-bit Baseline JPEG and
passes those exact bytes to the existing baseline decoder. Baseline
JPEG colour and monochrome use the established decoder layout and
photometric conversion. The ordinary `.110` and `.112` paths continue
to render the validated JPEG XL codestream.

The pinned reconstruction providers charge every phase-one backing to
the common 128 MiB account and the applicable component bounds. Phase
two retains the JPEG charge and sizes the baseline workspace within
its 80 MiB limit. Descriptor and limit refusals
leave caller samples unchanged. A busy reconstruction slot has a typed
retry result. The exact patched dependency inventory is in the vendor
provenance records.

For remote compressed colour, the Part 10 description remains the source
of metadata and decoder input attributes. The staging route unpacks its
returned frame with the reported decoded layout. A compressed 4:2:2
object whose decoder returns RGB uses three interleaved output samples
per pixel before the existing presentation conversion. The approved
`.50` and `.111` companion pair was checked in native, WASM and the
browser against the same unchanged Part 10 sources.

### The pre-check runs before `jxl-oxide` parses anything

`crates/ocelli-codec/src/jpegxl_icc.rs` strips a container to its codestream
and refuses a header that would make the dependency allocate against its own
declaration. The measured reason is that `jxl-oxide` 0.12.6 `aux_box.rs:72`
inflates a `brob` box into an unbounded `Vec` outside the `AllocTracker`, and
`jxl-jbr` 0.2.1 `lib.rs:59` does the same for `jbrd`: a 1,129 byte container
with a compressed `brob` box measured a peak resident set of 1,095,647,232
bytes on 2026-11-06 and then decoded. So `prepare` collects the `jxlc` payload
or the `jxlp` payloads in index order and hands `jxl-oxide` that codestream
alone. No other box is copied or parsed. A container with no codestream, two
`jxlc` boxes, a `jxlc` beside `jxlp` boxes, `jxlp` boxes out of order, or
`jxlp` boxes without the last flag is refused before decode.

The header is read by the dependency's own `ImageHeader::parse`, the same
parse `try_init` runs, so there is no hand-written walk to desynchronise from
the parser it protects. A header that declares an embedded ICC profile or any
extra channel refuses with `UnsupportedPixelFormat`, and a header that cannot
be read to those fields refuses fail-closed. On the crafted streams above, a
probe that parsed the header and then read the encoded ICC size behind the
flag peaked at 2,260,992 bytes of resident set against 270,811,136 for the
unguarded parse.

### Exact stored values, and the float quantiser

`jxl-oxide`'s `ImageStream::write_to_buffer` is not used for integer output.
A 12-bit stored value would be rescaled into the full `u16` range: measured
on 2026-11-05, a ramp sample of 13 renders as 208, because 13 times 65,535
over 4,095 is 208.05. Integer grids (`I16`, `I32`) are instead read sample by
sample, range-checked against Bits Stored, and written as the stored value.
Lossless `.110` and `.112` frames therefore reproduce the synthetic source's
stored values exactly.

A float grid, which a VarDCT or XYB frame renders to, is quantised by
`quantise_lossy_sample`: `q = floor(v * (2^BitsStored - 1) + 0.5)`, clamped
to `[0, 2^BitsStored - 1]`, computed in `f64` from the `f32`. Half rounds
away from zero on a non-negative operand. A non-finite sample refuses with
`DecoderFailure` before anything is written. This is the decoder's own output
contract, because neither PS3.5 nor ISO/IEC 18181-1 assigns DICOM stored
values to a float render.

The output layout is `Interleaved` in every mode. A three-sample frame
reports `Rgb`, because `jxl-oxide` renders XYB into the declared encoding and
the colour stage applies no second conversion. One sample reports
`Preserved`.

### What is refused, and where

| Condition | Where | Error |
|-----------|-------|-------|
| Pixel Data VR other than OB | descriptor | `UnsupportedPixelFormat` |
| Pixel Representation 1 | descriptor | `UnsupportedPixelFormat` |
| Bits Allocated other than 8 or 16 | descriptor | `UnsupportedPixelFormat` |
| Orientation other than 1 | codestream header | `UnsupportedPixelFormat` |
| A float sample bit depth | codestream header | `UnsupportedPixelFormat` |
| Any extra channel (alpha, black, spot) | codestream header | `UnsupportedPixelFormat` |
| A colour encoding given as an ICC profile | codestream header | `UnsupportedPixelFormat` |
| An enum colour space other than RGB or grey | codestream header | `UnsupportedPixelFormat` |
| A PQ or HLG transfer function | codestream header | `UnsupportedPixelFormat` |
| `bits_per_sample` differing from Bits Stored | codestream header | `FrameMismatch` |
| Width or height differing from Columns or Rows | codestream header | `FrameMismatch` |
| Colour channels differing from Samples per Pixel | codestream header | `FrameMismatch` |
| Other than one keyframe | after load | `FrameMismatch` |
| A VarDCT frame under `.110` | after load | `FrameMismatch` |
| `xyb_encoded` under `.110` | codestream header | `FrameMismatch` |
| A sample outside the stored range | after render | `UnsupportedPixelFormat` |
| Bytes after the codestream, except one `0x00` pad on an odd length | after load | `TrailingData` |

Bits Allocated 24 never reaches the adapter: `FrameDesc::new` accepts only 1,
8, 16 and 32. A declared 65,535 by 65,535 frame under a 64 by 96 descriptor
is refused by the header checks before any grid is allocated.

### Lossy modular under `.110` is not detected

`.110` refuses a VarDCT frame encoding and an image header with
`xyb_encoded` set, which is what libjxl writes for its lossy routes. A lossy
modular frame, quantised squeeze with `xyb_encoded` false, is a modular
encoding the header check cannot see, and `.110` does not detect it. The
tracked `jpegxl_modular_xyb.jxl` fixture is the detected shape. Closing the
modular gap would need the frame's own quantisation evidence and is a
follow-up decision, not a silent acceptance.

### Signed samples refuse

PS3.5 8.2.15 says the JPEG XL bit stream is capable of encoding signed
values, and PS3.5 does not say how a signed sample lands in the DICOM
container. Pixel Representation 1 is refused with `UnsupportedPixelFormat`
rather than decoded through a guessed offset or a two's-complement
reinterpretation, which is the quietly wrong pixel. A follow-up story is
filed when a reference signed file exists.

### The allocation bound, and what sits outside it

Each decode builds its image with `AllocTracker::with_limit(n)` where `n` is
`ALLOC_LIMIT_NUMERATOR` times `FrameDesc::output_len()`. The numerator is the
measured worst tracked peak over the fixtures, doubled: the suite fails up to
a numerator of 12 and passes from 13, and the binding case is the 64 by 96
lossy 12-bit `jpegxl_lossy_12.jxl`, measured on 2026-11-05. A decode that
exceeds the doubled limit returns `DecoderFailure` and writes nothing.

Two bounds sit outside the tracker by measurement and are recorded in the
module documentation: the extracted codestream copy of a container, at most
the input length, and the extra channel vector the header parser grows while
it parses a header that declares them, constant bounded by the format's own
limits. Extra channels refuse in the pre-check after that parse, so the
refusal stops the `try_init` reparse, not the growth.

### The forward wasm cost, which the decode module pays

A wasm32 `cdylib` that reads a JPEG XL image and renders frame 0 through
`jxl-oxide` 0.12.6, built with the workspace release profile and no
wasm-opt, measured 940,335 bytes on 2026-11-05, against 75 bytes for an empty
`cdylib` at the same profile. F-202 linked `ocelli-codec` into the decode
module through the `decode-worker` features, so that module carries
`jxl-oxide`, `ritk-codecs` and `alloc-stdlib`, each named in
`scripts/decode_graph_check.py`'s pinned package set. The render module and
`ocelli-native` still do not reach `ocelli-codec`. `alloc-stdlib` ships no
licence file, so `ci/notices/sources.toml` pins one for it from its
repository, and the licence closure covers the decode module beside the
render module and the native tree: `scripts/licence_check.py` walks the
decode tree at the feature set `wasm-decode` builds with and ships its
packages in the same document.

## Known does not mean available

`KNOWN_TRANSFER_SYNTAXES` is the explicit thirty-five-UID catalogue. A new
`Registry` begins with every one of those UIDs accounted for: the nineteen
image syntaxes in `KnownUnavailable`, the sixteen video syntaxes in `Stream`.
The corpus surface matches the nineteen image syntaxes only, so a video syntax
is exercised by the synthetic clips of the codec's test fixtures and no corpus
row carries one. No native or compressed syntax is inferred to work
merely because its UID is common or because `ocelli-dicom` can parse its data
set.

The three capability states are:

| State | Meaning |
|-------|---------|
| `Available` | The UID is known and a decoder is registered |
| `KnownUnavailable` | The UID is known and this build has no decoder |
| `Unknown` | The UID is outside the registry's explicit catalogue |

Lookup is an exact string match. It never falls back from one UID to a related
or common syntax. Four separately configured `JpegDecoder` values retain that
exact UID at decode time. This is required because `Decoder::decode` receives
no transfer-syntax argument and `.70` must enforce selection value 1 rather
than accept every process-14 codestream.

## Atomic registration

One decoder may declare several UIDs. `Registry::register` preflights the
complete declaration before changing the decoder map. It refuses:

- a decoder with no declared UID
- an empty UID
- a UID repeated by the same decoder
- a UID outside the known catalogue
- a UID already owned by another decoder

Every refusal leaves all mappings unchanged. Deviation D-19 records why this
differs from HLD section 21's example, whose `HashMap::insert` silently replaces
an existing decoder. Registration order therefore cannot change which decoder
runs for an already available UID.

The public `register_jpeg_decoders` helper preflights all four exact JPEG UIDs
before its first insertion. A collision on `.51`, `.57`, or `.70` therefore
cannot leave an earlier JPEG capability partially registered.

`register_native_and_rle_decoders` applies the same all-or-nothing preflight to
Implicit VR Little Endian, Explicit VR Little Endian, Explicit VR Big Endian,
and RLE Lossless. Deflated Explicit VR Little Endian is intentionally absent.
Its compressed stream wraps the data set rather than one frame and remains an
`ocelli-dicom` ingest responsibility. It therefore remains
`KnownUnavailable` in the frame registry even when all F-025 adapters are
registered. `register_jpegxl_decoders` preflights all three JPEG XL UIDs the
same way and registers the raster and reconstruction providers.
`crates/ocelli-codec/tests/registry.rs` asserts thirty-five known syntaxes.
Eighteen of the nineteen image syntaxes have a frame decoder. Deflated
Explicit VR Little Endian is handled by the Part 10 parser. The sixteen
video syntaxes report `Capability::Stream`.

## Frame description and output ownership

`FrameDescInput` names every field before validation so adjacent DICOM integer
fields cannot be swapped as positional constructor arguments. `FrameDesc`
retains rows, columns, samples per pixel, Bits Allocated, Bits Stored, High Bit,
Pixel Representation, and Photometric Interpretation.

Rows and Columns are `u16`, matching their DICOM PS3.6 `US` value
representations. They are not widened to manufacture host-only test inputs.

Construction refuses zero dimensions, sample containers other than 1, 8, 16,
or 32 bits, Bits Stored outside its container, High Bit other than Bits Stored
minus one, and an output byte length that cannot be represented on the target.
The High Bit equality is required by DICOM PS3.3 C.7.6.3.3. The validated byte
length is compared with the caller's output slice before the decoder is called.
This is size validation, not pixel arithmetic. Stored-bit unpacking remains
owned by later codec and pixel stories.

`FrameDesc` also retains typed `PixelDataVr::Ob` or `PixelDataVr::Ow` evidence.
The native adapter uses it to distinguish byte-order-insensitive OB bytes from
physical 16-bit OW words. Encapsulated RLE and JPEG accept OB only.

The immutable `FrameDesc` and `Result<(), CodecError>` return cannot report a
colour interpretation or sample layout changed by a decoder.
`DecodePhotometricInterpretation` and `DecodeSampleLayout` are the typed output
descriptions for those facts. Raw decoding reports `Preserved` layout. RLE and
JPEG report `Interleaved`. JPEG also reports `Rgb` after its dependency
converts a three-sample colour codestream, and since F-239 the two JPEG 2000
adapters report `Rgb` for `YBR_RCT` and `YBR_ICT` descriptors, which PS3.5
8.2.4 makes the two codes that name the codestream's own transform. Registry
forwards both queries by exact UID. This reports conversions for a future
pixel-stage consumer but does not enforce their use.

**The decoded output length is the decoder's fact**, by the operator's answer
to F-239 question 1. `Decoder::decoded_output_len` defaults to
`FrameDesc::output_len`, the container's own
`Rows * Columns * Samples per Pixel * Bits Allocated / 8`, and
`Registry::decode` checks the caller's buffer against the selected decoder's
answer. The raw decoder overrides it for native `YBR_FULL_422` and
`YBR_PARTIAL_422`, whose stored sample count is two of the frame's three
samples per pixel (PS3.3 C.7.6.3.1.2 stores each pixel pair as `Y1 Y2 Cb
Cr`), so a native 4:2:2 frame is four bytes for a two-pixel frame and not
six. The stored count also sizes `frame_bits`, so a complete native Value and
each of its frames are sized by what is stored rather than by Samples per
Pixel. An odd Columns on such a frame is refused as `FrameMismatch`, because
a pixel pair has no partner and PS3.3 names no rule that joins it across
rows. The production callers that size a buffer from the container length
move to the query with the viewer part of the story.

## Native Pixel Data normalization

Each native UID has a separate raw decoder value because the decode call does
not receive the selected UID. Implicit VR Little Endian requires Pixel Data VR
OW. Explicit VR Little Endian and Explicit VR Big Endian retain the legal
eight-bit OB option. OB bytes are copied in source order under explicit native
syntaxes. OW is a sequence of physical 16-bit words, so the big-endian decoder
swaps the two bytes of every complete word. This rule also applies when Bits
Allocated is 8 or 32. It does not swap a complete 32-bit sample as one integer.

`Decoder::decode` receives exactly one logical frame. It validates the exact
logical source and output lengths, but does not infer complete-Value padding
from that frame. Direct OB decode copies the logical frame bytes. Direct
big-endian OW decode normalizes complete physical words when the caller has
already isolated a frame on a word boundary. It refuses an odd logical source
length because those bytes cannot represent complete physical OW words. Such
a frame must use `NativeFrameIndex`. OB with more than eight allocated bits is
refused because it cannot carry the required word-order evidence.

`NativeFrameIndex` is the fallible owner for a complete native Pixel Data
Value. Construction through the exact-UID `RawDecoder` requires a positive
Number of Frames, validates the descriptor once, and records only checked
frame count, bit stride, Value Representation, and byte order evidence. The
complete OB Value is rounded to even length and its necessary trailing byte
must be NULL. The complete OW Value must contain whole physical 16-bit words,
but bits and bytes outside the final Pixel Cell are insignificant and need not
be zero.

Native frames are concatenated without per-frame padding. Frame extraction
therefore uses the checked global bit offset into the complete Value. Pixel
Cells are read least-significant bit first, including when a later one-bit
frame starts in the middle of a byte or word. Big-endian OW byte mapping is
applied at the Value word boundary before each requested frame is repacked as
canonical little-endian output. Construction and frame decode allocate
nothing. An out-of-range frame, wrong output length, or invalid complete Value
is refused before any caller output byte is changed.

## RLE validation and output

RLE Lossless parses the fixed 64-byte little-endian header and requires exactly
one segment for every sample byte plane. Used offsets begin at 64, are even,
strictly increase, and stay within source bounds. Unused offsets are zero.
Segments are ordered most-significant byte plane first for each sample.

The stateless decoder makes two allocation-free PackBits passes. The first
validates every row, run, decoded byte count, segment boundary, and physical
pad without writing. The second repeats the proven traversal and writes
interleaved pixels in canonical little-endian sample order. A run may not cross
an image row. Control byte `0x80` is a legal zero-output operation. A segment
whose semantic stream length is odd has exactly one trailing zero pad, while
an even semantic stream has none. Truncated runs, surplus output, bad padding,
and trailing compressed bytes are structural refusals that preserve caller
output.

The decoder also enforces PS3.5 Table 8.2.2-1 before parsing input.
MONOCHROME1 and MONOCHROME2 require one sample. PALETTE COLOR requires one
unsigned sample. RGB and YBR_FULL accept either eight-bit or sixteen-bit
samples, requiring three unsigned samples in both cases. Other Photometric
Interpretation, Samples per Pixel, Bits Allocated, and Pixel Representation
combinations are `UnsupportedPixelFormat`.

Eight-bit and sixteen-bit RLE are supported. One-bit RLE is explicitly
`UnsupportedPixelFormat` because the current RLE output contract reports
byte-interleaved samples and has no typed bit-packed layout. Thirty-two-bit RLE
is also explicitly unsupported, matching the standard photometric RLE
container scope.

## JPEG validation and output

The adapter parses enough JPEG marker structure to validate the boundary
before invoking either dependency. It requires one SOI, a complete SOF and
SOS, and one terminal EOI. DICOM PS3.5 A.4 requires even-length Fragment Item
Values and permits ISO 10918-1 FF fill before a marker so EOI ends on an even
boundary. It also permits the single trailing NULL needed after EOI when the
compressed stream is odd length. The adapter accepts both forms, removes an
external NULL before dependency decode, and rejects excess or non-padding
trailing data. SOF width, height, component count, sample precision, process
marker, and DICOM container width must match the validated `FrameDesc`. `.50`
accepts SOF0 at eight bits, `.51` accepts SOF1 at eight or twelve bits, `.57`
accepts lossless SOF3, and `.70` additionally requires predictor selection
value 1 in every scan.

`jpeg-decoder` 0.3.2 handles `.50`, eight-bit process 2 for `.51`, `.57`, and
`.70`. The adapter validates the dependency's dimensions, coding process,
pixel format, and exact output length. Sixteen-bit grayscale samples are
normalized to DICOM little-endian containers on a big-endian target before
the atomic copy.

`oxideav-mjpeg` 0.1.8 handles twelve-bit process 4 for `.51`. Version 0.1.8's documented
standalone entry point is not public in its published source, so the adapter
uses the operator-approved `registry` feature and its public
`registry::make_decoder` route. The lockfile resolves `oxideav-core` 0.1.35.
The twelve-bit `.51` route accepts only one-component frames in sixteen-bit
containers because that public result does not expose a pixel format and
returns colour as multiple YUV planes. Eight-bit process 2 supports both
grayscale and packed RGB through `jpeg-decoder`. Claiming twelve-bit colour
availability without a typed planar contract would be false.

The two dependencies allocate owned decode output. The `.51` route also must
copy the compressed input into `oxideav-core::Packet`. The adapter validates
the final plane count, stride, and exact byte length, moves the owned plane
storage out where possible, and copies into `out` only after all work succeeds.
Every refusal and dependency failure leaves every caller-buffer byte unchanged.

The published `oxideav-mjpeg` source contains no unsafe code. Its public route
expands the graph to `oxideav-core` 0.1.35, whose arena support contains eleven
audited unsafe sites, four unsafe implementations and seven unsafe blocks.
The audit matches whole-word `unsafe` over every `*.rs` file below the exact
published package's `src/` directory. That is external dependency code, not
repository unsafe. Both packages carry MIT licence files and metadata.

The checked byte-length calculation first multiplies the conforming DICOM
fields in `u64`, then converts the result to the target length type. Production
instantiates it as `usize`. A host unit test instantiates the identical helper
as `u32` and proves that maximum conforming `US` dimensions overflow a 32-bit
output length while the one-byte form remains representable.

## Dispatch failures

`CodecError::UnknownTransferSyntax` and `KnownUnavailable` preserve the
capability distinction at dispatch. `OutputLength` is returned before a
decoder sees a wrongly sized destination. Concrete adapters additionally
distinguish an invalid codestream, excess or non-padding trailing data, frame
metadata mismatch, unsupported pixel format, and dependency decode failure.
Dispatch propagates these results unchanged.

Error text contains no source bytes, metadata values, paths, or identifiers.

## Worker and tier boundary

The registry is used by decode workers. HLD section 24 says those workers never
touch the GPU, so rendering tiers A, B, and C do not select different registry
behavior. `ocelli-codec` imports neither `wgpu` nor `wasm-bindgen`, and it uses
no unsafe code.

The browser's decode route reaches the registry from the folder viewer's
decode worker. F-202's `StagedDecode` in `crates/ocelli-wasm/src/remote.rs`,
compiled into the decode module by the `decode-worker` feature, stages the
transferred body, runs the bounded parse once at stage time and decodes each
requested frame through a registry built from the same six registrations the
native preview builds, so a
transfer syntax the decode module's graph does not carry is refused with the
route's own `unsupported-syntax` code.

JPEG 2000, JPEG-LS, HTJ2K and JPEG XL are registered, the last with `.111`
left known and unavailable. The sections above are their contracts. A known
UID with no adapter remains `KnownUnavailable`. The folder viewer's
`codecs()` in `examples/folder-viewer/src/preview.rs` registers all six
families, and its preview draws monochrome frames only: a three-sample frame
is refused `NotMonochrome` before decode, and a decoder that reports `Rgb`
output is refused the same way.

## Evidence and measurement boundary

Synthetic fixtures contain no patient data. Lossless process 14 and SV1 decode
four hand-computed unsigned twelve-bit extrema exactly in DICOM little-endian
containers. The `.51` codestream is extracted from the deterministic synthetic
corpus row and compared with native samples independently decoded by DCMTK.
It satisfies HLD section 25.1's fixed mono16 predicate. The baseline fixture
is the deterministic synthetic corpus codestream and computes per-channel
class-two statistics against its native RGB reference as D-16 requires. An
eight-bit SOF1 process-2 fixture is independently decoded by DCMTK and likewise
fixes its class-two statistics as test evidence. The odd-length hand-computed
lossless fixture proves both legal A.4 padding forms. Refusal fixtures cover
truncation, excess or non-padding trailing data, dimension and precision
mismatch, wrong SV1 predictor, wrong output length, and dependency failure
with an unchanged caller buffer.

F-025 fixtures hand-compute native word order and RLE PackBits output. They
cover distinct 8-bit big-endian OB and OW Values, 32-bit OW word order, signed
containers retained as bytes, two-row literal and repeat runs, legal `0x80`,
six-plane RGB16 and YBR_FULL16 interleaving, row boundaries, exact segment
padding, malformed headers and runs, and permanent one-bit and 32-bit RLE
refusal. The ignored
corpus integration test compares native little endian, native big endian, RLE,
and Deflate rows against one synthetic native truth. It also proves Deflate
selects `DispatchPath::DeflatedExplicitVrLittleEndian` while the frame registry
reports `KnownUnavailable`.

The `decode.frame` benchmark begins at one real `Decoder::decode` call and ends
when that call returns. Its first runner uses the release `.51` adapter over
the 96 by 64 synthetic corpus frame. Process startup, fixture setup, decoder
construction, and caller output allocation are excluded. Allocation performed
inside `Decoder::decode` remains included because removing it would move the
specified boundary.

## Video streams, F-241

The sixteen video transfer syntaxes are the registry's `Capability::Stream`
partition. `codec_for_transfer_syntax` in `crates/ocelli-codec/src/video/mod.rs`
maps the four MPEG-2 UIDs, `.100`, `.100.1`, `.101` and `.101.1`, to
`VideoCodec::Mpeg2`, the ten H.264 UIDs, `.102` through `.106` each with its
`.1` variant, to `VideoCodec::H264`, and `.107` and `.108` to
`VideoCodec::H265`. Anything else is `None`. The mapping is exact, like the
frame registry's, and never falls back to a related UID.

`demux(input, codec)` turns one video stream into a `SampleTable`. It detects
the container from the bytes alone: an MP4 first box among `ftyp`, `moov`,
`mdat`, `free`, `skip`, `wide`, `pdin`, `styp` and `uuid`, a transport stream
by the 0x47 sync byte on the first two packets, a program stream by the
H.222.0 start codes 0xBA and 0xBB, bare PES by the stream_id range from 0xBC,
and a stream that opens with 0xB9, the `MPEG_program_end_code`, refused as
`Malformed`. A 0xB3 sequence header is the bare MPEG-2 elementary stream,
`Mpeg2Es`, for an MPEG-2 codec and `CodecMismatch` otherwise. An Annex B
start-code stream needs a NAL header whose `forbidden_zero_bit` is 0 and a
non-MPEG-2 codec, and anything else is `UnknownContainer`. Annex B and
MPEG-2 ES share `annexb::demux`, and each of the other containers has its own
demuxer in the same `video` module, and a stream the container rules refuse
is refused by name, with a `VideoError` naming the structure, before
any sample is built. The `SampleTable` answers `container`, `samples`,
`timescale`, `codec_config` and `sample_data`. Every MP4 box body is read
from its own range, so no table reads past its box end. A transport stream's
samples are read from the elementary stream reassembled from its packets, and
every other container's are read from the input bytes.
`sample_head` reads one sample's own NAL
units and answers `starts_decode`, an H.264 IDR, nal_unit_type 5, or an HEVC
IRAP picture, 16 to 23, as the stream's own fact beside the container's
`stss`, and seek uses `starts_decode`, never `stss`.

Decode is split by codec and consumer. F-242's `Mpeg2Session` handles
MPEG-2. The macOS folder viewer uses hardware VideoToolbox for eligible
H.264 and HEVC, and the Linux folder viewer uses direct VA-API VLD on the
render node for the same codecs. Each prepared source owns the decoder, the
decode-order index and a bounded queue of retained surfaces. The source
checks the coded and visible dimensions against the stream and checks the
output timestamp before copying a surface. The Linux adapter allocates one
surface pool sized to the stream's reference or DPB count plus the current
picture, reuses one linear NV12 readback image, and accounts every live
backing byte once, pool plus readback, so admission covers what is really
allocated rather than one surface. The browser library and the folder
viewer's portable route use WebCodecs `VideoDecoder` in a worker. The
same Rust demuxer and `ColorTransform::map_video_planes` serve both routes.
The bridge and the Wasm 4:2:0 conversion entry live in the `video-worker`
module. Its budget and the shipped decoder graphs are in
`docs/lld/build-targets.md`.

The decoded planes' comparison against an independent decoder is
`packages/core/browser/video.mjs`, the library video consumer in a real
Chrome. It runs the identity fixtures beside the demux tests, whose gold
`crates/ocelli-codec/tests/fixtures/video/identity/identity_gold.json` is
generated by `generate_identity.py` from ffmpeg's decode, and compares the
worker's decoded planes against the gold's per-frame digests byte for byte,
hashed in the worker where the pixels are. The suite's own reader is written
from the generator's paragraph, never from the production demuxer or
converter. H.264 and HEVC define decoder output exactly, so a conforming
decoder has no tolerance: a mismatch is investigated, never tolerated. The
suite needs Chrome stable through Playwright's `channel: 'chrome'`, because
the repository's bundled Chromium has no H.264, and it fails loudly when the
built module or the browser is missing rather than reading as skipped.

### H.264 and HEVC playback observations

On 2026-12-04, Safari 27.0.1 (22625.1.29.11.28) ran the release folder
viewer from `81a797b0` on the F-216 Mac. The 60-frame synthetic HEVC Main
MP4 displayed a frame, advanced during playback and displayed frame 32
after pausing and seeking. The HEVC Main MPEG-TS displayed frame 33 after
seeking. These are manual playback and seek observations.

That portable viewer refused both Main 10 inputs after the decoder returned
8-bit output for Bits Stored 10. The macOS route subsequently displayed all
60 shuffled Main 10 identities in each container and retained independent
frames in two cells. Native P010 preserves the ten significant bits through
conversion. S50 still needs to verify Main 10 frame identity in the browser library.
Browsers on the measured host supplied no readable ten-bit planes.

On Chrome 158.0.8127.108, the browser library matched all 240 AVC and HEVC
Main frames from the MP4 and TS fixtures to the independent FFmpeg Y, Cb
and Cr plane digests. Its worker-owned canvas also presented all 240
shuffled sample identities. The wrong-frame and changed-plane controls
both failed as intended.

## MPEG-2 video, normative preparation (F-242)

This section is preparation, recorded on 2026-11-19, before any decoder code
exists. It does for F-242's AC14 what the plan asks: it verifies the plan's
recalled clause numbering against the primary ITU sources and it records
hand-worked fixture expectations for inverse quantisation, mismatch control, the
`f64` separable IDCT, half-sample rounding, and the program stream and PES
headers. When it was written no decoder was available and the four MPEG-2
transfer syntaxes were refused by name. Step 7, "The targets, step 7" below,
replaces that refusal in the folder viewer. An independent review returned four defects and three smells on
the first pass of this section, and this revision corrects all seven in place
against the same primary sources and freshly worked arithmetic.

### Editions read

Both in-force editions are payment-only at ITU, so the verification began
against the freely served superseded editions, and the page numbers are those
editions'. The clause numbers, which are the load-bearing part for AC14, are
quoted with them.

| Source | Edition read | In force | URL read |
|--------|-------------|----------|----------|
| ITU-T H.262 | 02/2000, superseded | 02/2012 with Amd.1 (2013), payment-only | `https://www.itu.int/rec/dologin_pub.asp?lang=e&id=T-REC-H.262-200002-S!!PDF-E&type=items` |
| ITU-T H.262 | 02/2012, Amd.4 prepublished text, which carries the full consolidated third edition | 02/2012 with Amd.1 (2013), payment-only | `https://www.itu.int/rec/dologin_pub.asp?lang=e&id=T-REC-H.262-201202-T!Amd4!PDF-E&type=items` |
| ITU-T H.222.0 | 08/2023, v9, superseded | 04/25, payment-only | `https://www.itu.int/rec/dologin_pub.asp?lang=e&id=T-REC-H.222.0-202308-S!!PDF-E&type=items` |

Both superseded PDFs were downloaded 2026-11-19 and read with `pdftotext`, and
the H.262 Amd.4 (02/2012) prepublished PDF, which is served free and carries
the consolidated in-force third edition text, was read on 2026-11-24 by
F-242 AC14's independent reviewer, `.claude/reviews/F-242-AC14-review.md`.
No implementation
source was opened, and libmpeg2 and FFmpeg's decoder source stay read-blocked per
`docs/SOURCE-POLICY.md`. That review closed the 02/2012 reconciliation: no
clause, table or figure the clauses below rely on is renumbered between the
two H.262 editions. The content differences that touch what this decoder
reads are five, and every verdict below stands against 02/2000 with the
02/2012 text now checked beside it:

1. Annex A. 02/2000 has the saturated integer IDCT and requirements 1 to 5,
   requirement 2 being conformance to IEEE Std 1180-1990. 02/2012 keeps the
   real-number and integer-number IDCT definitions, drops the saturated form
   and requirements 1 to 5, and requires instead that the IDCT conform to
   all requirements specified in ISO/IEC 23002-1 and its Annexes A and B.
   Nobody on the project has read that payment-only ISO standard, so
   conformance to it is open evidence, recorded in the IDCT section below.
2. Table 8-3 names `0010` HighP, which 02/2000 reserved. Tables 8-8, 8-11
   and 8-12 gain a HighP column.
3. Tables 6-7, 6-8 and 6-9 gain code points and revised informative names,
   Table 6-9 value 1 is now 0.2126, 0.7152, 0.0722, and value 8 is now
   YCgCo, which 02/2000 reserved. The Y, Cb, Cr formulae gain a clamp to 0
   to 255. The 6.3.6 sentence that an absent sequence display extension
   leaves the matrix "implicitly defined by the application" is unchanged.
4. The picture header loop payload is now `content_description_data()`, 8
   bits per round with every ninth bit 1, where 02/2000 had
   `extra_information_picture`. The bit layout is unchanged.
5. The 7.6.3.1 sentence that the [low:high] restriction does not apply to
   the scaled dual-prime vectors is present in both editions.

The printed page numbers below are 02/2000 pages and do not hold in 02/2012.
The one in-force component still unread is H.262 Amd.1 (03/2013), and the
in-force H.222.0 (04/2025) was not read either, both payment-only at ITU. In
H.262 (02/2000) the printed page is the PDF page minus 13, in H.222.0
(08/2023) it is the PDF page minus 22.

### Clause numbering, the plan's recall against H.262 (02/2000)

| The plan recalled | What the source has | Page |
|-------------------|---------------------|------|
| clause 6, syntax and semantics of the sequence, extensions, GOP, picture, slices, macroblocks | Confirmed as 6.2 (syntax) and 6.3 (semantics). Sequence header 6.3.3, sequence extension 6.3.5, display extension 6.3.6, GOP header 6.3.8, picture header 6.3.9, picture coding extension 6.3.10, quant matrix extension syntax 6.2.3.2 and semantics 6.3.11, slice 6.3.16, macroblock 6.3.17 | PDF pp. 24-73 |
| clause 7.2 and Annex B, Tables B-1 to B-15 | 7.2 confirmed. Correction: Annex B carries tables B.1 to B.16. Table B.16 is the escape run and level table, which escape-coded coefficients need | Annex B, PDF pp. 134-150 |
| clause 7.3, the zigzag and alternate scans | 7.3 "Inverse scan", Figure 7-2 zigzag, Figure 7-3 alternate, selected by `alternate_scan` | 7.3 printed p. 64, Figures 7-2 and 7-3 printed p. 65 |
| clause 7.4, inverse quantisation, saturation to -2048 ..= 2047, mismatch on coefficient 63 | Confirmed. 7.4.1 intra DC, 7.4.2 weighting matrices and quantiser scale, 7.4.2.3 reconstruction formula, 7.4.3 saturation, 7.4.4 mismatch control on F[7][7], 7.4.5 summary pseudocode | printed pp. 66-69 |
| clause 7.5 and Annex A, the IDCT definition and accuracy | Confirmed. 7.5 "Inverse DCT", Annex A normative | 7.5 printed p. 69, Annex A printed pp. 119-120 |
| clause 7.6, motion compensation, half-sample interpolation with its rounding | Confirmed. Half-sample interpolation is 7.6.4 "Forming predictions", combination 7.6.7, the final add 7.6.8 | 7.6.4 printed pp. 79-80 |
| clause 8, Main profile and the Main and High levels | Confirmed, clause 8 "Profiles and levels" | PDF p. 119 |

One recall correction stands, the Annex B table count. Everything else matched.

### The division operators everything below turns on

Clause 4.1 (PDF p. 21) defines three operators. On `/`: "Integer division with
truncation of the result toward zero". On `//`: "Integer division with rounding to
the nearest integer", halves away from zero. `DIV` truncates toward minus infinity.
The inverse quantisation formula uses `/` (its NOTE says so), and the prediction
averages use `//`.

### Clause 6, syntax and semantics, H.262 (02/2000)

Transcribed for the header parsing that exists, the slice and macroblock
parsing of later slices, and the range checks the plan's refusals name. Every
structure below carries its clause number and printed page. In this edition
the printed page is the PDF page minus 13, as the editions table above records.

Syntax, clause 6.2.

```text
6.2.2.1 sequence_header(), printed p. 23
  sequence_header_code                    32    bslbf   0x000001B3, 6.3.3
  horizontal_size_value                   12    uimsbf
  vertical_size_value                     12    uimsbf
  aspect_ratio_information                 4    uimsbf  Table 6-3
  frame_rate_code                          4    uimsbf  Table 6-4
  bit_rate_value                          18    uimsbf
  marker_bit                               1    bslbf
  vbv_buffer_size_value                   10    uimsbf
  constrained_parameters_flag              1    bslbf
  load_intra_quantiser_matrix              1    uimsbf
  if (load_intra_quantiser_matrix)
      intra_quantiser_matrix[64]           8*64  uimsbf
  load_non_intra_quantiser_matrix          1    uimsbf
  if (load_non_intra_quantiser_matrix)
      non_intra_quantiser_matrix[64]       8*64  uimsbf
  next_start_code()

6.2.2.3 sequence_extension(), printed p. 25
  extension_start_code                    32    bslbf
  extension_start_code_identifier          4    uimsbf  0001, Table 6-2
  profile_and_level_indication             8    uimsbf  clause 8
  progressive_sequence                     1    uimsbf
  chroma_format                            2    uimsbf  Table 6-5: 00 reserved, 01 4:2:0, 10 4:2:2, 11 4:4:4
  horizontal_size_extension                2    uimsbf
  vertical_size_extension                  2    uimsbf
  bit_rate_extension                      12    uimsbf
  marker_bit                               1    bslbf
  vbv_buffer_size_extension                8    uimsbf
  low_delay                                1    uimsbf
  frame_rate_extension_n                   2    uimsbf
  frame_rate_extension_d                   5    uimsbf
  next_start_code()

6.2.2.4 sequence_display_extension(), printed p. 26
  extension_start_code_identifier          4    uimsbf  0010
  video_format                             3    uimsbf
  colour_description                       1    uimsbf
  if (colour_description) {
      colour_primaries                     8    uimsbf
      transfer_characteristics             8    uimsbf
      matrix_coefficients                  8    uimsbf
  }
  display_horizontal_size                 14    uimsbf
  marker_bit                               1    bslbf
  display_vertical_size                   14    uimsbf
  next_start_code()

6.2.2.6 group_of_pictures_header(), printed p. 27
  group_start_code                        32    bslbf   0x000001B8, 6.3.8
  time_code                               25    uimsbf  Table 6-11, p. 46
  closed_gop                               1    uimsbf
  broken_link                              1    uimsbf
  next_start_code()

6.2.3 picture_header(), printed p. 27
  picture_start_code                      32    bslbf   0x00000100, 6.3.9
  temporal_reference                      10    uimsbf
  picture_coding_type                      3    uimsbf  Table 6-12, p. 47
  vbv_delay                               16    uimsbf
  if (picture_coding_type == 2 || == 3) {
      full_pel_forward_vector              1    bslbf   shall be 0, 6.3.10 p. 48
      forward_f_code                       3    bslbf   shall be '111'
  }
  if (picture_coding_type == 3) {
      full_pel_backward_vector             1    bslbf   shall be 0
      backward_f_code                      3    bslbf   shall be '111'
  }
  while (nextbits() == '1') {
      extra_bit_picture                    1    uimsbf
      extra_information_picture            8    uimsbf
  }
  extra_bit_picture (value '0')            1    uimsbf
  next_start_code()

6.2.3.1 picture_coding_extension(), printed p. 28
  extension_start_code                    32    bslbf
  extension_start_code_identifier          4    uimsbf  1000, Table 6-2
  f_code[0][0] forward horizontal          4    uimsbf
  f_code[0][1] forward vertical            4    uimsbf
  f_code[1][0] backward horizontal         4    uimsbf
  f_code[1][1] backward vertical           4    uimsbf
  intra_dc_precision                       2    uimsbf  Table 6-13, p. 49
  picture_structure                        2    uimsbf  Table 6-14, p. 49
  top_field_first                          1    uimsbf
  frame_pred_frame_dct                     1    uimsbf
  concealment_motion_vectors               1    uimsbf
  q_scale_type                             1    uimsbf
  intra_vlc_format                         1    uimsbf
  alternate_scan                           1    uimsbf
  repeat_first_field                       1    uimsbf
  chroma_420_type                          1    uimsbf
  progressive_frame                        1    uimsbf
  composite_display_flag                   1    uimsbf
  if (composite_display_flag) {
      v_axis                               1    uimsbf
      field_sequence                       3    uimsbf
      sub_carrier                          1    uimsbf
      burst_amplitude                      7    uimsbf
      sub_carrier_phase                    8    uimsbf
  }
  next_start_code()

6.2.3.2 quant_matrix_extension(), printed p. 29
  extension_start_code_identifier          4    uimsbf  0011, Table 6-2 p. 37
  load_intra_quantiser_matrix              1    uimsbf
  if (load_intra_quantiser_matrix)
      intra_quantiser_matrix[64]           8*64  uimsbf
  load_non_intra_quantiser_matrix          1    uimsbf
  if (load_non_intra_quantiser_matrix)
      non_intra_quantiser_matrix[64]       8*64  uimsbf
  load_chroma_intra_quantiser_matrix       1    uimsbf
  if (load_chroma_intra_quantiser_matrix)
      chroma_intra_quantiser_matrix[64]    8*64  uimsbf
  load_chroma_non_intra_quantiser_matrix   1    uimsbf
  if (load_chroma_non_intra_quantiser_matrix)
      chroma_non_intra_quantiser_matrix[64] 8*64 uimsbf
  next_start_code()

6.2.4 slice(), printed p. 32
  slice_start_code                        32    bslbf   0x000001 + slice_vertical_position, 6.3.16
  if (vertical_size > 2800)
      slice_vertical_position_extension    3    uimsbf
  if (sequence_scalable_extension present
          && scalable_mode == data partitioning)
      priority_breakpoint                  7    uimsbf
  quantiser_scale_code                     5    uimsbf
  if (nextbits() == '1') {
      slice_extension_flag                 1    bslbf
      intra_slice                          1    uimsbf
      slice_picture_id_enable              1    uimsbf
      slice_picture_id                     6    uimbsbf (as printed)
      while (nextbits() == '1') {
          extra_bit_slice                  1    uimsbf
          extra_information_slice          8    uimsbf
      }
  }
  extra_bit_slice (value '0')              1    uimsbf
  do { macroblock() }
      while (nextbits() != '000 0000 0000 0000 0000 0000')
  next_start_code()

6.2.5 macroblock(), printed p. 33
  while (nextbits() == '0000 0001 000')
      macroblock_escape                    11    bslbf
  macroblock_address_increment             1-11  vlclbf  Table B.1
  macroblock_modes()                               6.2.5.1
  if (macroblock_quant)
      quantiser_scale_code                 5    uimsbf
  if (macroblock_motion_forward ||
          (macroblock_intra && concealment_motion_vectors))
      motion_vectors(0)                            6.2.5.2
  if (macroblock_motion_backward)
      motion_vectors(1)
  if (macroblock_intra && concealment_motion_vectors)
      marker_bit                           1    bslbf
  if (macroblock_pattern)
      coded_block_pattern()                        6.2.5.3
  for (i = 0; i < block_count; i++)
      block(i)                                     6.2.6

6.2.5.1 macroblock_modes(), printed p. 34
  macroblock_type                          1-9   vlclbf  Tables B.2 to B.8
  if (spatial_temporal_weight_code_flag == 1
          && spatial_temporal_weight_code_table_index != '00')
      spatial_temporal_weight_code         2    uimsbf
  if (macroblock_motion_forward || macroblock_motion_backward) {
      if (picture_structure == 'frame') {
          if (frame_pred_frame_dct == 0)
              frame_motion_type             2    uimsbf  Table 6-17, p. 57
      } else {
              field_motion_type             2    uimsbf  Table 6-18, p. 58
      }
  }
  if (picture_structure == frame picture
          && frame_pred_frame_dct == 0
          && (macroblock_intra || macroblock_pattern))
      dct_type                             1    uimsbf

6.2.5.2 motion_vectors(s), printed p. 34
  if (motion_vector_count == 1) {
      if ((mv_format == field) && (dmv != 1))
          motion_vertical_field_select[0][s] 1  uimsbf
      motion_vector(0, s)                            6.2.5.2.1
  } else {
      motion_vertical_field_select[0][s]    1    uimsbf
      motion_vector(0, s)
      motion_vertical_field_select[1][s]    1    uimsbf
      motion_vector(1, s)
  }

6.2.5.2.1 motion_vector(r, s), printed p. 35
  motion_code[r][s][0]                     1-11  vlclbf  Table B.10
  if ((f_code[s][0] != 1) && (motion_code[r][s][0] != 0))
      motion_residual[r][s][0]             1-8   uimsbf  r_size = f_code[s][t] - 1, 6.3.17.3 p. 58
  if (dmv == 1)
      dmvector[0]                          1-2   vlclbf  Table B.11
  motion_code[r][s][1]                     1-11  vlclbf
  if ((f_code[s][1] != 1) && (motion_code[r][s][1] != 0))
      motion_residual[r][s][1]             1-8   uimsbf
  if (dmv == 1)
      dmvector[1]                          1-2   vlclbf

6.2.5.3 coded_block_pattern(), printed p. 35
  coded_block_pattern_420                  3-9   vlclbf  Table B.9
  if (chroma_format == 4:2:2)
      coded_block_pattern_1                2    uimsbf
  if (chroma_format == 4:4:4)
      coded_block_pattern_2                6    uimsbf

6.2.6 block(i), printed p. 36
  if (pattern_code[i]) {
      if (macroblock_intra) {
          if (i < 4) {
              dct_dc_size_luminance         2-9   vlclbf  Table B.12
              if (dct_dc_size_luminance != 0)
                  dct_dc_differential       1-11  uimsbf
          } else {
              dct_dc_size_chrominance       2-10  vlclbf  Table B.13
              if (dct_dc_size_chrominance != 0)
                  dct_dc_differential       1-11  uimsbf
          }
      } else {
          First DCT coefficient           2-24  vlclbf  7.2.2.2, B.14 modified
      }
      while (nextbits() != End of block)
          Subsequent DCT coefficients     3-24  vlclbf  7.2.2
      End of block                        2 or 4 vlclbf
  }
```

Table 6-2, extension_start_code_identifier codes, printed p. 37: 0001
Sequence Extension ID, 0010 Sequence Display Extension ID, 0011 Quant Matrix
Extension ID, 0100 Copyright Extension ID, 0101 Sequence Scalable Extension
ID, 0111 Picture Display Extension ID, 1000 Picture Coding Extension ID, 1001
Picture Spatial Scalable Extension ID, 1010 Picture Temporal Scalable
Extension ID, 1011 Camera Parameters Extension ID, 1100 ITU-T extension ID,
the rest reserved. A reserved extension makes the decoder discard all
subsequent data until the next start code.

Semantic rules of 6.3.1, printed pp. 36 to 37, that the access unit splitter
relies on: a first sequence_header not followed by a sequence_extension makes
the stream ISO/IEC 11172-2. Every later sequence_header shall be followed by a
sequence_extension. A sequence_extension occurs only immediately after a
sequence_header. When a sequence_extension occurs, every picture_header shall
be followed immediately by a picture_coding_extension. A picture_coding_extension
occurs only immediately after a picture_header. The first coded frame after a
group_of_pictures_header shall be a coded I-frame.

The structure around a picture's slices, transcribed from the printed pages
for the picture layer's start code handling.

```text
5.2.3 next_start_code(), printed p. 10
  while ( !bytealigned() )
      zero_bit                                 1     '0'
  while ( nextbits() != '0000 0000 0000 0000 0000 0001' )
      zero_byte                                8     '0000 0000'

6.2.2 video_sequence(), printed p. 22, the picture loop
  picture_header()
  picture_coding_extension()
  extensions_and_user_data( 2 )
  picture_data()

6.2.2.2 extension_and_user_data( i ), printed p. 23
  while ( ( nextbits() == extension_start_code ) ||
          ( nextbits() == user_data_start_code ) ) {
      if ( ( i != 1 ) && ( nextbits() == extension_start_code ) )
          extension_data( i )
      if ( nextbits() == user_data_start_code )
          user_data()
  }

6.2.2.2.2 user_data(), printed p. 25
  user_data_start_code                        32    bslbf   0x000001B2
  while ( nextbits() != '0000 0000 0000 0000 0000 0001' )
      user_data                                8    uimsbf
  next_start_code()

6.2.3.7 picture_data(), printed p. 30
  do {
      slice()
  } while ( nextbits() == slice_start_code )
  next_start_code()
```

5.2.3 says next_start_code() removes any zero bit and zero byte stuffing, so
any number of zero stuffing bytes may stand before a start code. 6.2.2.2.1
says extension_data(2), after the picture coding extension, holds the quant
matrix, copyright, picture display, picture spatial scalable, picture
temporal scalable, camera parameters and ITU-T extensions, so user data and
those extensions may stand in any order between the picture coding extension
and the first slice, and a picture holds at least one slice.

6.1.2, Slice, printed p. 18, quoted. "A slice is a series of an arbitrary
number of consecutive macroblocks. The first and last macroblocks of a slice
shall not be skipped macroblocks. Every slice shall contain at least one
macroblock. Slices shall not overlap. The position of slices may change from
picture to picture. The first and last macroblock of a slice shall be in the
same horizontal row of macroblocks. Slices shall occur in the bitstream in the
order in which they are encountered, starting at the upper-left of the picture
and proceeding by raster-scan order from left to right and top to bottom."
6.1.2.1 lets the general slice structure leave areas outside every slice.
6.1.2.2, the restricted slice structure, printed p. 18: "In this case every
macroblock in the picture shall be enclosed in a slice." Table 8-5 requires
the restricted slice structure of the Main profile, as the clause 8 section
below records.

Semantics, clause 6.3.

- 6.3.3, printed pp. 38 to 39. horizontal_size and vertical_size are 14-bit
  values, the low 12 bits from the sequence header and the high 2 from the
  extension. mb_width is (horizontal_size + 15) / 16. For a progressive
  sequence mb_height is (vertical_size + 15) / 16. For an interlaced one,
  frame pictures have mb_height 2 * ((vertical_size + 31) / 32) and field
  pictures ((vertical_size + 31) / 32). Neither size value shall be zero.
  Table 6-3, aspect_ratio_information: 0001 square samples, 0010 DAR 3/4,
  0011 DAR 9/16, 0100 DAR 1/2.21, the rest forbidden or reserved. Table 6-4,
  frame_rate_value: 0001 24000/1001, 0010 24, 0011 25, 0100 30000/1001, 0101
  30, 0110 50, 0111 60000/1001, 1000 60. frame_rate = frame_rate_value *
  (frame_rate_extension_n + 1) / (frame_rate_extension_d + 1).
- 6.3.8, printed p. 46. time_code carries drop_frame_flag 1, hours 5,
  minutes 6, marker 1, seconds 6, pictures 6, and plays no part in decoding.
  closed_gop and broken_link are the two flags the random access rule reads.
- 6.3.9, printed pp. 47 to 48. temporal_reference is a 10-bit count that
  increments by one per coded frame in display order modulo 1024, and resets
  to zero at the first displayed frame after a group of pictures header. The
  two field pictures of one coded frame carry the same temporal_reference.
  Table 6-12, picture_coding_type: 001 I, 010 P, 011 B, 100 shall not be used,
  the rest reserved or forbidden.
- 6.3.10, printed pp. 48 to 49. f_code[s][t] takes 1 through 9, or 15, and
  never 0, and 10 through 14 are reserved. In an I-picture without concealment
  motion vectors, and in any picture for f_code[1][t] of an I or P picture,
  the value shall be 15. Table 6-13, intra_dc_precision 00 to 11 is 8, 9, 10
  and 11 bits. Table 6-14, picture_structure: 00 reserved, 01 top field, 10
  bottom field, 11 frame picture. The two field pictures of a frame carry the
  same picture_coding_type except that a first field of I permits a second of
  I or P, and the second field's parity is always the opposite of the first's.
- 6.3.11, printed pp. 51 to 52. Every quantisation matrix resets to its
  default at each sequence_header_code, and user defined matrices may be
  downloaded in a sequence_header() or in a quant_matrix_extension(). With
  4:2:0 two matrices are used, one intra and one non-intra. The default intra
  matrix is printed there and quoted in the 7.4 subsection below. The default
  non-intra matrix is all 16. Each load flag of 1 means its matrix follows,
  and 0 means "there is no change in the values that shall be used". Each
  matrix is sixty-four 8-bit unsigned integers whose "new values, encoded in
  the default zigzag scanning order as described in 7.3.1, replace the
  previous values". For every matrix the value zero is forbidden. The first
  value of intra_quantiser_matrix and of chroma_intra_quantiser_matrix shall
  always be 8, values 1 to 7 and 9 to 255 being reserved. With 4:2:2 and
  4:4:4 data a downloaded intra_quantiser_matrix serves both the luminance
  and the chrominance intra matrix, and non_intra_quantiser_matrix both non
  intra matrices, and the chrominance matrix may then be loaded separately.
  If chroma_format is 4:2:0, load_chroma_intra_quantiser_matrix and
  load_chroma_non_intra_quantiser_matrix shall take the value 0.
- 6.3.16, printed p. 55. slice_vertical_position is the last byte of the slice
  start code, 01 through AF hexadecimal, one-based in macroblock rows. Above
  2800 lines the 3-bit extension extends it. "Some slices may have the same
  slice_vertical_position, since slices may start and finish anywhere." quantiser_scale_code is 5 bits,
  1 to 31, and zero is forbidden, and it holds until the next one in the slice
  or macroblock.
- 6.3.17, printed pp. 56 to 58. macroblock_escape is '0000 0001 000' and adds
  33 per occurrence to the decoded macroblock_address_increment.
  macroblock_address_increment is the difference between macroblock_address
  and previous_macroblock_address, and the top-left macroblock's address is
  zero. At the start of a slice previous_macroblock_address resets to
  (mb_row * mb_width) - 1, so a slice's first macroblock is at mb_row *
  mb_width + increment - 1, and mb_column = macroblock_address % mb_width.
  "Except at the start of a slice", an address more than one past
  previous_macroblock_address means skipped macroblocks, and there shall be
  none in an I-picture except with a picture_spatial_scalable_extension or
  SNR scalability. Table 6-17,
  frame_motion_type in frame pictures: 01 Field-based with motion_vector_count
  2 when spatial_temporal_weight_class is 0 or 1 and 1 when it is 2 or 3, mv_format
  Field, dmv 0. 10 Frame-based, count 1, mv_format Frame, dmv 0. 11 Dual-Prime,
  count 1, mv_format Field, dmv 1. With frame_pred_frame_dct 1 the field is
  omitted and Frame-based is assumed. Table 6-18, field_motion_type in field
  pictures: 01 Field-based count 1, 10 16x8 MC count 2, 11 Dual-Prime count 1
  dmv 1. Table 6-19, dct_type derives as 0 whenever it is absent and
  frame_pred_frame_dct is 1. motion_vertical_field_select 0 is the top
  reference field and 1 the bottom. r_size = f_code[s][t] - 1.
- 6.3.17.4, Coded block pattern, printed p. 59, transcribed from that page.
  coded_block_pattern_420 is a variable length code that derives the
  variable cbp through Table B.9. For 4:2:2 and 4:4:4 data the coded block
  pattern is extended by a two bit or a six bit fixed length code,
  coded_block_pattern_1 or coded_block_pattern_2. pattern_code[i] then
  derives as the clause prints it, with the subtraction sign and the
  comparison operator written in ASCII:

  ```text
  6.3.17.4 pattern_code[i], printed p. 59
    for (i = 0; i < 12; i++) {
        if (macroblock_intra)
            pattern_code[i] = 1;
        else
            pattern_code[i] = 0;
    }
    if (macroblock_pattern) {
        for (i = 0; i < 6; i++)
            if ( cbp & (1<<(5 - i)) ) pattern_code[i] = 1;
        if (chroma_format == "4:2:2")
            for (i = 6; i < 8; i++)
                if ( coded_block_pattern_1 & (1<<(7 - i)) ) pattern_code[i] = 1;
        if (chroma_format == "4:4:4")
            for (i = 6; i < 12; i++)
                if ( coded_block_pattern_2 & (1<<(11 - i)) ) pattern_code[i] = 1;
    }
  ```

  So block 0 is cbp's most significant bit of six and block 5 its least
  significant, in every chroma format. In 4:2:2 block 6 is the more
  significant of coded_block_pattern_1's two bits and block 7 the less. In
  4:4:4 blocks 6 to 11 run from coded_block_pattern_2's most significant bit
  of six to its least.
  An intra macroblock starts with every pattern_code[i] at 1. If
  pattern_code[i] is 1, for i of 0 to block_count - 1, block number i of
  Figures 6-10, 6-11 and 6-12 is contained in the macroblock. Table 6-20,
  block_count as a function of chroma_format, printed p. 59: 4:2:0 is 6,
  4:2:2 is 8 and 4:4:4 is 12.

### Clause 7.2 and Annex B, the variable length codes, H.262 (02/2000)

Clause 7.2, printed pp. 62 to 64. Table 7-1, printed p. 62, gives cc, the
colour component index: blocks 0 to 3 are cc 0, block 4 is cc 1 and block 5 is
cc 2 in 4:2:0, and the higher block numbers of 4:2:2 and 4:4:4 repeat the
pattern.

7.2.1, DC coefficients in intra blocks, printed pp. 62 to 63. The DC is coded
as dct_dc_size from Table B.12 for cc 0 and Table B.13 for cc non-zero, then
dct_dc_differential of dct_dc_size bits when the size is not zero. Three
predictors dct_dc_pred[cc] are kept. The reset values of Table 7-2 are 128,
256, 512 and 1024 for intra_dc_precision 0 to 3, and the predictors reset at
the start of a slice, whenever a non-intra macroblock is decoded, and whenever
a macroblock is skipped, which is when macroblock_address_increment > 1.

```text
QFS[0] recovery, 7.2.1, printed p. 63
  if (dct_dc_size == 0) {
      dct_diff = 0;
  } else {
      half_range = 2 ^ (dct_dc_size - 1);
      if (dct_dc_differential >= half_range)
          dct_diff = dct_dc_differential;
      else
          dct_diff = (dct_dc_differential + 1) - (2 * half_range);
  }
  QFS[0] = dct_dc_pred[cc] + dct_diff;
  dct_dc_pred[cc] = QFS[0];

The bitstream requires QFS[0] in 0 to ((2^(8 + intra_dc_precision)) - 1).
```

7.2.2, other coefficients, printed p. 63. Every coefficient but the intra DC
uses Tables B.14, B.15 and B.16. A decoded VLC is one of three things. End of
Block sets the remaining coefficients of the block to zero. A normal
coefficient decodes run and level and one sign bit s, where s 0 gives
signed_level = level and s 1 gives signed_level = -level, then sets run
coefficients to zero and the next one to signed_level. An Escape coefficient
is fixed length coded by 7.2.2.3. Table 7-3, printed p. 63, selects the table:
intra blocks take B.14 when intra_vlc_format is 0 and B.15 when it is 1, and
non-intra blocks always take B.14. 7.2.2.2, printed pp. 63 to 64, modifies
Table B.14 for the first coefficient of a non-intra block as its Notes 2 and 3
say. Table B.14 itself numbers those two positional notes 3 and 4, printed
p. 133, and Note 2 there is the End of Block rule, so the clause and the table
disagree on numbering rather than on meaning. The modification affects only
the run 0, level 1 entry, and 7.2.2.3, printed p. 64,
codes an escape as the Escape VLC, a 6-bit run and a 12-bit signed_level
through Table B.16. 7.2.2.4's summary pseudocode fills run coefficients with
zero, places signed_level at the next scan position, and stops at End of
Block, zero-filling to coefficient 63.

The tables of Annex B, printed pp. 121 to 137. Every entry of Tables B.1 to
B.15 follows, transcribed from the printed pages. The sign bit s denotes the
sign of the level, 0 for positive and 1 for negative. Table B.16, printed
p. 137, is the escape's fixed length coding and is given here by its ranges
because the printed table is elliptical: the 6-bit run runs 000000 to 111111
for run 0 to 63, and the 12-bit signed_level field runs 1000 0000 0001 to
1111 1111 1111 for -2047 to -1, 0000 0000 0000 is forbidden, and 0000 0000
0001 to 0111 1111 1111 is +1 to +2047, with 1000 0000 0000 reserved.

Table B.1, macroblock_address_increment, printed p. 121.

| VLC code | Increment | VLC code | Increment |
|----------|-----------|----------|-----------|
| 1 | 1 | 0000 0101 01 | 18 |
| 011 | 2 | 0000 0101 00 | 19 |
| 010 | 3 | 0000 0100 11 | 20 |
| 0011 | 4 | 0000 0100 10 | 21 |
| 0010 | 5 | 0000 0100 011 | 22 |
| 0001 1 | 6 | 0000 0100 010 | 23 |
| 0001 0 | 7 | 0000 0100 001 | 24 |
| 0000 111 | 8 | 0000 0100 000 | 25 |
| 0000 110 | 9 | 0000 0011 111 | 26 |
| 0000 1011 | 10 | 0000 0011 110 | 27 |
| 0000 1010 | 11 | 0000 0011 101 | 28 |
| 0000 1001 | 12 | 0000 0011 100 | 29 |
| 0000 1000 | 13 | 0000 0011 011 | 30 |
| 0000 0111 | 14 | 0000 0011 010 | 31 |
| 0000 0110 | 15 | 0000 0011 001 | 32 |
| 0000 0101 11 | 16 | 0000 0011 000 | 33 |
| 0000 0101 10 | 17 | 0000 0001 000 | macroblock_escape |

The NOTE under the table says the macroblock stuffing entry of ISO/IEC
11172-2 is not available in this Specification.

Tables B.2 to B.8, macroblock_type, printed pp. 122 to 126. The columns after
the VLC code are macroblock_quant, macroblock_motion_forward,
macroblock_motion_backward, macroblock_pattern, macroblock_intra,
spatial_temporal_weight_code_flag, the Description, and the permitted
spatial_temporal_weight_classes, which is the trailing number of each printed
row.

Table B.2, I-pictures, printed p. 122.

| VLC | quant | fwd | bwd | pattern | intra | flag | Description | classes |
|-----|-------|-----|-----|---------|-------|------|---------|-------------|
| 1 | 0 | 0 | 0 | 0 | 1 | 0 | Intra | 0 |
| 01 | 1 | 0 | 0 | 0 | 1 | 0 | Intra, Quant | 0 |

Table B.3, P-pictures, printed p. 122.

| VLC | quant | fwd | bwd | pattern | intra | flag | Description | classes |
|-----|-------|-----|-----|---------|-------|------|---------|-------------|
| 1 | 0 | 1 | 0 | 1 | 0 | 0 | MC, Coded | 0 |
| 01 | 0 | 0 | 0 | 1 | 0 | 0 | No MC, Coded | 0 |
| 001 | 0 | 1 | 0 | 0 | 0 | 0 | MC, Not Coded | 0 |
| 0001 1 | 0 | 0 | 0 | 0 | 1 | 0 | Intra | 0 |
| 0001 0 | 1 | 1 | 0 | 1 | 0 | 0 | MC, Coded, Quant | 0 |
| 0000 1 | 1 | 0 | 0 | 1 | 0 | 0 | No MC, Coded, Quant | 0 |
| 0000 01 | 1 | 0 | 0 | 0 | 1 | 0 | Intra, Quant | 0 |

Table B.4, B-pictures, printed p. 123.

| VLC | quant | fwd | bwd | pattern | intra | flag | Description | classes |
|-----|-------|-----|-----|---------|-------|------|---------|-------------|
| 10 | 0 | 1 | 1 | 0 | 0 | 0 | Interp, Not Coded | 0 |
| 11 | 0 | 1 | 1 | 1 | 0 | 0 | Interp, Coded | 0 |
| 010 | 0 | 0 | 1 | 0 | 0 | 0 | Bwd, Not Coded | 0 |
| 011 | 0 | 0 | 1 | 1 | 0 | 0 | Bwd, Coded | 0 |
| 0010 | 0 | 1 | 0 | 0 | 0 | 0 | Fwd, Not Coded | 0 |
| 0011 | 0 | 1 | 0 | 1 | 0 | 0 | Fwd, Coded | 0 |
| 0001 1 | 0 | 0 | 0 | 0 | 1 | 0 | Intra | 0 |
| 0001 0 | 1 | 1 | 1 | 1 | 0 | 0 | Interp, Coded, Quant | 0 |
| 0000 11 | 1 | 1 | 0 | 1 | 0 | 0 | Fwd, Coded, Quant | 0 |
| 0000 10 | 1 | 0 | 1 | 1 | 0 | 0 | Bwd, Coded, Quant | 0 |
| 0000 01 | 1 | 0 | 0 | 0 | 1 | 0 | Intra, Quant | 0 |

Table B.5, I-pictures with spatial scalability, printed p. 123.

| VLC | quant | fwd | bwd | pattern | intra | flag | Description | classes |
|-----|-------|-----|-----|---------|-------|------|---------|-------------|
| 1 | 0 | 0 | 0 | 1 | 0 | 0 | Coded, Compatible | 4 |
| 01 | 1 | 0 | 0 | 1 | 0 | 0 | Coded, Compatible, Quant | 4 |
| 0011 | 0 | 0 | 0 | 0 | 1 | 0 | Intra | 0 |
| 0010 | 1 | 0 | 0 | 0 | 1 | 0 | Intra, Quant | 0 |
| 0001 | 0 | 0 | 0 | 0 | 0 | 0 | Not Coded, Compatible | 4 |

Table B.6, P-pictures with spatial scalability, printed p. 124.

| VLC | quant | fwd | bwd | pattern | intra | flag | Description | classes |
|-----|-------|-----|-----|---------|-------|------|---------|-------------|
| 10 | 0 | 1 | 0 | 1 | 0 | 0 | MC, Coded | 0 |
| 011 | 0 | 1 | 0 | 1 | 0 | 1 | MC, Coded, Compatible | 1,2,3 |
| 0000 100 | 0 | 0 | 0 | 1 | 0 | 0 | No MC, Coded | 0 |
| 0001 11 | 0 | 0 | 0 | 1 | 0 | 1 | No MC, Coded, Compatible | 1,2,3 |
| 0010 | 0 | 1 | 0 | 0 | 0 | 0 | MC, Not Coded | 0 |
| 0000 111 | 0 | 0 | 0 | 0 | 1 | 0 | Intra | 0 |
| 0011 | 0 | 1 | 0 | 0 | 0 | 1 | MC, Not coded, Compatible | 1,2,3 |
| 010 | 1 | 1 | 0 | 1 | 0 | 0 | MC, Coded, Quant | 0 |
| 0001 00 | 1 | 0 | 0 | 1 | 0 | 0 | No MC, Coded, Quant | 0 |
| 0000 110 | 1 | 0 | 0 | 0 | 1 | 0 | Intra, Quant | 0 |
| 11 | 1 | 1 | 0 | 1 | 0 | 1 | MC, Coded, Compatible, Quant | 1,2,3 |
| 0001 01 | 1 | 0 | 0 | 1 | 0 | 1 | No MC, Coded, Compatible,Quant | 1,2,3 |
| 0001 10 | 0 | 0 | 0 | 0 | 0 | 1 | No MC, Not Coded, Compatible | 1,2,3 |
| 0000 101 | 0 | 0 | 0 | 1 | 0 | 0 | Coded, Compatible | 4 |
| 0000 010 | 1 | 0 | 0 | 1 | 0 | 0 | Coded, Compatible, Quant | 4 |
| 0000 011 | 0 | 0 | 0 | 0 | 0 | 0 | Not Coded, Compatible | 4 |

Table B.7, B-pictures with spatial scalability, printed p. 125.

| VLC | quant | fwd | bwd | pattern | intra | flag | Description | classes |
|-----|-------|-----|-----|---------|-------|------|---------|-------------|
| 10 | 0 | 1 | 1 | 0 | 0 | 0 | Interp, Not coded | 0 |
| 11 | 0 | 1 | 1 | 1 | 0 | 0 | Interp, Coded | 0 |
| 010 | 0 | 0 | 1 | 0 | 0 | 0 | Back, Not coded | 0 |
| 011 | 0 | 0 | 1 | 1 | 0 | 0 | Back, Coded | 0 |
| 0010 | 0 | 1 | 0 | 0 | 0 | 0 | For, Not coded | 0 |
| 0011 | 0 | 1 | 0 | 1 | 0 | 0 | For, Coded | 0 |
| 0001 10 | 0 | 0 | 1 | 0 | 0 | 1 | Back, Not Coded, Compatible | 1,2,3 |
| 0001 11 | 0 | 0 | 1 | 1 | 0 | 1 | Back, Coded, Compatible | 1,2,3 |
| 0001 00 | 0 | 1 | 0 | 0 | 0 | 1 | For, Not Coded, Compatible | 1,2,3 |
| 0001 01 | 0 | 1 | 0 | 1 | 0 | 1 | For, Coded, Compatible | 1,2,3 |
| 0000 110 | 0 | 0 | 0 | 0 | 1 | 0 | Intra | 0 |
| 0000 111 | 1 | 1 | 1 | 1 | 0 | 0 | Interp, Coded, Quant | 0 |
| 0000 100 | 1 | 1 | 0 | 1 | 0 | 0 | For, Coded, Quant | 0 |
| 0000 101 | 1 | 0 | 1 | 1 | 0 | 0 | Back, Coded, Quant | 0 |
| 0000 0100 | 1 | 0 | 0 | 0 | 1 | 0 | Intra, Quant | 0 |
| 0000 0101 | 1 | 1 | 0 | 1 | 0 | 1 | For, Coded, Compatible, Quant | 1,2,3 |
| 0000 0110 0 | 1 | 0 | 1 | 1 | 0 | 1 | Back, Coded, Compatible, Quant | 1,2,3 |
| 0000 0111 0 | 0 | 0 | 0 | 0 | 0 | 0 | Not Coded, Compatible | 4 |
| 0000 0110 1 | 1 | 0 | 0 | 1 | 0 | 0 | Coded, Compatible, Quant | 4 |
| 0000 0111 1 | 0 | 0 | 0 | 1 | 0 | 0 | Coded, Compatible | 4 |

Table B.8, I, P and B-pictures with SNR scalability, printed p. 126.

| VLC | quant | fwd | bwd | pattern | intra | flag | Description | classes |
|-----|-------|-----|-----|---------|-------|------|---------|-------------|
| 1 | 0 | 0 | 0 | 1 | 0 | 0 | Coded | 0 |
| 01 | 1 | 0 | 0 | 1 | 0 | 0 | Coded, Quant | 0 |
| 001 | 0 | 0 | 0 | 0 | 0 | 0 | Not Coded | 0 |

The NOTE under Table B.8 says there is no differentiation between picture
types because macroblocks are processed identically, and that the Not Coded
type is needed because skipped macroblocks are not allowed at the beginning
and end of a slice.

Table B.9, coded_block_pattern, printed p. 127.

| VLC | cbp | VLC | cbp |
|-----|-----|-----|-----|
| 111 | 60 | 0001 1100 | 35 |
| 1101 | 4 | 0001 1011 | 13 |
| 1100 | 8 | 0001 1010 | 49 |
| 1011 | 16 | 0001 1001 | 21 |
| 1010 | 32 | 0001 1000 | 41 |
| 1001 1 | 12 | 0001 0111 | 14 |
| 1001 0 | 48 | 0001 0110 | 50 |
| 1000 1 | 20 | 0001 0101 | 22 |
| 1000 0 | 40 | 0001 0100 | 42 |
| 0111 1 | 28 | 0001 0011 | 15 |
| 0111 0 | 44 | 0001 0010 | 51 |
| 0110 1 | 52 | 0001 0001 | 23 |
| 0110 0 | 56 | 0001 0000 | 43 |
| 0101 1 | 1 | 0000 1111 | 25 |
| 0101 0 | 61 | 0000 1110 | 37 |
| 0100 1 | 2 | 0000 1101 | 26 |
| 0100 0 | 62 | 0000 1100 | 38 |
| 0011 11 | 24 | 0000 1011 | 29 |
| 0011 10 | 36 | 0000 1010 | 45 |
| 0011 01 | 3 | 0000 1001 | 53 |
| 0011 00 | 63 | 0000 1000 | 57 |
| 0010 111 | 5 | 0000 0111 | 30 |
| 0010 110 | 9 | 0000 0110 | 46 |
| 0010 101 | 17 | 0000 0101 | 54 |
| 0010 100 | 33 | 0000 0100 | 58 |
| 0010 011 | 6 | 0000 0011 1 | 31 |
| 0010 010 | 10 | 0000 0011 0 | 47 |
| 0010 001 | 18 | 0000 0010 1 | 55 |
| 0010 000 | 34 | 0000 0010 0 | 59 |
| 0001 1111 | 7 | 0000 0001 1 | 27 |
| 0001 1110 | 11 | 0000 0001 0 | 39 |
| 0001 1101 | 19 | 0000 0000 1 | 0 (Note) |

The NOTE says the cbp 0 entry shall not be used with 4:2:0 chrominance
structure.

Table B.10, motion_code, printed p. 128.

| VLC code | motion_code[r][s][t] |
|----------|----------------------|
| 0000 0011 001 | -16 |
| 0000 0011 011 | -15 |
| 0000 0011 101 | -14 |
| 0000 0011 111 | -13 |
| 0000 0100 001 | -12 |
| 0000 0100 011 | -11 |
| 0000 0100 11 | -10 |
| 0000 0101 01 | -9 |
| 0000 0101 11 | -8 |
| 0000 0111 | -7 |
| 0000 1001 | -6 |
| 0000 1011 | -5 |
| 0000 111 | -4 |
| 0001 1 | -3 |
| 0011 | -2 |
| 011 | -1 |
| 1 | 0 |
| 010 | 1 |
| 0010 | 2 |
| 0001 0 | 3 |
| 0000 110 | 4 |
| 0000 1010 | 5 |
| 0000 1000 | 6 |
| 0000 0110 | 7 |
| 0000 0101 10 | 8 |
| 0000 0101 00 | 9 |
| 0000 0100 10 | 10 |
| 0000 0100 010 | 11 |
| 0000 0100 000 | 12 |
| 0000 0011 110 | 13 |
| 0000 0011 100 | 14 |
| 0000 0011 010 | 15 |
| 0000 0011 000 | 16 |

Table B.11, dmvector[t], printed p. 129.

| Code | Value |
|------|-------|
| 11 | -1 |
| 0 | 0 |
| 10 | 1 |

Table B.12, dct_dc_size_luminance, printed p. 129.

| VLC code | dct_dc_size_luminance |
|----------|-----------------------|
| 100 | 0 |
| 00 | 1 |
| 01 | 2 |
| 101 | 3 |
| 110 | 4 |
| 1110 | 5 |
| 1111 0 | 6 |
| 1111 10 | 7 |
| 1111 110 | 8 |
| 1111 1110 | 9 |
| 1111 1111 0 | 10 |
| 1111 1111 1 | 11 |

Table B.13, dct_dc_size_chrominance, printed p. 129.

| VLC code | dct_dc_size_chrominance |
|----------|-------------------------|
| 00 | 0 |
| 01 | 1 |
| 10 | 2 |
| 110 | 3 |
| 1110 | 4 |
| 1111 0 | 5 |
| 1111 10 | 6 |
| 1111 110 | 7 |
| 1111 1110 | 8 |
| 1111 1111 0 | 9 |
| 1111 1111 10 | 10 |
| 1111 1111 11 | 11 |

Table B.14, DCT coefficients Table zero, printed pp. 130 to 133. The columns
are the VLC code, the run and the level magnitude, and s is the sign bit that
follows. Note 1, printed p. 133, says s denotes the sign of the level, 0 for
positive and 1 for negative. Note 2 says End of Block shall not be the only
code of the block. Note 3 says the code '1 s' shall be used for the first (DC)
coefficient in the block. Note 4 says the code '11 s' shall be used for all
other coefficients. Those two entries share the run and level columns and are
distinguished by position in the block, not by prefix.

| VLC code | Run | Level |
|----------|-----|-------|
| 10 (Note 2) | End of Block | |
| 1 s (Note 3) | 0 | 1 |
| 11 s (Note 4) | 0 | 1 |
| 011 s | 1 | 1 |
| 0100 s | 0 | 2 |
| 0101 s | 2 | 1 |
| 0010 1 s | 0 | 3 |
| 0011 1 s | 3 | 1 |
| 0011 0 s | 4 | 1 |
| 0001 10 s | 1 | 2 |
| 0001 11 s | 5 | 1 |
| 0001 01 s | 6 | 1 |
| 0001 00 s | 7 | 1 |
| 0000 110 s | 0 | 4 |
| 0000 100 s | 2 | 2 |
| 0000 111 s | 8 | 1 |
| 0000 101 s | 9 | 1 |
| 0000 01 | Escape | |
| 0010 0110 s | 0 | 5 |
| 0010 0001 s | 0 | 6 |
| 0010 0101 s | 1 | 3 |
| 0010 0100 s | 3 | 2 |
| 0010 0111 s | 10 | 1 |
| 0010 0011 s | 11 | 1 |
| 0010 0010 s | 12 | 1 |
| 0010 0000 s | 13 | 1 |
| 0000 0010 10 s | 0 | 7 |
| 0000 0011 00 s | 1 | 4 |
| 0000 0010 11 s | 2 | 3 |
| 0000 0011 11 s | 4 | 2 |
| 0000 0010 01 s | 5 | 2 |
| 0000 0011 10 s | 14 | 1 |
| 0000 0011 01 s | 15 | 1 |
| 0000 0010 00 s | 16 | 1 |
| 0000 0001 1101 s | 0 | 8 |
| 0000 0001 1000 s | 0 | 9 |
| 0000 0001 0011 s | 0 | 10 |
| 0000 0001 0000 s | 0 | 11 |
| 0000 0001 1011 s | 1 | 5 |
| 0000 0001 0100 s | 2 | 4 |
| 0000 0001 1100 s | 3 | 3 |
| 0000 0001 0010 s | 4 | 3 |
| 0000 0001 1110 s | 6 | 2 |
| 0000 0001 0101 s | 7 | 2 |
| 0000 0001 0001 s | 8 | 2 |
| 0000 0001 1111 s | 17 | 1 |
| 0000 0001 1010 s | 18 | 1 |
| 0000 0001 1001 s | 19 | 1 |
| 0000 0001 0111 s | 20 | 1 |
| 0000 0001 0110 s | 21 | 1 |
| 0000 0000 1101 0 s | 0 | 12 |
| 0000 0000 1100 1 s | 0 | 13 |
| 0000 0000 1100 0 s | 0 | 14 |
| 0000 0000 1011 1 s | 0 | 15 |
| 0000 0000 1011 0 s | 1 | 6 |
| 0000 0000 1010 1 s | 1 | 7 |
| 0000 0000 1010 0 s | 2 | 5 |
| 0000 0000 1001 1 s | 3 | 4 |
| 0000 0000 1001 0 s | 5 | 3 |
| 0000 0000 1000 1 s | 9 | 2 |
| 0000 0000 1000 0 s | 10 | 2 |
| 0000 0000 1111 1 s | 22 | 1 |
| 0000 0000 1111 0 s | 23 | 1 |
| 0000 0000 1110 1 s | 24 | 1 |
| 0000 0000 1110 0 s | 25 | 1 |
| 0000 0000 1101 1 s | 26 | 1 |
| 0000 0000 0111 11 s | 0 | 16 |
| 0000 0000 0111 10 s | 0 | 17 |
| 0000 0000 0111 01 s | 0 | 18 |
| 0000 0000 0111 00 s | 0 | 19 |
| 0000 0000 0110 11 s | 0 | 20 |
| 0000 0000 0110 10 s | 0 | 21 |
| 0000 0000 0110 01 s | 0 | 22 |
| 0000 0000 0110 00 s | 0 | 23 |
| 0000 0000 0101 11 s | 0 | 24 |
| 0000 0000 0101 10 s | 0 | 25 |
| 0000 0000 0101 01 s | 0 | 26 |
| 0000 0000 0101 00 s | 0 | 27 |
| 0000 0000 0100 11 s | 0 | 28 |
| 0000 0000 0100 10 s | 0 | 29 |
| 0000 0000 0100 01 s | 0 | 30 |
| 0000 0000 0100 00 s | 0 | 31 |
| 0000 0000 0011 000 s | 0 | 32 |
| 0000 0000 0010 111 s | 0 | 33 |
| 0000 0000 0010 110 s | 0 | 34 |
| 0000 0000 0010 101 s | 0 | 35 |
| 0000 0000 0010 100 s | 0 | 36 |
| 0000 0000 0010 011 s | 0 | 37 |
| 0000 0000 0010 010 s | 0 | 38 |
| 0000 0000 0010 001 s | 0 | 39 |
| 0000 0000 0010 000 s | 0 | 40 |
| 0000 0000 0011 111 s | 1 | 8 |
| 0000 0000 0011 110 s | 1 | 9 |
| 0000 0000 0011 101 s | 1 | 10 |
| 0000 0000 0011 100 s | 1 | 11 |
| 0000 0000 0011 011 s | 1 | 12 |
| 0000 0000 0011 010 s | 1 | 13 |
| 0000 0000 0011 001 s | 1 | 14 |
| 0000 0000 0001 0011 s | 1 | 15 |
| 0000 0000 0001 0010 s | 1 | 16 |
| 0000 0000 0001 0001 s | 1 | 17 |
| 0000 0000 0001 0000 s | 1 | 18 |
| 0000 0000 0001 0100 s | 6 | 3 |
| 0000 0000 0001 1010 s | 11 | 2 |
| 0000 0000 0001 1001 s | 12 | 2 |
| 0000 0000 0001 1000 s | 13 | 2 |
| 0000 0000 0001 0111 s | 14 | 2 |
| 0000 0000 0001 0110 s | 15 | 2 |
| 0000 0000 0001 0101 s | 16 | 2 |
| 0000 0000 0001 1111 s | 27 | 1 |
| 0000 0000 0001 1110 s | 28 | 1 |
| 0000 0000 0001 1101 s | 29 | 1 |
| 0000 0000 0001 1100 s | 30 | 1 |
| 0000 0000 0001 1011 s | 31 | 1 |

Table B.15, DCT coefficients Table one, printed pp. 134 to 137. Note 1 and
Note 2 of that table say the same two things as Table B.14's Notes 1 and 2.
This table has no Notes 3 and 4.

| VLC code | Run | Level |
|----------|-----|-------|
| 0110 (Note 2) | End of Block | |
| 10s | 0 | 1 |
| 010 s | 1 | 1 |
| 110 s | 0 | 2 |
| 0010 1 s | 2 | 1 |
| 0111 s | 0 | 3 |
| 0011 1 s | 3 | 1 |
| 0001 10 s | 4 | 1 |
| 0011 0 s | 1 | 2 |
| 0001 11 s | 5 | 1 |
| 0000 110 s | 6 | 1 |
| 0000 100 s | 7 | 1 |
| 1110 0 s | 0 | 4 |
| 0000 111 s | 2 | 2 |
| 0000 101 s | 8 | 1 |
| 1111 000 s | 9 | 1 |
| 0000 01 | Escape | |
| 1110 1 s | 0 | 5 |
| 0001 01 s | 0 | 6 |
| 1111 001 s | 1 | 3 |
| 0010 0110 s | 3 | 2 |
| 1111 010 s | 10 | 1 |
| 0010 0001 s | 11 | 1 |
| 0010 0101 s | 12 | 1 |
| 0010 0100 s | 13 | 1 |
| 0001 00 s | 0 | 7 |
| 0010 0111 s | 1 | 4 |
| 1111 1100 s | 2 | 3 |
| 1111 1101 s | 4 | 2 |
| 0000 0010 0 s | 5 | 2 |
| 0000 0010 1 s | 14 | 1 |
| 0000 0011 1 s | 15 | 1 |
| 0000 0011 01 s | 16 | 1 |
| 1111 011 s | 0 | 8 |
| 1111 100 s | 0 | 9 |
| 0010 0011 s | 0 | 10 |
| 0010 0010 s | 0 | 11 |
| 0010 0000 s | 1 | 5 |
| 0000 0011 00 s | 2 | 4 |
| 0000 0001 1100 s | 3 | 3 |
| 0000 0001 0010 s | 4 | 3 |
| 0000 0001 1110 s | 6 | 2 |
| 0000 0001 0101 s | 7 | 2 |
| 0000 0001 0001 s | 8 | 2 |
| 0000 0001 1111 s | 17 | 1 |
| 0000 0001 1010 s | 18 | 1 |
| 0000 0001 1001 s | 19 | 1 |
| 0000 0001 0111 s | 20 | 1 |
| 0000 0001 0110 s | 21 | 1 |
| 1111 1010 s | 0 | 12 |
| 1111 1011 s | 0 | 13 |
| 1111 1110 s | 0 | 14 |
| 1111 1111 s | 0 | 15 |
| 0000 0000 1011 0 s | 1 | 6 |
| 0000 0000 1010 1 s | 1 | 7 |
| 0000 0000 1010 0 s | 2 | 5 |
| 0000 0000 1001 1 s | 3 | 4 |
| 0000 0000 1001 0 s | 5 | 3 |
| 0000 0000 1000 1 s | 9 | 2 |
| 0000 0000 1000 0 s | 10 | 2 |
| 0000 0000 1111 1 s | 22 | 1 |
| 0000 0000 1111 0 s | 23 | 1 |
| 0000 0000 1110 1 s | 24 | 1 |
| 0000 0000 1110 0 s | 25 | 1 |
| 0000 0000 1101 1 s | 26 | 1 |
| 0000 0000 0111 11 s | 0 | 16 |
| 0000 0000 0111 10 s | 0 | 17 |
| 0000 0000 0111 01 s | 0 | 18 |
| 0000 0000 0111 00 s | 0 | 19 |
| 0000 0000 0110 11 s | 0 | 20 |
| 0000 0000 0110 10 s | 0 | 21 |
| 0000 0000 0110 01 s | 0 | 22 |
| 0000 0000 0110 00 s | 0 | 23 |
| 0000 0000 0101 11 s | 0 | 24 |
| 0000 0000 0101 10 s | 0 | 25 |
| 0000 0000 0101 01 s | 0 | 26 |
| 0000 0000 0101 00 s | 0 | 27 |
| 0000 0000 0100 11 s | 0 | 28 |
| 0000 0000 0100 10 s | 0 | 29 |
| 0000 0000 0100 01 s | 0 | 30 |
| 0000 0000 0100 00 s | 0 | 31 |
| 0000 0000 0011 000 s | 0 | 32 |
| 0000 0000 0010 111 s | 0 | 33 |
| 0000 0000 0010 110 s | 0 | 34 |
| 0000 0000 0010 101 s | 0 | 35 |
| 0000 0000 0010 100 s | 0 | 36 |
| 0000 0000 0010 011 s | 0 | 37 |
| 0000 0000 0010 010 s | 0 | 38 |
| 0000 0000 0010 001 s | 0 | 39 |
| 0000 0000 0010 000 s | 0 | 40 |
| 0000 0000 0011 111 s | 1 | 8 |
| 0000 0000 0011 110 s | 1 | 9 |
| 0000 0000 0011 101 s | 1 | 10 |
| 0000 0000 0011 100 s | 1 | 11 |
| 0000 0000 0011 011 s | 1 | 12 |
| 0000 0000 0011 010 s | 1 | 13 |
| 0000 0000 0011 001 s | 1 | 14 |
| 0000 0000 0001 0011 s | 1 | 15 |
| 0000 0000 0001 0010 s | 1 | 16 |
| 0000 0000 0001 0001 s | 1 | 17 |
| 0000 0000 0001 0000 s | 1 | 18 |
| 0000 0000 0001 0100 s | 6 | 3 |
| 0000 0000 0001 1010 s | 11 | 2 |
| 0000 0000 0001 1001 s | 12 | 2 |
| 0000 0000 0001 1000 s | 13 | 2 |
| 0000 0000 0001 0111 s | 14 | 2 |
| 0000 0000 0001 0110 s | 15 | 2 |
| 0000 0000 0001 0101 s | 16 | 2 |
| 0000 0000 0001 1111 s | 27 | 1 |
| 0000 0000 0001 1110 s | 28 | 1 |
| 0000 0000 0001 1101 s | 29 | 1 |
| 0000 0000 0001 1100 s | 30 | 1 |
| 0000 0000 0001 1011 s | 31 | 1 |

### Clause 7.3, the inverse scans, H.262 (02/2000)

Printed p. 64, with Figures 7-2 and 7-3 on printed p. 65. The one-dimensional
QFS[n] becomes the two-dimensional
QF[v][u] by `QF[v][u] = QFS[scan[alternate_scan][v][u]]`, with alternate_scan
from the picture coding extension. Figure 7-2 is scan[0], the zigzag, and
Figure 7-3 is scan[1], the alternate. Both matrices follow, transcribed from
the printed figures, with v the row and u the column.

```text
Figure 7-2, scan[0][v][u], alternate_scan 0
        u=0   1   2   3   4   5   6   7
 v=0      0   1   5   6  14  15  27  28
 v=1      2   4   7  13  16  26  29  42
 v=2      3   8  12  17  25  30  41  43
 v=3      9  11  18  24  31  40  44  53
 v=4     10  19  23  32  39  45  52  54
 v=5     20  22  33  38  46  51  55  60
 v=6     21  34  37  47  50  56  59  61
 v=7     35  36  48  49  57  58  62  63

Figure 7-3, scan[1][v][u], alternate_scan 1
        u=0   1   2   3   4   5   6   7
 v=0      0   4   6  20  22  36  38  52
 v=1      1   5   7  21  23  37  39  53
 v=2      2   8  19  24  34  40  50  54
 v=3      3   9  18  25  35  41  51  55
 v=4     10  17  26  30  42  46  56  60
 v=5     11  16  27  31  43  47  57  61
 v=6     12  15  28  32  44  48  58  62
 v=7     13  14  29  33  45  49  59  63
```

7.3.1, Inverse scan for matrix download, printed p. 65, transcribed. A
downloaded matrix is carried in a scan order that is converted to the two
dimensional matrix of the inverse quantiser "in an identical manner to that
used for coefficients", and "For matrix download the scan defined by Figure
7-2 (i.e. scan[0][v][u]) shall always be used", whatever alternate_scan says.
With W[w][v][u] the weighting matrix of 7.4.2.1 and W'[w][n] the matrix as
the bitstream carries it:

```text
7.3.1 matrix download, printed p. 65
  for (v = 0; v < 8; v++)
      for (u = 0; u < 8; u++)
          W[w][v][u] = W'[w][scan[0][v][u]]
```

So bitstream entry 2 is W[1][0], because Figure 7-2's scan[0][1][0] is 2, and
a decoder that stores the entries in bitstream order as raster order puts it
at W[0][2].

### Inverse quantisation and mismatch control, H.262 7.4

Facts, transcribed from the source.

- Intra DC, 7.4.1: `F''[0][0] = intra_dc_mult * QF[0][0]`. Table 7-4 maps the
  2-bit `intra_dc_precision` field values 0, 1, 2, 3 (bits of DC precision 8,
  9, 10, 11) to `intra_dc_mult` 8, 4, 2, 1. The DC escapes only the weighting
  matrix and the quantiser scale. Saturation and mismatch control are one
  common loop in the 7.4.5 summary pseudocode over all 64 coefficients, the DC
  included.
- Every other coefficient, 7.4.2.3:
  `F''[v][u] = ((2 * QF[v][u] + k) * W[w][v][u] * quantiser_scale) / 32`, where `k`
  is 0 for intra blocks and `Sign(QF[v][u])` for non-intra blocks, and `/` truncates
  toward zero.
- `quantiser_scale` comes from Table 7-6. With `q_scale_type` 0 it is
  `2 * quantiser_scale_code`. With `q_scale_type` 1 it is the non-linear table,
  1 to 112.
- With 4:2:0, Table 7-5 selects `w` 0 for intra and 1 for non-intra, luminance and
  chrominance alike.
- Saturation, 7.4.3, clamps to the range [-2048, 2047], asymmetric.
- Mismatch control, 7.4.4 and 7.4.5: sum all 64 saturated coefficients F', the
  DC included. If the sum
  is even, correct exactly one coefficient, F[7][7], which is coefficient 63 in
  scan order: subtract 1 if F'[7][7] is odd, add 1 if it is even, so the least
  significant bit toggles. The source notes this differs from ISO/IEC 11172-2's
  method, quoted in 18 words: "the method of achieving mismatch control in this
  Specification is different to that employed by ISO/IEC 11172-2".
- Defaults, 6.3.11: every matrix resets to its default at each sequence header.
  The default non-intra matrix is all 16. The default intra matrix, printed
  p. 51, is:

  ```text
     8 16 19 22 26 27 29 34
    16 16 22 24 27 29 34 37
    19 22 26 27 29 34 34 38
    22 22 26 27 29 34 37 40
    22 26 27 29 32 35 40 48
    26 27 29 32 35 40 48 58
    26 27 29 34 38 46 56 69
    27 29 35 38 46 56 69 83
  ```

Fixture expectations, each worked by hand here and re-checked by independent
arithmetic, for `tests/mpeg2_quant.rs` (AC1).

| Trigger | Expected | Rejects |
|---------|----------|---------|
| Intra DC, `intra_dc_precision` 0 (8 bits), QF[0][0] = 100 | 800. Field 3 (11 bits): 100. Field 1 (9 bits): 400 | Weighting the DC by W or `quantiser_scale`, dividing by `intra_dc_mult` instead of multiplying, reading Table 7-4's field values as bit counts. 800 lies inside the clamp range, so this row cannot itself expose a saturation or parity bypass |
| Intra block, DC only, `intra_dc_precision` 3 (11 bits), QF[0][0] = 1, no AC coded | F'[0][0] = 1, sum of all 64 F' = 1, odd, no correction, F[7][7] stays 0 | Excluding the DC from the parity sum, which makes the sum 0, even, and toggles the even F'[7][7] to 1, wrongly altering a valid block |
| Non-intra, W = 16, `q_scale_type` 0, code 2 (qs 4), QF = -1 | ((2·-1) + -1)·16·4 = -192, /32 = -6 exactly | A missing sign term, which would give -4 |
| Intra AC, W[0][1] = 19, `q_scale_type` 0, code 1 (qs 2), QF = -1 | (2·-1 + 0)·19·2 = -76, /32 = -2 (truncation toward zero) | Implementing the division as an arithmetic shift, which truncates toward minus infinity and gives -3 |
| Non-intra, W[7][7] = 83, qs 62, QF = 26 | (52 + 1)·83·62 = 53·83·62 = 272738, /32 = 8523.0625, truncates to 8523, saturates to 2047. QF = -26 gives -272738/32, truncates toward zero to -8523, saturates to -2048 | A symmetric ±2047 bound. Because QF 26 is already in range and 8523 saturates either way, this row cannot separate rounding before saturation or clamping QF before the division |
| Non-intra, only coefficient 63 coded, W = 16, qs 4, QF[63] = 2 | (4 + 1)·16·4 = 320, /32 = 10. Sum 10, even, F'[63] even, so F[63] = 11 | Mismatch on the wrong coefficient, correction when the sum is odd, subtracting from an even F'[63] |
| Intra block, `q_scale_type` 1, code 1 (qs 1), DC QF = 0 at `intra_dc_precision` 0, AC QF = 1 at W[0][1] = 19 and AC QF = 1 at W[7][7] = 83 | F'[0][1] = 38/32 = 1, F'[7][7] = 166/32 = 5, sum 6 with the DC 0 included, even, F'[7][7] odd, so F[7][7] = 4, DC stays 0 | The ISO/IEC 11172-2 form, which would add 1 and give 6, correction applied to the DC, no correction at all |
| Non-intra, `q_scale_type` 1, code 26 (qs 72), W = 16, QF = 1 | (2 + 1)·16·72 = 3456, /32 = 108 | Reading the non-linear table as `2 * code`, qs 52, which gives 78 |

### The IDCT, H.262 7.5 and Annex A

Annex A is normative. The mathematical real-number IDCT is
`f(x,y) = (2/N) * sum(C(u)C(v)F(u,v)cos((2x+1)u*pi/2N)cos((2y+1)v*pi/2N))` over
u and v, with C = 1/sqrt(2) at index 0 and 1 otherwise. At N = 8 the whole scale
is one quarter, and the transform is separable. The integer form rounds to
nearest with halves away from zero and no clamping, and the saturated form
clamps to [-256, 255]. In H.262 (02/2000), the edition the statistics below
come from, a decoder's `f[y][x]` may be any approximation that meets four
requirements: output always within [-256, 255], conformance to IEEE Std
1180-1990, the bounded-input rule (when all rounded outputs sit in
[-384, 383], outputs above 256 become 255, below -257 become -256, and inside
[-257, 256] the error against the saturated form stays at most 2), and the
4096-block DC test with peak error at most 1. The statistics are those of
H.262 (02/2000) Annex A, the IEEE 1180 accuracy test, and AC5 is met against
that edition. The in-force H.262 (02/2012) edition keeps the real-number and
integer IDCT definitions, drops the saturated form, and replaces Annex A's
requirements by a reference to ISO/IEC 23002-1 and its Annexes A and B,
which is a payment-only standard nobody on the project has read, so
conformance to ISO/IEC 23002-1 is open evidence for that reason, never a
pass. The dropped
saturation cannot change a pixel, because 7.6.8 clamps `p + f` to 0 to 255
with `p` in 0 to 255, so any `f` above 255 or below -256 lands on the same
bound either way.

The operator decision in the plan, an `f64` separable IDCT written from this
definition and rounded once, rounds each output value once after both one-dimensional
passes, then saturates once. It is not a rounding per pass.

Fixture expectations for `tests/mpeg2_idct.rs` (AC5). These rows exercise the
transform helper on raw inputs. Mismatch control and saturation act on
coefficients before the IDCT, so no row below involves them unless it says so,
and the stress inputs outside the decoder coefficient range of [-2048, 2047]
are helper-only, never post-reconstruction decoder blocks.

| Trigger | Expected | Rejects |
|---------|----------|---------|
| DC only, F(0,0) = 1024 | 1024/8 = 128.0 in all 64 positions | A wrong normalization, such as 1024 or 16 |
| Single AC, F(1,0) = 8, all rows equal | With the C(0) factor: sqrt(2)·cos((2x+1)·pi/16) = 1.3870398453, 1.1758756024, 0.7856949584, 0.2758993793 and symmetric negatives, rounding to 1, 1, 1, 0, 0, -1, -1, -1 | Omitting C(0), which gives 2·cos((2x+1)·pi/16) and the row 2, 2, 1, 0, 0, -1, -2, -2, truncation toward zero, a fast IDCT adopted without the Annex A test. This row does not separate once-only rounding from rounding after each pass |
| Single AC, F(1,0) = 3, all rows equal | 3·sqrt(2)/8·cos((2x+1)·pi/16) = 0.5201399, 0.4409534, 0.2946356, 0.1034623 and symmetric negatives, rounding to 1, 0, 0, 0, 0, 0, 0, -1 | Rounding after each pass, which rounds the first-pass intermediate to 1 and then yields at most 0.354 in every position, zeroing both edges |
| DC only, F(0,0) = 4096, a raw helper stress input outside the decoder coefficient range, taken before any mismatch control | Rounded value 512, output 255. F(0,0) = -4096 gives -256 | Clamping at ±256, an output range of [-255, 255] |
| DC only, F(0,0) = 2047 and -2048, raw transform-helper inputs within the reconstructed coefficient range, before mismatch control | 2047/8 = 255.875, rounds to 256, saturates to 255. -2048/8 = -256, stays -256 | Leaving the rounded 256 unsaturated, an output range of [-255, 255] |
| Annex A requirement 4 | The 4096 blocks, DC = i - 2048 for i in 0..4096 and F[7][7] = 1 on even DC, peak error at most 1 against the saturated form | A peak-error limit quoted from IEEE 1180's statistics rather than this block set |

### The IEEE 1180 statistics, H.262 (02/2000) Annex A requirement 2, S49 slice C

The statistics come from H.262 (02/2000), whose requirement 2 incorporates
IEEE Std 1180-1990 by name. The in-force H.262 (02/2012) edition keeps the
IDCT definition and replaces Annex A's requirements by a reference to
ISO/IEC 23002-1 and its Annexes A and B, which is a payment-only standard
nobody on the project has read, so conformance to ISO/IEC 23002-1 is open
evidence for that reason, never a pass, as the IDCT section above records.
The limits and the measured values stand unchanged. The statistics are
IEEE 1180's own conformance test, measured by `tests/mpeg2_idct.rs`'s
`the_ieee_1180_statistics_meet_their_limits` and recorded here beside
their limits. The six conditions are the three pseudo-random input ranges
of 10,000 blocks each that IEEE 1180 names, (L, H) of (-256, 255), (-5, 5)
and (-300, 300), and each range's negated form, the six-pass shape the
standard's public-domain test harness completes. The blocks come from IEEE
1180's deterministic generator, `x(n) = x(n-1) * 1103515245 + 12345` over
32-bit wrapping arithmetic seeded at 1, the bits under the mask
`0x7ffffffe` divided by `2^31 - 1`, scaled by the range width and
truncated, one integer uniform over the range. Each generated pixel block
passes through a separable orthogonal FDCT in double precision whose
coefficients are rounded to integers and clipped to 7.4.3's
reconstructed-coefficient range of -2048 through 2047, and those clipped
coefficients feed both the implementation under test and a
double-precision reference IDCT whose outputs are rounded and clipped to
requirement 1's -256 through 255. The all-zero input case runs once, one
input that every condition shares, and the test asserts all 64 of its
outputs are 0.

| Condition | Peak error, limit 1 | Peak mean square error, limit 0.06 | Overall mean square error, limit 0.02 | Peak mean error, limit 0.015 | Overall mean error, limit 0.0015 |
|---|---|---|---|---|---|
| -256 to 255, sign +1 | 0 | 0.000000 | 0.000000 | 0.000000 | 0.000000 |
| -5 to 5, sign +1 | 0 | 0.000000 | 0.000000 | 0.000000 | 0.000000 |
| -300 to 300, sign +1 | 0 | 0.000000 | 0.000000 | 0.000000 | 0.000000 |
| -256 to 255, sign -1 | 0 | 0.000000 | 0.000000 | 0.000000 | 0.000000 |
| -5 to 5, sign -1 | 0 | 0.000000 | 0.000000 | 0.000000 | 0.000000 |
| -300 to 300, sign -1 | 0 | 0.000000 | 0.000000 | 0.000000 | 0.000000 |

Every measured value is zero because the operator decision's `f64` IDCT
rounds once, after both passes, and so agrees with the double-precision
reference at every sample the six conditions generate. The test goes red
under a rounding-per-pass mutation of the implementation, which measured a
peak error of 2 against the same limit.

### Half-sample prediction, H.262 7.6.4

Motion vectors are in half-sample units. `int_vec[t] = vector DIV 2`, toward
minus infinity, and `half_flag[t]` is set when the component is odd. The source
says of the half samples, in 12 words: "These half-samples are calculated by simple
linear interpolation from the actual samples." The averages use `//`, the
round-to-nearest halves-away-from-zero operator of 4.1: horizontal is
`(left + right) // 2`, vertical is `(top + bottom) // 2`, and both is the four
full samples summed, `// 4`, not two interpolated half samples averaged. The
forward and backward combination in B pictures, 7.6.7.1, and the dual-prime
combination, 7.6.7.4, are both `(a + b) // 2`. H.262 (02/2000) carries no
rounding-control bit, the operator carries the whole rule. The final add, 7.6.8,
sums prediction and coefficient data and saturates to 0..255.

Fixture expectations for `tests/mpeg2_motion.rs` (AC3), on unsigned 8-bit
reference samples.

| Trigger | Expected | Rejects |
|---------|----------|---------|
| Horizontal half, reference 10 and 21 | (10 + 21) // 2 = 15.5, away from zero, 16 | Truncating division, which gives 15 |
| Vertical half, reference 10 and 30 | 20, the sum is even and both operators agree | Nothing, a sanity row against silent asymmetry |
| Both, reference rows 10, 20, 30, 35 | (10 + 20 + 30 + 35) // 4 = 95 // 4 = 23.75, 24 | Truncation, which gives 23. The nested two-tap route agrees here: R((10+20)/2) = 15 and R((30+35)/2) = 33, then R(48/2) = 24, the same gold, so this row does not separate the two routes |
| Both, reference rows 10, 11, 10, 10 | R(41/4) = 10.25, 10 | The nested route: R((10+11)/2) = 11 and R((10+10)/2) = 10, then R((11+10)/2) = R(10.5) = 11. With floor DIV made explicit, ((10+11+1) DIV 2 + (10+10+1) DIV 2 + 1) DIV 2 = 11 against (41+2) DIV 4 = 10 |
| B-picture combination, 10 and 21 | 16, the same `//` operator | A separate rounding rule invented for the combination |

For unsigned samples the MPEG-1 `(a + b + 1) >> 1` idiom happens to agree with
`//` on two-tap averages, and an unsigned four-tap `(sum + 2) >> 2` is
algebraically identical to nearest-quarter rounding with halves away from zero,
so no row above separates the two standards on unsigned input. The genuine
separation is the operator's behaviour on negative sums, which 8-bit unsigned
samples cannot reach. The implementer should import the operator, not the
idiom.

### Clause 7.6, motion compensation, H.262 (02/2000), in full

The half-sample rounding above is 7.6.4's. The rest of the clause follows,
transcribed for the prediction slices.

- 7.6, printed pp. 69 to 70. Predictions are formed from previously decoded
  pictures and combined with coefficient data. Intra macroblocks form no
  prediction, so p[y][x] is zero, and the final saturation still removes
  negative values from f[y][x]. An uncoded block or a skipped macroblock has
  f[y][x] zero, so the decoded samples are the prediction.
- 7.6.1, printed p. 70. Field prediction and frame prediction are the two
  major modes. Within a field picture all predictions are field predictions.
  A frame picture selects field or frame prediction per macroblock. 16x8
  motion compensation uses two motion vectors per macroblock, the first for
  the upper 16x8 region and the second for the lower, and shall only be used
  with field pictures. Dual prime encodes one motion vector and a small
  differential, derives a prediction from two reference fields, and shall only
  be used in P-pictures where no B-pictures lie between the predicted and the
  reference fields or frames.
- 7.6.2.1, printed pp. 70 to 72. In P-pictures field prediction uses the two
  most recently decoded reference fields, one top and one bottom. Predicting
  the second field picture of a coded frame uses the most recent reference
  field, which is the first field picture of the same frame, and the earlier
  reference field beside it. Field prediction in B-pictures uses the two
  fields of the two most recently reconstructed reference frames.
- 7.6.2.2, printed p. 73. Frame prediction in P-pictures uses the most
  recently reconstructed reference frame. In B-pictures it uses the two most
  recently reconstructed reference frames.
- 7.6.3, printed p. 73. The decoder keeps four motion vector predictors
  PMV[r][s][t]. Table 7-7 gives the indices: r 0 is the first motion vector of
  the macroblock and r 1 the second, s 0 forward and s 1 backward, t 0
  horizontal and t 1 vertical. r also takes 2 and 3 for the derived dual-prime
  vectors, which have no predictors.
- 7.6.3.1, printed p. 74, decodes each component by any process equivalent to
  the following, and updates the predictor.

  ```text
  r_size = f_code[s][t] - 1
  f = 1 << r_size
  high = (16 * f) - 1
  low = (-16) * f
  range = 32 * f
  if ((f == 1) || (motion_code[r][s][t] == 0))
      delta = motion_code[r][s][t];
  else {
      delta = ((Abs(motion_code[r][s][t]) - 1) * f) + motion_residual[r][s][t] + 1;
      if (motion_code[r][s][t] < 0) delta = -delta;
  }
  prediction = PMV[r][s][t];
  if ((mv_format == field) && (t == 1) && (picture_structure == Frame picture))
      prediction = PMV[r][s][t] DIV 2;
  vector'[r][s][t] = prediction + delta;
  if (vector'[r][s][t] < low)  vector'[r][s][t] = vector'[r][s][t] + range;
  if (vector'[r][s][t] > high) vector'[r][s][t] = vector'[r][s][t] - range;
  if ((mv_format == field) && (t == 1) && (picture_structure == Frame picture))
      PMV[r][s][t] = vector'[r][s][t] * 2;
  else
      PMV[r][s][t] = vector'[r][s][t];
  ```

  The bitstream shall keep delta, vector'[r][s][t] and the updated PMV[r][s][t]
  in [low:high]. The DIV is 4.1's division toward minus infinity.
- 7.6.3.2, printed p. 74, with Table 7-8, printed p. 75. In frame pictures
  the vertical component of a field motion vector is restricted to half the
  range its f_code supports, so the doubled predictor stays usable for a later
  frame vector. Table 7-8 gives, for f_code 1 to 9, the vertical field vector
  ranges in frame pictures [-4 : +3.5] to [-1024 : +1023.5] and every other
  case [-8 : +7.5] to [-2048 : +2047.5]. f_code 0 is forbidden, 10 to 14 are
  reserved, and 15 is "Used when a particular f_code[s][t] will not be used".
- 7.6.3.3, printed pp. 74 to 75, with Table 7-9, printed p. 75, updating the
  predictors in frame pictures once every vector of the macroblock is decoded.
  Frame-based intra, frame_motion_type absent: PMV[1][0][1:0] = PMV[0][0][1:0],
  and with concealment_motion_vectors zero every predictor is set to zero.
  Frame-based forward and backward: PMV[1][0] = PMV[0][0] and PMV[1][1] =
  PMV[0][1]. Frame-based forward only: PMV[1][0] = PMV[0][0]. Frame-based
  backward only: PMV[1][1] = PMV[0][1]. Frame-based with neither, which only
  occurs in a P-picture: every predictor is set to zero. Field-based with any
  direction: none. Dual prime, forward only: PMV[1][0] = PMV[0][0].
- 7.6.3.4, printed p. 76. Every predictor resets to zero at the start of each
  slice, whenever an intra macroblock without concealment motion vectors is
  decoded, in a P-picture when a non-intra macroblock with
  macroblock_motion_forward zero is decoded, and in a P-picture when a
  macroblock is skipped. A B-picture therefore resets only at a slice start and
  at an intra macroblock without concealment vectors.
- 7.6.3.5, printed p. 76. In a P-frame picture a macroblock with
  macroblock_motion_forward and macroblock_intra both zero predicts
  Frame-based with the zero frame vector, and the predictors reset.
- 6.3.17, printed p. 57, the skipped macroblock rule for B-pictures: there
  shall be no skipped macroblocks immediately following a macroblock in which
  macroblock_intra is one. The syntax does not allow the first or the last
  macroblock of a slice to be skipped.
- 6.3.10, printed p. 48, the f_code rules by picture type: in an I-picture
  without concealment vectors every f_code[s][t] shall be 15, and in an I- or
  P-picture f_code[1][t] shall be 15. The clause sets no rule for a B-picture,
  so a B-picture that predicts in one direction alone may carry 15 for the
  other, which Table 7-8's "not used" row allows.
- 7.6.3.6, printed pp. 76 to 77, dual prime additional arithmetic. dmvector[t]
  takes only -1, 0 or +1. m[parity_ref][parity_pred] is the field distance of
  Table 7-11, printed p. 77: for picture_structure 11 (frame) with
  top_field_first 1, m[1][0] is 1 and m[0][1] is 3, with top_field_first 0,
  m[1][0] is 3 and m[0][1] is 1. For picture_structure 01 (top field), m[1][0]
  is 1. For picture_structure 10 (bottom field), m[0][1] is 1.
  e[parity_ref][parity_pred] is the vertical shift adjustment of Table 7-12,
  printed p. 78: e[0][1] is +1 and e[1][0] is -1. The opposite-parity vector
  is

  ```text
  vector'[r][0][0] = ((vector'[0][0][0] * m[parity_ref][parity_pred]) // 2) + dmvector[0];
  vector'[r][0][1] = ((vector'[0][0][1] * m[parity_ref][parity_pred]) // 2)
                     + e[parity_ref][parity_pred] + dmvector[1];
  ```

  A field picture needs one such vector, r = 2. A frame picture needs two, the
  top field using r = 2 and the bottom field r = 3. The same-parity prediction
  uses the encoded vector'[0][0][1:0] in both cases.
- 7.6.3.7, printed p. 78, scales the vectors for chrominance. 4:2:0 halves
  both components with the truncating `/` of 4.1. 4:2:2 halves only the
  horizontal. 4:4:4 leaves both unchanged.
- 7.6.4, printed pp. 79 to 80, forming predictions, transcribed in the
  half-sample subsection above with its int_vec and half_flag formation:
  `int_vec[t] = vector[r][s][t] DIV 2` toward minus infinity, `half_flag[t]`
  set when the component is odd. motion_vertical_field_select 0 reads the top
  reference field and 1 the bottom.
- 7.6.5, printed pp. 80 to 81, the motion vectors each prediction mode carries,
  in bitstream order. Table 7-13, field pictures: Field-based intra with
  concealment carries vector'[0][0][1:0] for concealment only, Field-based
  forward carries vector'[0][0][1:0], Field-based backward vector'[0][1][1:0],
  Field-based with both flags both, Field-based with neither flag carries the
  (0, 0) vector of 7.6.3.5. 16x8 MC carries vector'[0][0] and vector'[1][0]
  forward for the upper and lower regions and vector'[0][1] and vector'[1][1]
  backward when macroblock_motion_backward is set. Dual prime carries
  vector'[0][0][1:0] and derives vector'[2][0][1:0]. Table 7-14, frame
  pictures: Frame-based as the field rows with the whole frame, Field-based in
  a frame picture carries vector'[0][0] and vector'[1][0] for the top and
  bottom fields forward and vector'[0][1] and vector'[1][1] backward, and Dual
  prime carries vector'[0][0][1:0] once and derives vector'[2][0] for the top
  field and vector'[3][0] for the bottom.
- 7.6.6, printed p. 81, skipped macroblocks. A skipped macroblock is one for
  which no data is encoded, part of a coded slice, and the decoder forms a
  prediction for it and uses it as the decoded samples. Except at the start of
  a slice, macroblock_address - previous_macroblock_address - 1 gives the
  number skipped. There shall be none in I-pictures outside the scalable
  cases. P field picture, printed p. 81: predict as if field_motion_type were
  Field-based, from the field of the same parity, reset the predictors to
  zero, and use a zero motion vector. P frame picture, printed p. 82: predict
  as if frame_motion_type were Frame-based, reset the predictors, zero vector.
  B field picture, printed p. 82: predict as if Field-based from the same
  parity field, keep the direction of the previous macroblock, leave the
  predictors alone, and take the vectors from the predictors. B frame picture,
  printed p. 82: predict as if Frame-based, keep the previous direction, take
  the vectors from the predictors.
- 7.6.7, printed pp. 82 to 83, combining. 7.6.7.1, simple frame predictions,
  averages forward and backward predictions in B-pictures with
  `(forward + backward) // 2`. 7.6.7.2, simple field predictions, averages the
  same way. 7.6.7.3, 16x8, forms separate predictions for the upper and lower
  regions and combines them the same way when both directions are present.
  7.6.7.4, dual prime, printed p. 83, averages the same-parity and
  opposite-parity predictions with the same `(a + b) // 2`. The chrominance
  prediction sizes follow 7.6.7.1 to 7.6.7.4.
- 7.6.8, printed p. 83, adds prediction and coefficient data:
  `d[y][x] = f[y][x] + p[y][x]` saturated to 0 to 255.
- 7.6.3.8, printed p. 78, semantic restriction. The bitstream shall only
  demand predictions from slices actually encoded in the reference. Under the
  restricted slice structure this says a reconstructed motion vector shall not
  refer to samples outside the boundary of the coded picture. The plan's
  refusal of a vector outside its reference reads this restriction.

#### Field pictures, the rules slice 5 reads

Transcribed from the printed pages for the field picture decode of
`picture.rs`, beside the 7.6 items above that already cover field pictures.

- 6.1.1.4.1, printed p. 12. Field pictures occur in pairs, one top field
  followed by one bottom field or one bottom field followed by one top field,
  and together constitute a coded frame. When the first picture of the coded
  frame is a P-field picture the second shall also be a P-field picture, and
  when it is a B-field picture the second shall also be a B-field picture.
  6.1.1.4, printed p. 12, calls a pair whose first field is an I-picture and
  whose second is an I- or P-picture a coded I-frame.
- 6.1.3, printed p. 20. "In field pictures, each picture only contains lines
  from one of the fields. In this case each block consists of lines taken from
  successive lines in the picture as illustrated by Figure 6-13." So a field
  macroblock's blocks are frame organised within the field, and field line l
  of the top field is frame line 2 l, of the bottom field 2 l + 1, 6.1.1.3.
- 6.3.5, printed p. 40. With progressive_sequence 1 "the coded video sequence
  contains only progressive frame-pictures".
- 6.3.10, printed pp. 49 to 50. In a field picture top_field_first shall be 0,
  frame_pred_frame_dct shall be 0 and repeat_first_field shall be 0.
  progressive_frame 1 requires picture_structure Frame. The syntax elements
  each field picture of a pair may set independently are the four f_codes,
  intra_dc_precision, concealment_motion_vectors, q_scale_type,
  intra_vlc_format, alternate_scan, vbv_delay and temporal_reference.
- 6.3.16, printed p. 55. slice_vertical_position is "the vertical position in
  macroblock units of the first macroblock in the slice", mb_row =
  slice_vertical_position - 1 below 2800 lines, so in a field picture it
  counts the field's macroblock rows, (vertical_size + 31) / 32 of them by
  6.3.3.
- 7.6.3.1, printed p. 74, as transcribed above: the halving and doubling of the
  vertical predictor apply only when picture_structure is Frame picture, so in
  a field picture every vector and predictor counts the field's lines.
- Table 7-10, printed p. 76, updating the predictors in field pictures.
  Field-based intra, field_motion_type absent and assumed Field-based:
  PMV[1][0][1:0] = PMV[0][0][1:0], and with concealment_motion_vectors zero
  every predictor is set to zero. Field-based forward and backward: PMV[1][0]
  = PMV[0][0] and PMV[1][1] = PMV[0][1]. Field-based forward only: PMV[1][0] =
  PMV[0][0]. Field-based backward only: PMV[1][1] = PMV[0][1]. Field-based with
  neither, which only occurs in a P-picture: every predictor is set to zero.
  16 x 8 MC with any direction: none. Dual prime, forward only: PMV[1][0] =
  PMV[0][0].
- 7.6.3.5, printed p. 76. In a P-field picture a macroblock with
  macroblock_motion_forward and macroblock_intra both zero predicts
  Field-based, with the zero field vector, from the field of the same parity
  as the field being predicted, and the predictors reset. "In the case that a
  P-field picture is used as the second field of a frame in which the first
  field is an I-field picture" four semantic restrictions ensure prediction is
  made from the I field picture alone: no macroblock with
  macroblock_motion_forward and macroblock_intra both zero, no dual prime, no
  field prediction whose motion_vertical_field_select indicates the same
  parity as the field being predicted, and no skipped macroblocks.
- 7.6.3.9, printed p. 79. Concealment vectors are used, if at all, as if
  field_motion_type were Field-based in a field picture, so an intra
  macroblock's concealment vector in a field picture carries its
  motion_vertical_field_select, Table 7-13's intra row and 6.2.5.2.
- 7.6.7.2 to 7.6.7.4, printed pp. 82 to 83, the 4:2:0 chrominance prediction
  sizes in a field picture: simple field prediction 8 samples by 8 lines,
  16 x 8 MC 8 samples by 4 lines for each region, and dual prime 8 samples by
  8 lines.

### Clause 8, Main profile and the Main and High levels, H.262 (02/2000)

Clause 8 opens at printed p. 106. profile_and_level_indication of the
sequence extension, Table 8-1 printed p. 108, is bit 7 the escape bit, bits 6
to 4 the profile identification and bits 3 to 0 the level identification.
Table 8-2, printed p. 108: identification 101 Simple, 100 Main, 011 SNR
Scalable, 010 Spatially Scalable, 001 High, the rest reserved. Table 8-3,
printed p. 108: 1010 Low, 1000 Main, 0110 High 1440, 0100 High, the rest
reserved. With the escape bit 0, a numerically larger identification is a
subset of a numerically smaller one. Table 8-4, printed p. 109, defines the
escape-bit forms, among them 10000101 the 4:2:2 profile at Main level.

The Main profile constraints, Table 8-5 printed p. 110, Main column: chroma
format 4:2:0, frame_rate_extension_n and d 0, aspect_ratio_information 0001,
0010 or 0011, picture_coding_type I, P and B, no sequence_scalable_extension,
intra_dc_precision 8, 9 or 10 bits, and the restricted slice structure of
6.1.2.2. Table 8-6, printed p. 110, bounds a macroblock at 4608 bits for
4:2:0, with at most two macroblocks in each horizontal row exceeding it.

The level constraints, Table 8-8 printed p. 112, for frame pictures:
f_code[0][0] and f_code[1][0] in 1 to 7 at Low, 1 to 8 at Main and 1 to 9 at
High-1440 and High, and f_code[0][1] and f_code[1][1] in 1 to 4 at Low and
1 to 5 at Main, High-1440 and High, with the vertical vector range of
7.6.3.1 and Table 7-8, -64 to 63.5 at Low and -128 to 127.5 at Main,
High-1440 and High. For field pictures the vertical f_codes are 1 to 3 at
Low and 1 to 4 at Main, High-1440 and High, and the vertical vector range
-32 to 31.5 at Low and -64 to 63.5 at Main, High-1440 and High.
frame_rate_code is 1 to 5 at Main and 1 to 8 at High. For Simple profile
bitstreams without B-pictures the backward f_codes shall be 15. The four
levels' f_code bounds are the transcription of H.262 (02/2012) Table 8-8
that `.claude/reviews/F-242-AC14-review.md` checked against the standard's
text.

Table 8-11, printed p. 114, bounds the sampling density: at Main level 720
samples per line, 576 lines per frame and 30 frames per second, and at High
level 1920 samples per line, 1088 lines per frame and 60 frames per second.
Table 8-12, printed p. 115, bounds the luminance sample rate at 10 368 000
samples per second for Main and 62 668 800 for High, where the rate P is

```text
progressive_sequence == 1:
  P = (16 * ((horizontal_size + 15) / 16)) * (16 * ((vertical_size + 15) / 16)) * frame_rate
progressive_sequence == 0:
  P = (16 * ((horizontal_size + 15) / 16)) * (32 * ((vertical_size + 31) / 32)) * frame_rate
```

The four DICOM MPEG-2 transfer syntaxes are MPEG2 MP@ML and MP@HL, PS3.5
8.2.5 and 8.2.6, so the profile identification shall be 100 and a chroma
format other than 4:2:0 or a scalable extension is outside both. The level
identification MP@ML and MP@HL name is 1000 or 0100, and the session also
accepts 1010 Low and 0110 High 1440, each held to its own Table 8-11 bound,
because a Main profile stream at a level below the one a transfer syntax
names is within it by Table 8-3's subset sentence, the plan's lead
amendment on the session. PS3.5 8.2.5 states the rows and columns
consistent with MP@ML as at most 720 by 480 at 30 per second or 720 by 576 at
25 per second, and 8.2.6 states MP@HL rows of 720 or 1080 with columns 1280
or 1920.

### Program stream and PES headers, H.222.0 (08/2023)

Facts, from Tables 2-21, 2-22, 2-39, 2-40 and their semantics clauses.

- Pack start code 0x000001BA, 2.5.3.4. After it, Table 2-39: two bits `01`, SCR
  base 33 bits as 3, 15 and 15 with a marker bit after each part, SCR extension
  9 bits with a marker, `program_mux_rate` 22 bits in units of 50 bytes per
  second, a marker, a marker, 5 reserved bits, `pack_stuffing_length` 3 bits,
  at most 7 stuffing bytes.
- System header start code 0x000001BB, 2.5.3.6. Program stream end code
  0x000001B9, 2.5.3.2.
- PES packet, Table 2-21 and 2.4.3.7: prefix 0x000001, stream_id 8 bits, video is
  `1110 xxxx`, Table 2-22, PES_packet_length 16 bits counting the bytes after the
  length field, where 0 is unbounded and allowed only in transport streams. The
  optional header begins with `10`, then the flags and `PES_header_data_length`.
  PTS is `0010` or `0011` followed by 33 bits as 3, 15 and 15 with markers, DTS is
  `0001` followed by 33 bits the same way.
- Time model, 2.5.2, equations 2-18 to 2-20: `SCR_base = ((system_clock_frequency
  * t) DIV 300) mod 2^33` and `SCR_ext = ((system_clock_frequency * t) DIV 1)
  mod 300`, and equation 2-18 combines them as `SCR = SCR_base * 300 +
  SCR_ext`. The combined value counts system-clock ticks at the source's
  declared `system_clock_frequency`, nominally 27 MHz, which 2.4.2 bounds to
  27 000 000 ± 810 Hz. `SCR_base` alone counts units of 300 ticks, nominally
  90 kHz. At t = 1 s, base 90000 with extension 0 combines to 27000000 ticks,
  not 90000.
- Pack header syntax, Table 2-39, 2.5.3.4, after the 32-bit pack_start_code
  0x000001BA: two check bits '01', SCR base parts 3, 15 and 15 with a marker
  after each, SCR extension 9 with a marker, program_mux_rate 22 with a
  marker, a second marker, 5 reserved bits, pack_stuffing_length 3, then
  pack_stuffing_length stuffing bytes of '1111 1111', at most 7, and a system
  header when the next bits are its start code. program_mux_rate is measured
  in units of 50 bytes per second and 0 is forbidden, 2.5.3.4.
- System header syntax, Table 2-40, 2.5.3.5, after the 32-bit
  system_header_start_code 0x000001BB: header_length 16, a marker, rate_bound
  22 with a marker, audio_bound 6, fixed_flag, CSPS_flag,
  system_audio_lock_flag, system_video_lock_flag, a marker, video_bound 5,
  packet_rate_restriction_flag 1, 7 reserved bits, then a loop of stream_id 8
  with '11', P-STD_buffer_bound_scale 1 and P-STD_buffer_size_bound 13 per
  stream.
- MPEG_program_end_code 0x000001B9 terminates the program stream, 2.5.3.2.
- PES_packet_length 0, meaning unbounded, is allowed only where the payload is
  video inside transport stream packets, 2.4.3.7. A program stream and a bare
  PES stream declare the length of every video PES packet.

### The program stream and the bare PES in the sample table

H.222.0 2.4.3.7 stamps one access unit per PES packet: for H.262 video the
PTS "shall refer to the access unit containing the first picture start code
that commences in this PES packet". A picture start code commences in a PES
packet when its first byte is present in the packet. Every access unit after
the first in one packet has no timestamp of its own, and the standard gives no
rule for inventing one.

The synthetic clips carry more than one access unit per PES packet. The
program stream form of `mpeg2_gop4` holds six video PES packets for twelve
access units, and its bare PES form holds one PES packet for all twelve, with
PTS_DTS_flags 00 and no timestamp anywhere. A table that stamped the first
access unit of each packet and interpolated the rest would invent timestamps
the container does not carry, and a table that stamped the first and refused
the rest could not open these conformant files at all. The rule this build
takes, consistent with the transport stream demuxer's refusal to interpolate
one, is that a program stream and a bare PES are framings of the elementary
stream and contribute no presentation times: the PES headers are parsed and
their syntax checked, the payloads are reassembled in order, and the sample
table counts presentation positions with no timescale, exactly as a bare
elementary stream does. The transport stream keeps its timestamps because
each of its access units commences in its own PES packet in the clips this
repository carries, and the MP4 keeps the container's own composition times.
The recorded working for `mpeg2_gop4.mpg` is in `tests/video_demux.rs` beside
the AC6 assertions.

### Worked header fixtures for AC6

| Trigger | Expected bytes | Rejects |
|---------|---------------|---------|
| Pack header, SCR_base = 90000, SCR_ext = 0, mux rate 3750 (187500 bytes per second), no stuffing | `00 00 01 BA 44 00 16 FC 84 01 00 3A 9B F8` | Reading 0xBA as a video PES, which needs stream_id `1110 xxxx`, an MPEG-1 pack layout with its `0010` prefix, a mux rate read in plain bytes per second, unchecked marker bits |
| Video PES, stream_id 0xE0, PTS only, `PES_header_data_length` 5, PTS 5400000 (60 s), empty payload | `00 00 01 E0 00 08 80 80 05 21 01 49 CB 81` | A `PES_packet_length` that includes the 6-byte prefix, ignoring the `10` check bits, accepting a stream_id outside `1110 xxxx`, unchecked PTS marker bits |
| SCR base 90000 in Table 2-39's three parts | 000 (bits 32..30), 000000000000010 (bits 29..15), 101111110010000 (bits 14..0) | A part boundary read at the wrong bit offset |
| PTS 5400000 in Table 2-21's three parts | `0010` + 000, 000000010100100, 110010111000000, giving bytes 21 01 49 CB 81, markers only at bits 7, 23 and 39 of the 40-bit field, one after each part | The marker bits read as value bits, a fourth marker demanded at bit 15, which is a PTS[29..15] value bit, a 32-bit PTS read |
| PTS 0 in Table 2-21's three parts | 21 00 01 00 01, whose bit 15 is 0 payload data | Requiring a 1 at bit 15, which rejects this valid field |

Both fixtures were encoded by hand here and re-checked by independent
arithmetic, and the byte strings are what AC6's synthetic clips assert at
demux.

### The decoding session, slice 6

Slice 6 adds `ocelli-codec/src/video/mpeg2/session.rs`, Approach step 6 of
the plan. The clauses it reads were transcribed from H.262 (02/2000) for
this slice, printed pages as the editions table above gives them.

Corrected in this slice: the chroma_format row of the 6.2.2.3 table above
read 00 as 4:2:0. Table 6-5, printed p. 41, gives 00 reserved, 01 4:2:0, 10
4:2:2 and 11 4:4:4. The splitter does not read the field and no decoder
code read the wrong value, so the session's check is the first reader.

Transcribed, H.262 (02/2000).

- 6.1.1.4, printed p. 12. "An I-frame picture or a pair of field pictures,
  where the first field picture is an I-picture and the second field
  picture is an I-picture or a P-picture, is called a coded I-frame. A
  P-frame picture or a pair of P-field pictures is called a coded P-frame.
  A B-frame picture or a pair of B-field pictures is called a coded
  B-frame."
- 6.1.1.4.1, printed p. 12. Field pictures occur in pairs, one top and one
  bottom in either order, and together constitute a coded frame.
- 6.1.1.6, printed pp. 12 to 13. In repeat sequence headers every data
  element but the quantisation matrices shall have the values of the first
  sequence header, and every element of the sequence_extension after a
  repeat sequence_header shall have the values of the first.
- 6.1.1.7, printed p. 13. "In the coded bitstream, the first coded frame
  following a group of pictures header shall be a coded I-frame."
- 6.1.1.11, Frame re-ordering, printed p. 16. "The first coded frame after
  a sequence header shall not be a B-frame." If the current frame in coded
  order is a B-frame, the output frame is that B-frame. If it is an I-frame
  or a P-frame, the output frame is the previous I-frame or P-frame if one
  exists, and none at the start of the sequence. The final I-frame or
  P-frame is output after the last coded frame. The clause's example: coded
  1I 4P 2B 3B 7P 5B 6B 10I 8B 9B 13P 11B 12B, displayed 1 to 13.
- 6.3.8, printed p. 46. closed_gop 1 says the first consecutive B-pictures
  immediately following the first coded I-frame after the group of
  pictures header use only backward prediction or intra coding.
  broken_link 1 says those B-pictures "may not be correctly decoded because
  the reference frame which is used for prediction is not available".
- 6.3.9, printed p. 47, as the clause 6 list above records it.
- 7.6.1, printed p. 71. Dual-prime "shall only be used in P-pictures where
  there are no B-pictures between the predicted and reference fields or
  frames".
- 7.6.2.1, printed p. 71. A P picture predicts from the most recently
  decoded reference top field and bottom field, which for a first field or
  a frame picture are the two fields of one reconstructed frame.
- Table 8-11, printed p. 114, Main profile column, enhancement layer:
  High 1920 samples per line and 1088 lines per frame, High 1440 1440 by
  1088, Main 720 by 576, Low 352 by 288. The bounds read horizontal_size
  and vertical_size.

The session, as built.

- `Mpeg2Session::open(&SampleTable, &[u8])` and `decode_to(&mut self,
  sample, out: &mut Frame)`. No Rust `VideoStream` type exists. F-241's
  `VideoStream` is the TypeScript input of `packages/core/src/video.ts`, and
  item 1 of F-241's plan names the decode session that interface owns.
  `Mpeg2Session` is that session for MPEG-2, and the plan's `PlaneBuffer` is
  the picture layer's `Frame`, three 8-bit planes at the macroblock-aligned
  coded size.
- Sample n is `table.samples()[n]`, decoded at its `decode_index`. `open`
  derives 6.1.1.11's display order from the coded order and refuses a
  table whose presentation order differs.
- One sample is one coded frame. Two field pictures in a sample are paired
  through one held `FirstField`, a lone field is refused as incomplete,
  and every refusal drops the held field. A sample with more picture
  headers than one coded frame holds, one frame picture or two field
  pictures, keeps only the first two's records and is refused by name
  when it is decoded, "a sample with more pictures than one frame", so a
  sample packed with picture start codes cannot grow the session's heap.
- The session reports its own retained heap, `retained_bytes()`: the
  capacity, not the length, of every `Vec` it keeps, times its element's
  size. `open` shrinks each table to its length once it is built, but
  `shrink_to_fit` does not guarantee that the capacity becomes the
  length, so the report reads each table's own capacity. The decoded
  reference frames a decode leaves in the state are working storage the
  frame budget charges, and are not counted.
- References. A P-frame reads the most recent I-frame or P-frame forward.
  A B-frame reads the most recent backward and the one before it forward,
  except the leading B-frames of a group whose closed_gop or broken_link is
  1, which get no forward reference. An I-frame coded as an I field and a
  P field gets none either, 7.6.3.5.
- Random access points are plan item 1's, narrowed by 6.3.11: an I-frame
  after a sequence header, or after a group header with no quant matrix
  extension since the sequence header. A decode starts at the latest random access point at
  or before the earliest frame the target needs, with the matrices of its
  sequence header, and resets the matrices at every sequence header on the
  way. A B-frame other than the target is skipped unless it carries a quant
  matrix extension. A decode that starts at an I-frame can pass a leading
  B-frame of an open group whose forward reference comes before that
  I-frame. When it carries a quant matrix extension the decode reads the
  extension from its headers alone and applies the download, which 6.3.11
  keeps for every later picture, because the B-frame cannot decode without
  its forward reference and no picture predicts from it.
- A refused picture leaves `out` unwritten and drops the held first field. A
  refused I-frame or P-frame drops the decoded state, and the next request
  restarts at a random access point with a sequence header's matrices. A
  refused B-frame is no reference, so the session applies its quant matrix
  extension's download from its headers alone, which 6.3.11 keeps for every
  later picture, and keeps its state. A target, I-frame or P-frame whose
  reference the decode does not hold is refused by name, an invariant the
  start rule keeps.
- `open` refuses, before any frame is allocated: no sequence header first,
  an escaped profile_and_level_indication, a profile other than Main, a
  level above High or a reserved level, 4:2:2, 4:4:4 or a reserved
  chroma_format, a sequence_scalable_extension, a size above F-239's
  `MAX_PIXELS` of 8192 by 8192, a size above the level's Table 8-11 bound,
  a repeat sequence header that changes a field 6.1.1.6 holds, a group
  whose first frame is a known P-frame or B-frame and a B-frame first
  after a sequence header.
- The elementary stream splitter, `headers.rs::access_units`, which every
  container but MP4 runs over its reassembled stream and MP4 runs over its
  first sample, cuts one access unit per coded frame. Two field pictures of
  opposite parity are one access unit, 6.1.1.4.1. A field that no second
  field of its coded frame follows is an access unit of its own, which the
  session refuses as an incomplete coded frame. Every sample decoded
  through it up to the next random access point is refused too, plan item
  1, and the rest of the stream decodes. The next picture is no second
  field when a sequence header, a group header or the end of the stream
  comes first, when it is a frame picture, when it is a field of the first
  field's parity, 6.1.1.4.1, and when, with low_delay 0, it carries
  another temporal_reference, because 6.3.9's simple specification gives
  the two fields one. That picture then opens the next access unit, so a
  lone field is a sample of its own in every container, as it is in MP4,
  and a lost field costs samples up to the next random access point rather
  than the stream. The splitter reads low_delay from the sequence
  extension. With low_delay 1, 6.3.9's general specification gives the
  second field of a big picture (N + K) % 1024, K the VBV re-examinations
  of C.7, which the stream does not carry, and its NOTE 1 says the two then
  differ, so no relation is checked. The refusal that named field pictures
  outside MP4 as unsupported is gone.
- 6.3.1 puts a picture_coding_extension immediately after every
  picture_header, and one outcome holds whichever picture came before. A
  picture header that user data, a slice, another extension, another
  header or the end of the stream follows instead is an access unit of its
  own, from its prefix to the next header, so the stream opens. A coding
  extension later in it is not read, so no field pairs with it. A picture
  that a header follows before its first slice is a sample of its own too,
  because 6.2.3.7's picture_data() holds at least one slice().
- A picture whose picture header or picture coding extension cannot be
  read is still a sample, wherever the splitter finds its picture start
  code. That covers a cut inside either header, a coding extension cut
  right after its 00 00 01 B5, a picture_coding_type of 000, 100 or 101 to
  111, which Table 6-12 forbids, says shall not be used or reserves, a
  full_pel_forward_vector of 1 or a forward_f_code other than 111, which
  6.3.9 forbids, and a reserved picture_structure. The splitter never
  fails on it and never drops it, and a coding extension too short for its
  picture_structure leaves the picture without one.
- A header too short for its temporal_reference is placed once its group
  of pictures is known, and the pictures after it count from the picture
  before it. 6.3.9's simple specification, for low_delay 0, counts each
  frame up by one in display order, from zero after a group of pictures
  header, and only that header anchors the count. A short header never
  takes a value its group's known counts leave open, headed or not: a
  frame lost mid-group, as B-frame thinning or a lost PES packet loses
  one, leaves a gap the syntax cannot tell from a real one, and a short
  header placed in it shifts every known frame above it one index late
  without a flag, as in I0 P3 B1 X with B2 lost, where a filled X would
  show P3 one index late. Each short header instead takes a count past
  its group's highest, one apart, so it is unique by construction and
  past every real count of the group however long the group is, and the
  picture layer refuses it wherever it sits, because it is too short for
  its picture_coding_type. A known frame's index depends on where a
  short header could really sit. While a group holds any short header
  the zero anchor of 6.3.9 is never trusted, headed or not: a short
  header coded before a known reference of its group cannot display past
  that reference, 6.1.1.11, so its count can sit below zero, as a lost
  leading B1023 does, or between the known counts. The marking therefore
  starts from the group's lowest known count minus the short headers,
  which every known count of the group sits above, so in the elementary
  stream, the program stream and bare PES, the three containers whose
  order comes from the splitter, every known frame of a group that holds
  a short header is refused when it is asked for: "a frame whose display
  position an unreadable picture header leaves unknown". A group with no
  short header keeps every index and decodes.
  MP4 and the transport stream take their order from the container.
- The session keeps the picture layer's reading of each picture's coding
  type and structure, so `open` does not refuse the stream for it. A
  sample whose coding type is unknown is no random access point.
  6.1.1.11's order check reads it both as a B-frame and as a reference,
  passes the table when some reading shows the known frames in its order,
  and does not check the unknown frame's own position. A forward and
  backward pass over the readings at each unknown frame finds which kinds
  some passing reading gives it. One that only a B-frame reading allows is
  planned as a B-frame, which no picture predicts from, so the decode
  passes over it, but only in the elementary stream, the program stream
  and bare PES, whose order the stream's own temporal_reference decided.
  In MP4 and the transport stream the container's times decided the
  order, and the check cannot verify an order through an unknown frame,
  so there an unknown frame is always planned as a reference. Any other,
  and every unknown frame of those three containers, is planned as a
  reference, so every sample decoded through it is refused up to the next
  random access point, plan item 1, with that picture's name. Asked for
  itself with no random access point before it, the sample names its own
  fault, and the samples behind it name plan item 1.
- A sequence header or group of pictures header cut by the next start
  code keeps the sample boundary, and its sample is refused when any
  decode reaches it: "a sequence header cut short", "a sequence extension
  cut short" or "a group of pictures header cut short". The samples
  decoded through it are refused by the same name. A repeat sequence
  header that cannot be read leaves 6.3.11's matrices unknown, so no frame
  is a random access point until the next readable sequence header, and
  the stream resumes there.
- That sample is refused by name when it is decoded, and `out` keeps its
  frame. The session's stream places a sequence_end_code between each two
  samples, and hands the picture layer each picture's bytes with the start
  code that follows them: the next picture's in its own sample, or that
  sequence_end_code. No byte of another sample is ever read with a
  picture, so in an MP4, where the container sets the sample's end, a
  picture cut at its sample's end is refused rather than completed from
  the next sample's bytes, and a whole picture before a sample that opens
  with stray bytes or a slice start code decodes. A cut gets one name
  whether the container ends the sample or a start code inside it does.
  `Truncated { "MPEG-2 video" }` names only a cut by the end of the
  stream. Every other cut is `Malformed { "MPEG-2 video", ... }`, named
  for the structure the start code cut short: "a picture header that a
  start code cuts short", "a picture coding extension that a start code
  cuts short", "a quant matrix extension that a start code cuts short" and
  "a slice cut short before its end". A header that user data, a slice or
  another header follows is "no picture coding extension where the
  specification requires one", another extension there is "an extension
  whose identifier is not the picture coding extension", and a picture
  with no slice is "a picture with no slice, which 6.2.3.7's picture_data
  forbids". A picture header field that 6.3.9 forbids keeps the picture
  layer's own name: "a forbidden picture_coding_type" for 000, "a reserved
  picture_coding_type" for 101 to 111, as Table 6-12 names them, "a
  picture_coding_type of 100, which the specification forbids", "a
  full_pel_forward_vector of one, which shall be zero" and "a
  forward_f_code, which shall be 111".
- What still refuses the stream: a first sequence header or extension
  that cannot be read, since the stream's description is read from it, no
  picture start code, a sample with no picture, and a slice with no
  picture header before it, `Malformed { "MPEG-2 video", "a slice with no
  picture header before it" }`. That slice opens no access unit and has
  no temporal_reference to order it by, 6.3.9, so it fits no sample.
  Bytes after the last picture's access unit that hold no picture start
  code, such as a trailing sequence header, open no sample.
- An access unit runs to the next unit's 0x000001 prefix and keeps the zero
  bytes before it. 5.2.3 lets those bytes be stuffing, and the last slice's
  coded bits may end in them: at intra_vlc_format 0 every intra block closes
  with Table B.14's End of Block '10', and Table B.15's '0110' also ends in
  '0', so a macroblock that ends one bit past a byte boundary puts its last
  '0' in a zero byte. Before slice 6 the splitter ended an access unit at its
  last non zero byte, which dropped that byte from `mpeg2_gop4.m2v`'s
  eighth access unit, byte 7490, and the hand-derived AC6 table recorded the
  short range. The final access unit runs to the end of the stream, so no
  byte is dropped there either, and the session needs no repair of its
  samples. The picture layer decodes a picture that ends at the end of its
  bytes.

Deliberately not checked: 7.6.1's dual-prime constraint. Whether a P picture
uses dual prime is a fact of its macroblocks that the picture layer does not
report, and 7.6.3.6 with Table 7-11 defines the decoder's arithmetic
whatever the stream does, so a stream that breaks it decodes by the clause
and not by a guess of the encoder's intent.

Deliberately not checked: a lost first field at low_delay 1. 6.3.9 NOTE 1
lets the two fields of one coded frame carry different temporal_reference
values at low_delay 1, so the syntax cannot tell a lost first field from a
legal pair. After a lost first field at low_delay 1 the splitter pairs
fields from different coded frames until the stream realigns at a frame
picture, a sequence or group header, or two fields of one parity, and
nothing refuses it there. 6.3.5 keeps B pictures out of a low_delay 1
sequence. Of 6.3.10's coding-type rule, which the picture layer applies to
a pair, only a P first field followed by an I second field breaks. An I and
P mispairing makes the P field a P second field after an I first field, and
7.6.3.5 forbids such a field same parity field prediction, dual prime,
macroblocks with neither motion nor intra coding, and skipped macroblocks.
The picture layer refuses each by name, and an ordinary P first field uses
them, so the mispairing is usually refused. A P and P mispairing decodes,
with a field from before the lost one as its same parity reference, and
nothing refuses it. An I and I mispairing decodes as a frame woven from two
coded frames' fields.

Tests: `tests/mpeg2_session.rs` over streams hand assembled in
`tests/mpeg2_stream/mod.rs`, which also writes the field-pair group as an
elementary stream, a program stream, a bare PES stream, a transport stream
and an MP4, all five giving one sample table and one set of frames. The
demuxer's `mpeg2_gop4` clip gives identical frames in all five containers.
A lost field, each 6.3.1 case after a frame picture and after a lone
field, each unreadable picture mid-stream and each picture the end of the
stream cuts run through the same five containers. A header too short
for its temporal_reference, cut after a B-frame and after a reference of
6.1.1.11's I P B B pattern, runs through the three containers whose order
comes from the splitter, at the end of the stream and mid-stream, with the
reviewer's I0 P3 X B2 and the two-gap I0 P4 X B2. An unheaded group with
a lost frame, the reviewer's I2 X B1 P5 B3 with B4 lost and the
no-group-header X P3 B1 B2 I6 B4 B5 P9 B7, refuses every known frame of
the group in those three containers, and a container's order never reads
an unknown frame as a B-frame in either MP4 order of coded I0 X B1. A
headed group whose own counts wrap below zero, the reviewer's I0 X B1023
P3 B1 B2, and a stand-in as a headed group's leading B-frame, the
reviewer's I1 X P3 B2, refuse every known frame of the group in those
three containers, and so does a stand-in coded before a known reference
of its group, the reviewer's I0 X P3 B1 B2, I0 X X P3 B1 B2, I0 X I1 I2
and I0 X X I1 I2, whose control puts B1023 where the stand-in stood and
decodes every frame at its own index. The unit test of the open values
asserts the known frames' counts, which frames are marked, and each
stand-in's refusal by its own name, never one fill order.
`retained_bytes` has a hand-reasoned floor on the committed clip, a
capped ceiling on the review's sample packed with 167 picture start
codes, and two exact sums whose element sizes come from
`std::mem::size_of`, on a three-sample stream where each sample carries
a sequence header and on one field-pair sample. The
per-sample records `open` reads before the per-sample cap applies, a
sample's start code units and picture ranges, are fallible like its
tables, and the cap's boundary is pinned beside them: a sample of two
field pictures opens and a sample of three pictures is refused by the
cap's own name. The MP4 sample-end
cases and a sequence header and a group of pictures header cut mid-stream
run through the session too. The splitter's pairing, its refusals, its
zero bytes and its placing of short headers have unit tests in
`headers.rs`, and the two exact sums of `retained_bytes` are unit tests
in `session.rs`, where the private record types they measure are
visible. The session's open refusals and two decode refusals are in
`tests/mpeg2_refuse.rs`.

### The targets, step 7

Step 7 replaces both targets' MPEG-2 refusal by playback. The registry
already reported the four MPEG-2 syntaxes as `Capability::Stream`, so no
registry row changed. Slices 7a to 7c are the shared crop and the folder
viewer. The `@ocelli/core` side does not extend the plain video module: the
operator decision of 2026-11-22 moved the Rust decoder to its own lazy
module, the `mpeg2-worker` feature of `ocelli-wasm`, built by
`bin/ocelli.sh wasm-mpeg2` into `crates/ocelli-wasm/pkg-mpeg2` and carried
at its measured 3177941 bytes in `ci/wasm-mpeg2-size.json`. A stream whose
worker should decode MPEG-2 is opened with the `mpeg2ModuleUrl` option
naming that module's URL, and a stream open without it is refused by name,
a `VideoControlRefused` naming `mpeg2ModuleUrl`, before the canvas
transfers. An MPEG-2 instance or DICOMweb input instead starts its worker
on the MPEG-2 module through the `moduleUrl` option. The plain module does
not include the MPEG-2 decoder. Its video target refuses the source with
worker code 3, "MPEG-2 video is not decoded in this build, reopen the
stream with the MPEG-2 module".

On the first Play of an explicitly opened MPEG-2 stream, the library can
credit the time already observed on its mounted canvas. The credit belongs
to a successfully presented frame in the current source epoch and canvas
revision. It requires the same visible owning document at acknowledgment
and at Play, with no pending source, frame, geometry or presentation choice.
The scheduler caps the credit at the next media PTS interval at the
selected rate, then starts from the successor's own PTS. Source changes,
failed owned operations, visibility changes, and explicit rate or range
changes retire the observation. Resume follows the ordinary schedule.

The converted RGB draw reads the validated triples directly on an exact
one-to-one grid. It requires the settled source, target and device extents
to agree, DPR one, Nearest, the skipped colour window and no mask. The
grid witness comes from the same f64 canvas-to-index geometry and requires
a unit basis and zero image-origin translation. The direct draw uses the
same byte conversion as the mapped draw, with clipping at the final byte
write. The mapped draw still handles other geometry, windows, masks,
interpolation and interactive refinement.

- The visible picture. H.262 (02/2000) 6.3.3 makes horizontal_size and
  vertical_size the size of "the displayable part" of the luminance and
  says it is left-aligned and top-aligned in the encoded pictures, and
  6.1.1.8 makes the 4:2:0 Cb and Cr matrices one half the Y matrix in both
  dimensions. `mpeg2::output::visible_i420` copies the top left
  `width` by `height` luminance samples and `width / 2` by `height / 2` of
  each chrominance plane out of the session's macroblock-aligned `Frame`
  into the tight I420 layout the video conversion reads, luminance then Cb
  then Cr. It moves bytes and computes no sample, and it refuses by name a
  zero or odd size, a size above the frame and planes that disagree with
  the frame. `tests/mpeg2_output.rs` holds a hand-numbered macroblock and
  the 56 by 56 `mpeg2_crop.m2v`, coded 64 by 64.
- The folder viewer decodes MPEG-2 in its local process, plan item 1.
  `PreparedFolderVideo::prepare` opens `Mpeg2Session` over the demuxed table,
  so every open refusal of AC10 is named at `/video-source`, and then drops
  its own copy of the stream, because the session holds one. The session,
  its last good `Frame` and the reused crop buffer sit behind one mutex, so
  a second request for the same source waits for the first. A decode that
  panics poisons that lock, and every later request for the source is then
  refused by name until it is evicted. The source's charge adds the
  session's own `retained_bytes()` report, read once `open` succeeds, as
  the bound on everything the session's tables hold: its stream copy, its
  per-sample coded frame, picture and display records, and each sequence
  header's four matrices. No layout of those private records is copied
  into the charge, and a sample packed with picture start codes, whose
  records past one coded frame the session drops, cannot grow it. The
  decoded frames are charged separately, because the report does not
  count them: five coded frames at 1.5 bytes per coded sample and the
  visible planes at 1.5 bytes per visible sample.
- Sizes. H.262 6.3.3 allows an odd visible size. F-241's 4:2:0 conversion
  cannot halve one, so a colour file of an odd size is refused by name at
  `/video-source`. The test pins 63 by 63, 64 by 63 and 63 by 64, so an odd
  width or an odd height alone refuses. A MONOCHROME2 file draws its Y
  plane alone, which `mpeg2::output::visible_luma` copies at any size, so
  it plays.
- `/video-want` decodes. When the frame is not held, the route takes a
  decode permit, decodes the sample through the session, converts it and
  holds it before it replies, and the reply is a hit, so the page draws it
  through `/preview` as any held video frame. The page's folder module reads
  the source's `producer`, `native` for MPEG-2, and starts no worker and
  fetches no stream for such a source, and `/video-stream` refuses it as
  `video-producer`, as `/video-frame` refuses planes the page posts for it,
  so its frames have one producer. A decode refusal is `video-mpeg2` with
  the refused structure's name in `X-Ocelli-Video-Reason`, never a value
  read from the stream, and nothing is held for it.
- Colour happens once. The crop feeds `ColorTransform::map_video_planes`
  through the same transform the source built for any video, the call the
  posted planes of the page's worker also reach. The matrix is
  `VideoMatrix::select`'s: no description, or matrix_coefficients 2, 5 or
  6, is studio-range BT.601, 1 is studio-range BT.709, and any other value
  is refused by name. Its input is the stream's own sequence display
  extension alone, the lead's ruling D1 on review pass 1. H.262 has no
  range flag, so the range is studio on every container. A container `colr`
  box is never a source: one that agrees with the stream, or with BT.601
  when the stream has no description, plays, and one that sets the full
  range flag or names another matrix is refused by name at prepare as "a
  container colour box that contradicts the MPEG-2 stream", because the
  file declares two colours. Matrix 2 claims nothing. The demuxer reports
  the box as `CodecConfig::container_colour` beside the merged `colour`, so
  a box the stream's description overrides is still seen. The rule itself
  is `mpeg2::colour::stream_colour` in `ocelli-codec`, beside
  `container_colour`, the one copy the folder viewer calls and the rule the
  wasm target's `mpeg2-worker` build calls rather than a second copy.
  Its unit table is `crates/ocelli-codec/tests/mpeg2_colour.rs`, and the
  end-to-end table over prepared files stays in `video_source.rs`. The
  source facts send
  the rule's choice, the stream's own description or none, so the page
  names the stream, or the PS3.3 default when the stream has no
  description, and never the box.
  H.262 6.3.6 says "In the case that sequence_display_extension() is not
  present in the bitstream or colour_description is zero the matrix
  coefficients are assumed to be implicitly defined by the application", so
  H.262 gives no default of its own and PS3.3 C.7.6.3.1.2's BT.601 equations
  are this application's definition, plan item 4.
- MONOCHROME2, plan item 5. ocelli-dicom admits one sample per pixel for a
  video object only as MONOCHROME2 under an MPEG-2 syntax, so that pair
  selects it. The visible Y plane is held as an 8-bit unsigned MONOCHROME2
  frame of stored values through the same `prepare_held` every image frame
  uses, so studio black stays 16 and the window decides how it is shown.
  The chroma planes are decoded, because prediction reads them, and dropped
  at the crop. No matrix runs, so the stream's matrix_coefficients cannot
  refuse the file. The source names its `photometric`, and the page's facts
  say the chroma was decoded and not drawn and name no matrix.
- Frame identity. The viewer's frame index is the sample index of the
  table, the argument `decode_to` takes, and the frame is held under it.
  Step 7's tests assert that request order and container do not change the
  frames, natively in `video_source.rs` and through the routes in
  `serve.rs`, rather than in the plan's `tests/video.rs`, a location the
  lead recorded. One pixel of sample 0 is pinned by hand from Table 6-9's
  BT.709 and BT.601 forward equations and 6.3.6's quantisation. Table 6-9
  prints its chroma rows to three decimals and the build's matrices are
  H.273's and PS3.3's, so the two differ by at most 0.1814 of 255 there,
  measured under D14. AC7's native frame-code check over the five colour MPEG-2
  corpus clips landed in S49 slice B and is recorded below.

### AC7 and AC9 measured natively, S49 slice B

AC7's native frame-code check is
`crates/ocelli-codec/tests/mpeg2_corpus_identity.rs`. It decodes the five
colour clips' published corpus streams through `Mpeg2Session` in a
fixed-seed shuffled order, the browser suite's shuffle algorithm with its
fixed seed, and reads frame
`n`'s embedded code from its pixels by the fixture generator's paragraph,
the gold's code, all 60 of 60 for every clip. The interlaced clips' field
bands are held at the source's two levels below the marker block, luma row
64 and chroma row 32, 100 on even rows and 156 on odd rows within 12, so a
decoder that swaps the fields or line-doubles one refuses. Before any
decode is believed, the suite also checks each clip's Part 10 wrapper
against the gold's recorded `part10_sha256`, reading the `.dcm` path from
the row of `corpus/manifest.tsv` whose file name is the gold's `case.name`.

The sixth MPEG-2 row, `video_mpeg2_es_mono2.dcm`, embeds the progressive
clip's own stream under the MONOCHROME2 wrapper, so a second native
session decode of that stream proves nothing about the monochrome chain,
and the slice's first cut carried such a test until the pass 1 review
struck it as defect D2. AC7's MONOCHROME2 clause
is pinned through the real page by
`examples/folder-viewer/tests/browser/video.mjs`'s mono row
(`monochrome2Case`, slice A), which checks that the page marks the row
monochrome, adopts the local monochrome chain, and paints its reply, and
natively, on a still MONOCHROME2 frame, by `examples/folder-viewer/tests/preview.rs`'s
`colour_server_channels_and_held_window_survive_a_refusal`, which holds
the preview server's one-channel `X-Ocelli-Channels` reply to a
MONOCHROME2 frame.

The suite's one test carries
`#[ignore = "requires the verified local corpus through bin/ocelli.sh gate corpus"]`,
the convention of `crates/ocelli-dicom/tests/corpus.rs`'s corpus test, so
an absent corpus reports `ignored` with its reason instead of an `ok` that
swallows it, and when the suite is run with `--ignored` an absent corpus
fails outright. `bin/ocelli.sh gate corpus` runs the suite with `--ignored`
beside the `ocelli-dicom` corpus test.

AC9's divergence from ffmpeg is measured, never claimed absent, because
Annex A does not define one IDCT. The harness is the `mpeg2_divergence`
example in `ocelli-codec`, recorded under D14:

```
CARGO_TARGET_DIR=<target> cargo run --release -p ocelli-codec --example mpeg2_divergence -- corpus
```

It decodes all six clips through `Mpeg2Session`, checks each stream's
SHA-256 against its gold's `clip_sha256` before decoding, runs the host
ffmpeg over the same streams to raw planes, prints one row per frame with
the frame code read back from both decodes and each plane's largest and
mean absolute difference, and prints a per-plane summary per clip with
each plane's worst per-frame largest and worst per-frame mean. It exits
nonzero naming the first frame and side if any frame's code does not read
back as its index from both decodes. The recorded run was made on
2026-11-24 with ffmpeg's first version line
`ffmpeg version 9.0.2 Copyright (c) 2000-2026 the FFmpeg developers` and
the corpus gold's own decoder command for every clip, the MONOCHROME2 clip
included:

```
ffmpeg -hide_banner -loglevel error -threads 1 -i corpus/data/video_streams/<clip>.bin -map 0:v:0 -an -pix_fmt yuv420p -fps_mode passthrough -threads 1 -f rawvideo pipe:1
```

Per clip and plane, largest and mean absolute difference over all 60
frames of every frame, with the worst per-frame figures:

| clip | plane | largest | mean | worst largest | at frame | worst mean | at frame |
|---|---|---|---|---|---|---|---|
| video_mpeg2_es | y | 0 | 0.0000 | 0 | 0 | 0.0000 | 0 |
| video_mpeg2_es | cb | 0 | 0.0000 | 0 | 0 | 0.0000 | 0 |
| video_mpeg2_es | cr | 0 | 0.0000 | 0 | 0 | 0.0000 | 0 |
| video_mpeg2_ts | y | 0 | 0.0000 | 0 | 0 | 0.0000 | 0 |
| video_mpeg2_ts | cb | 0 | 0.0000 | 0 | 0 | 0.0000 | 0 |
| video_mpeg2_ts | cr | 0 | 0.0000 | 0 | 0 | 0.0000 | 0 |
| video_mpeg2_es_interlaced | y | 0 | 0.0000 | 0 | 0 | 0.0000 | 0 |
| video_mpeg2_es_interlaced | cb | 0 | 0.0000 | 0 | 0 | 0.0000 | 0 |
| video_mpeg2_es_interlaced | cr | 0 | 0.0000 | 0 | 0 | 0.0000 | 0 |
| video_mpeg2_es_fields | y | 0 | 0.0000 | 0 | 0 | 0.0000 | 0 |
| video_mpeg2_es_fields | cb | 0 | 0.0000 | 0 | 0 | 0.0000 | 0 |
| video_mpeg2_es_fields | cr | 0 | 0.0000 | 0 | 0 | 0.0000 | 0 |
| video_mpeg2_ps | y | 0 | 0.0000 | 0 | 0 | 0.0000 | 0 |
| video_mpeg2_ps | cb | 0 | 0.0000 | 0 | 0 | 0.0000 | 0 |
| video_mpeg2_ps | cr | 0 | 0.0000 | 0 | 0 | 0.0000 | 0 |
| video_mpeg2_es_mono2 | y | 0 | 0.0000 | 0 | 0 | 0.0000 | 0 |
| video_mpeg2_es_mono2 | cb | 0 | 0.0000 | 0 | 0 | 0.0000 | 0 |
| video_mpeg2_es_mono2 | cr | 0 | 0.0000 | 0 | 0 | 0.0000 | 0 |

Every frame's code read back from both decodes equals its index, 60 of 60,
on every clip. The mono clip's row is ffmpeg's yuv420p output for that
clip's own stream, the gold's `decoder_argv` command unchanged, compared
plane for plane with the session's decode, so its figures are a decoder
measurement and not a conversion baseline. These figures are measured
divergence for these clips and this ffmpeg build, never equality, and they
are no decoder tolerance: a different ffmpeg build can differ, because
Annex A does not define one IDCT.

### What the reviewer still owes AC14

The clause numbers above are verified against H.262 (02/2000) and H.222.0
(08/2023). The plan's remaining AC14 items are the PS3.5, PS3.6 and PS3.3
transcriptions, which F-241's plan already transcribes. The 02/2012 edition
reconciliation is closed, not open: F-242 AC14's independent reviewer read
the Amd.4 (02/2012) prepublished PDF, which carries the consolidated
in-force third edition text, found no cited clause, table or figure
renumbered, and recorded the five content differences in the editions table
above. Not read, all payment-only or otherwise unobtained: H.262 Amd.1
(03/2013), the in-force H.222.0 (04/2025), ISO/IEC 23002-1 and IEEE Std
1180-1990. A page-number re-check against the in-force 04/2025 H.222.0
edition, if it is obtained, stays owed. The fixture values above are
commitments the implementation's tests must assert, not measurements, and
none of them has been run anywhere.
