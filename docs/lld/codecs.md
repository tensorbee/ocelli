# Codec registry

**F-IDs that contributed:** F-023, F-024, F-025, F-026, F-027, F-028, F-030, F-X021, F-217, F-229, F-239, F-243, F-270
**Last updated:** 2026-11-15

`ocelli-codec` owns decoder capability, registration, and exact Transfer
Syntax UID dispatch. Concrete adapters cover native Implicit and Explicit VR
Little Endian, native Explicit VR Big Endian, RLE Lossless, JPEG Baseline
`.50`, JPEG Extended `.51`, JPEG Lossless `.57`, JPEG Lossless SV1 `.70`,
JPEG 2000 `.90` and `.91`, JPEG-LS `.80` and `.81`, HTJ2K `.201`, `.202`
and `.203`, and JPEG XL `.110` and `.112`, with `.111` known and unavailable.
The crate builds for native and `wasm32-unknown-unknown` from the same Rust
implementation.

`bin/ocelli.sh gate native` proves both native and wasm compilation, and the
focused `cargo check -p ocelli-codec --all-targets --target
wasm32-unknown-unknown` isolates the codec half of that proof. This is compile
evidence. Adapter fixtures execute natively. `bin/ocelli.sh wasm` builds
`ocelli-wasm`, which does not depend on `ocelli-codec`, and no browser runner
executes the JPEG adapter in F-024.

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

### `.111` is known and unavailable

`register_jpegxl_decoders` claims only `.110` and `.112`, and preflights all
three UIDs before either adapter is registered. `.111` stays
`KnownUnavailable`, the same shape as Deflated Explicit VR Little Endian. The
reason is a measured defect: `jxl-jbr` 0.2.1 `src/reconstruct.rs:457` is an
unconditional `expect("is_last not found")` in the DHT branch of JPEG
reconstruction, filed upstream as jxl-oxide issue 512, and under the release
profile's `panic = "abort"` that panic ends the process. No Ocelli path calls
`reconstruct_jpeg` or any other `jxl-jbr` entry point, so the reconstruction
route through `JpegDecoder::baseline()`, which PS3.5 10.19's note would
make byte-identical to the `.50` source, is not built. A `.111` frame is
refused by the registry, before any byte reaches `jxl-oxide`. A released
dependency that fixes the defect turns the syntax on in its own story.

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

### The forward wasm cost, which no shipped module pays today

A wasm32 `cdylib` that reads a JPEG XL image and renders frame 0 through
`jxl-oxide` 0.12.6, built with the workspace release profile and no
wasm-opt, measured 940,335 bytes on 2026-11-05, against 75 bytes for an empty
`cdylib` at the same profile. That is what a decode worker pays when a later
story links `ocelli-codec` into a wasm module. Neither `ocelli-wasm` nor
`ocelli-native` reaches `ocelli-codec`, so both shipped size budgets are
unchanged by this family. If that link happens, `alloc-stdlib` enters the
closure and ships no licence file, so F-220's generator would need a pinned
text in `ci/notices/sources.toml`. Every other crate that closure adds carries
a licence file or an allow-listed declaration.

## Known does not mean available

`KNOWN_TRANSFER_SYNTAXES` is the explicit nineteen-UID catalogue shared with
the corpus surface. A new `Registry` begins with every one of those UIDs in
`KnownUnavailable`. No native or compressed syntax is inferred to work merely
because its UID is common or because `ocelli-dicom` can parse its data set.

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
same way and registers only `.110` and `.112`, leaving `.111` known and
unregistered. `crates/ocelli-codec/tests/registry.rs` asserts the partition:
nineteen known, seventeen available, Deflated and JPEG XL JPEG Recompression
the two unavailable.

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
