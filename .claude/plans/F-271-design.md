# F-271, the ICC PCS to sRGB inverse measured both ways

**Status**: approved
**Epic ref**: E38.63
**Sprint**: S48
**Estimate**: 2w

Story row, `docs/sprints/BACKLOG.md:395`: "ICC PCS to sRGB inverse measured
both ways: a D50 to linear sRGB matrix derived from the IEC 61966-2-1
primaries with Bradford adaptation compared with the printed-note inverse
F-240 ships, both against Little CMS's transicc on every AC12 row, and the
derived matrix adopted only if it is closer to Little CMS on every row,
otherwise the measurement recorded and the printed matrix kept." Layer Rust,
2w, depends on F-240, which is `done` (`docs/sprints/BACKLOG.md:385`).

`allocation.json` notes, in part: the matrix choice stayed for F-240, a
backlog story was filed at sprint close to measure an inverse derived from
the sRGB primaries with Bradford adaptation against Little CMS across every
AC12 row and to adopt it only if it is closer on every row, the adoption rule
is all or nothing so a derived matrix closer on most rows and further on one
is not adopted, Little CMS is the host-side transicc tool as AC12 uses it and
its source is not read, and any adopted matrix propagates through
ocelli-pixel stage 4 into the single viewer's colour contract while a kept
matrix claims no dependency. The estimate is inherited and is PROVISIONAL,
lead-suggested and not capacity-approved.

Every path and line below was read on `work/s48-design` at `0f6e4558` in this
design worktree. Commands that produced checkable figures are named where
they matter. Design round 3 re-executed the changed facts with the script at
`/private/var/folders/j7/6gyl30fs45s2k5v8fzdsmf4h0000gn/T/opencode/f271_round3.py`
and the two earlier scripts, which still exit 0.

## Lead amendment after design round 3

The coordinator applies the recovered round-4 rulings. Adobe red's red is
reported rather than voted, threshold sensitivity is explicit, the
instrument decision has a permanent truth-table test, and feature-on checks
are reached by an existing floor gate. No operator question remains.

## Normative source, transcribed

### HLD section 18, `docs/hld/15-lut-chain.md:20` and `:27`

```text
This is the highest-risk arithmetic in the project. It is specified in DICOM
PS3.3 C.11 and the stages apply strictly in order. Implement it once, in
ocelli-pixel, and let the shader read the parameters — do not let a second
copy of this logic appear anywhere.

| 4\. Palette / ICC | Display → RGB | Palette colour LUT, or the display colour pipeline |
```

The one-implementation rule is why this plan rejects an instrument that
recomputes the chain itself, under Approach.

### HLD section 35, `docs/hld/26-differentiating-capabilities.md:136`

```text
- **ICC colour management is a correctness requirement.** A real pipeline
  stage after the LUT chain: scanner RGB → CIEXYZ → sRGB via the embedded
  profile. Radiology has windowing; pathology has colour management, and
  getting it wrong changes diagnoses.
```

### Decision D14, `docs/hld/11-decision-log.md:35`

```text
| D14 | Attestation claims measured divergence | Claim bit-exact reproducibility | Honest, publishable, and actually achievable |
```

The record this story writes is a D14 record: measured, with cause, never
bit-exact. Deviation D-14 (`docs/hld/DEVIATIONS.md:31`) is the wgpu feature
row and is a different thing, the hyphen being load-bearing.

### HLD 25.1, `docs/hld/22-testing-and-tolerance.md:38` and `:50`

```text
### 25.1 Tolerance policy

Write it down once and hold it. Tuning tolerance per failure is how a suite
stops meaning anything.
```

and, at `:50`: "A tolerance change is a pull request with a rationale,
reviewed like code." This story changes no tolerance. The fixture tolerance
of 0.05 (`crates/ocelli-pixel/tests/icc.rs:49`) and the palette fixture's
1e-3 (`crates/ocelli-pixel/tests/icc.rs:920`) stay what they are.

### The shipped constant, `crates/ocelli-pixel/src/icc.rs:372` to `:401`

```text
/// The PCS D50 to linear sRGB matrix.
///
/// The inverse of the D50 colourant matrix that the ICC's sRGB
/// characterisation note publishes for matrix/TRC profiles, the same printed
/// values `tests/icc.rs` encodes as its `R_XYZ`, `G_XYZ` and `B_XYZ`
/// constants. The note derives and prints the device to PCS direction, the
/// colourants themselves: it combines the recommended D65 to D50 chromatic
/// adaptation with the inverse of A.7's matrix from `XN, YN, ZN` to
/// `RL, GL, BL`.
/// ICC.1:2022 Annex F.3 makes the PCS the colourant matrix times the linear
/// device RGB, so the inverse of the published colourants is the PCS to
/// sRGB direction.
/// Inverting the matrix the profiles actually carry keeps the derivation and
/// the input in one source: a D50 PCS white maps to linear `1 1 1` within
/// the printed matrix's own precision, with no second white point of its
/// own. Computed in `f64` and rounded once to `f32`, as `color.rs` rounds
/// its YCbCr inverse. A unit test recomputes the inverse from the printed
/// values and asserts the constant. The exact `f64` values, for the
/// reviewer:
///
/// ```text
/// 3.133923646337816   -1.616922939273852   -0.490733723087733
/// -0.9784210516720576   1.915842665313229    0.03339912699596239
/// 0.07203553396859233  -0.2290320351702708   1.405716157676996
/// ```
const PCS_TO_SRGB: [[f32; 3]; 3] = [
    [3.133_923_5, -1.616_923, -0.490_733_7],
    [-0.978_421_03, 1.915_842_7, 0.033_399_127],
    [0.072_035_536, -0.229_032_04, 1.405_716_2],
];
```

`PCS_TO_SRGB` appears nowhere else in the tree. `grep -rn PCS_TO_SRGB
crates examples packages` finds only `icc.rs` lines 106, 213, 245, 397, 781
and 844: its two doc comments, the parse-time product, the constant itself
and the unit test. The product call is `crates/ocelli-pixel/src/icc.rs:213`,
`matrix: product(&PCS_TO_SRGB, &colourants)`, computed once at parse
against whatever colourants the profile carries.

### The sRGB encode, `crates/ocelli-pixel/src/icc.rs:403` to `:415`

```text
/// The IEC 61966-2-1 colour component transfer function, the encode side.
///
/// Not tabulated. Its input is the continuous linear output of the matrix,
/// and a table over it would change the values.
fn encode_srgb(linear: f32) -> f32 {
    if linear <= 0.003_130_8 {
        12.92 * linear
    } else {
        // `ocelli-pixel` is `no_std`, where scalar `powf` is not available.
        // glam's libm backend is the one `lut.rs` already uses.
        Vec2::splat(linear).powf(1.0 / 2.4).x * 1.055 - 0.055
    }
}
```

The knee comparison is `<=`, the slope 12.92, the power branch
`1.055 L^(1/2.4) - 0.055`. The story does not touch this function. Its
round trip through the profile's own `para` type 3 decode is already pinned
by `parametric_type_three_srgb_is_the_identity`
(`crates/ocelli-pixel/tests/icc.rs:378` to `:411`).

### The clip, `crates/ocelli-pixel/src/icc.rs:356` to `:368`

```text
// A.7 of the ICC's sRGB note: "RL, GL or BL values less than 0 or
// greater than 1 are clipped to 0 and 1", which is what produces
// "sRGB digital values with a range 0 to 1". ICC.1:2022 Annex F.3
// clips the linear value before the inverse TRC on the PCS to device
// side the same way, F.8 to F.16.
```

`apply` clamps each linear channel to 0 to 1 before the encode
(`crates/ocelli-pixel/src/icc.rs:364` to `:368`). Both candidates are
measured under this same clip, and the tool half under `-s`, the bounded
mode the AC12 record resolved as the matching output policy.

### The product, `crates/ocelli-pixel/src/icc.rs:417` to `:428`

```text
/// The matrix product with the colourants as columns, ICC.1:2022 Annex F.3.
/// `colourants[c]` is the c-th colourant, so the product's entry at row `r`
/// and column `c` is the dot product of `pcs`'s row `r` with that colourant.
```

### The fixture quantisation record, `crates/ocelli-pixel/tests/icc.rs:20` to `:38`

```text
//! **The one tolerance.** The profile's colourants are s15Fixed16, so the
//! product of the PCS to sRGB matrix and those colourants is not exactly the
//! identity. For the note's colourants as these fixtures encode them, each
//! entry of the product is within `1.34e-5` of the identity's entry, and the
//! largest linear move the product gives a device triple in
//! the unit cube is `2.66e-5`, at the white vertex, green channel. Encoded,
//! the gap between the asserted hand values and the pipeline's replies
//! reaches at most `0.0029` of 255 over the sRGB-colourant rows these
//! fixtures assert: `0.0026` where the only quantisation is the colourants,
//! and `0.0029` on the parametric rows, whose curve parameters are
//! s15Fixed16 too. The wide-gamut Adobe rows carry more, `0.0054` of 255 at
//! the red row's green channel: the quantisation moves that channel by only
//! `1.6e-6` linear against the printed decimals, but it answers at `1.1e-4`
//! from zero, where the `12.92` slope is `3294.6` codes per linear unit.
//! ...
//! The tolerance of `0.05` bounds all of these and still dies
//! against every wrong implementation named below, the smallest of which
//! moves a row by about `0.31`.
```

The colourant words themselves are `crates/ocelli-pixel/tests/icc.rs:60` to
`:74`, and the Adobe words `:471` to `:482`. The palette fixture comment at
`:901` to `:905` records that each word is at most `6.7e-6` from the printed
decimal. The rounding precedent is `crates/ocelli-pixel/src/color.rs:909` to
`:919` and `:939` to `:944`: "Each literal below rounds the exact rational
inverse once to the nearest `f32`". The F-240 plan's citation of
`color.rs:400` to `:446` for this is stale at `0f6e4558`, where those lines
are `ColourWindow::new`.

### The AC12 record, `docs/lld/pixel-pipeline.md:692` to `:698`

```text
The surviving, fully retained AC12 comparison is the 2026-11-09
re-observation of product tree `0fad23dfbd206135c1dfd51d1123e04df2b79bf4`.
...
Each profile has 22 rows, 12 at 8 bits and 10 at 12 bits, giving 132 native
triples and 264 references across both modes.

All fifteen recorded commands exit 0. Little CMS accepts the six minimal
matrix/TRC profiles without adding tags or replacing profiles. The tool is
`transicc` 5.1 over Little CMS 2.18, binary SHA-256
`8b54599cdced07536b7a8b882a2a63b508d42351b02433ac33ad244697d8c3eb`. Each
invocation is `transicc -t1 -n [-s] -i <exact-profile> -o '*sRGB'`. Device
inputs use the 0 to 255 tool scale, with 12-bit codes multiplied by 255/4095
and printed to ten decimal places.
```

and `docs/lld/pixel-pipeline.md:700` to `:719`, the discriminating row:

```text
Under `-s` the largest difference over the whole row set is `0.3535` of 255,
at the Adobe-like profile's device red row's green channel at 8 and 12 bits
alike. ... On that row Ocelli's green is `+1.073e-4` linear,
`0.3535` of 255 encoded, and Little CMS's is `-2.3e-6` linear, `-0.0077` of
255 unbounded and `0.0000` under `-s`, both within `1.1e-4` linear of zero
and Ocelli's the further side ... The same row's blue differs by `0.102` of
255, `+3.8e-5` linear against `+7.1e-6`. No stored byte differs on any row
at the identity window, which is below AC12's one-code investigation
threshold there. A non-identity D-29 colour window does see the gap ...
the window at centre 10 width 20 stores Ocelli's red row as `[255, 5, 2]`
and Little CMS's `-s` values, put through the same window and byte step, as
`[255, 0, 0]`.
```

and `docs/lld/pixel-pipeline.md:696`, the fingerprints this story's
instrument asserts:

```text
All 264 reference observations remain present, including six unbounded
differences above one code. They are the Adobe-like primaries at both
depths. The largest is 1312.3506 codes for the red channel of device green:
the unbounded reference is negative while Ocelli clips to zero. ... Across
all 132 bounded references the maximum remains 0.3534772098 codes, at
Adobe-like red's green channel. The 84 rows whose unbounded replies are in
gamut have maximum 0.0055186096, at table2's 12-bit grey 102.
```

and `docs/lld/pixel-pipeline.md:698`: "the 264-row observation file SHA-256
is `397d7b49524328179c49a720818086f8b9c125456d6feb071fb92feb4f431997`".
That file is not in the tree, not in `git log --all` for any path matching
its digest, and not on this host's scratch. `git ls-files | grep -c 397d7b49`
prints 0.

The record closes with: "The printed-matrix divergence and its non-identity-
window consequence below remain open facts under D14. F-271 measures the
alternative matrix separately."

The six profiles of the record are named by F-240 review pass 3
(`.claude/reviews/F-240-working-pass-3.md`, Acceptance challenged): "gamma
1.0, gamma `0x0233`, the two-entry table, `para` type 3, the colourant swap,
the Adobe colourants with `0x0233`", built with the test file's own
`profile`, `xyz`, `curv` and `para` builders. Pass 4
(`.claude/reviews/F-240-working-pass-4.md`, Verified clean) records the row
count arithmetic `9 + 3 + 7 + 3 = 22`, its cause finding: "A numpy
inverse of an sRGB built from the primaries with Bradford D65 to D50 gives
green `-2.33e-6`, blue `7.08e-6`, encoded `-0.00767` and `0.02334`, matching
Little CMS's print", and, over its own wider 4,572-row set: "The in-gamut
maximum rises to `0.0063` at the two-entry table's 12-bit code 136, and
12-bit code 102 on that table gives `0.0055`, the record's row. The record
states its 22-row set, so this is consistent."

### The lead ruling this story files under, `.claude/plans/F-240-design.md:267`

```text
- **The matrix choice stays for this story.** The plan rules the note's
  printed matrix, and pass 3 measured Ocelli further from the colorimetric
  answer than Little CMS on this row, by about 1.0e-4 linear. A backlog
  story is filed at sprint close to measure an inverse derived from the sRGB
  primaries with Bradford adaptation against Little CMS across every AC12
  row, and to adopt it only if it is closer on every row.
```

### The primary sources, transcribed in design round 2

Round 1 derived every constant numerically but had not opened the two
primary documents. The round 1 review fetched both, confirmed the constants
and every figure except the shipped candidate's Adobe row ones, and that
round transcribed the sources directly. Both files are on this host, and
this session re-verified their digests with `shasum -a 256`:

- `https://registry.color.org/rgb-registry/files/sRGB.pdf`, the ICC's "How
  to interpret the sRGB color space (specified in IEC 61966-2-1) for ICC
  profiles", April 2015, 4 pages, SHA-256
  `ceed855c29808217a472954abb04cdc60a5bd3200387a93f5c5ffcef8ddf9f1f`.
- ICC.1:2022-05, `https://www.color.org/specification/ICC.1-2022-05.pdf`,
  SHA-256
  `aad8e33128635893e38ae780def3b29e661e4541be03cb235c67dd94d558001b`.

From the sRGB note, A.1:

```text
1. Chromaticity co-ordinates of primaries:
R: x = 0.64, y = 0.33, z = 0.03;
G: x = 0.30, y = 0.60, z = 0.10;
B: x = 0.15, y = 0.06, z = 0.79.
Note: These are defined in ITU-R BT.709 (the television standard for HDTV
capture).
```

A.3: "Reference display white point chromaticity: x = 0.3127, y = 0.3290,
z = 0.3583 (equivalent to the chromaticity of CIE Illuminant D65)."

A.4 and its note: "Reference display white point luminance: 80 cd/m2
(includes veiling glare). Note: The reference display white point
tristimulus values are: Xabs = 76.04, Yabs = 80, Zabs = 87.12." Divided by
the luminance 80, that note's white is `0.9505, 1, 1.089`, which D3 below
uses for the consistency check.

A.7, the printed conversion and its clip note, which the tree already
quotes at `crates/ocelli-pixel/src/icc.rs:356`:

```text
7. Conversion from XYZ (D65) to linear sRGB values:

       RL      3.2406255   -1.537208   -0.4986286    XN
       GL  =  -0.9689307   1.8757561   0.0415175    YN
       BL      0.0557101   -0.2040211  1.0569959    ZN

Note: RL, GL or BL values less than 0 or greater than 1 are clipped to 0
and 1.
```

The PDF's text layer drops the minus glyphs. The signs above are the ones
the composition checks under D3 confirm: with any other sign the shipped
constant is not A.7 times the inverse adaptation and the residual is of
order 1, not below 3e-15.

A.8 is the encode `encode_srgb` implements: "If RL, GL, BL are less than or
equal to 0.0031308: R = 12.92 RL" and "If RL, GL, BL are greater than
0.0031308: R = 1.055 RL(1/2.4) - 0.055", the knee comparison `<=`.

B.2, "Chromatic adaptation and converting to the ICC XYZ PCS", states the
PCS white and prints two matrices:

```text
The white point of the ICC PCS has the tristimulus values X = 0.9642, Y =
1, Z = 0.8249 (CIE Illuminant D50). ...

      XD50      1.047844353856414   0.022898981050086   -0.050206647741605    XD65
      YD50  =   0.029549007606644   0.990508028941971   -0.017074711360960    YD65
      ZD50     -0.009250984365223   0.015072338237051    0.751717835079977    ZD65

Combining this matrix with the inverse of the matrix from XN, YN, ZN to
RL, GL, BL in A.7 results in the following matrix, which can be used for
ICC Matrix/TRC sRGB profiles:

      XD50      0.436030342570117   0.385101860087134   0.143067806654203    RL
      YD50  =   0.222438466210245   0.716942745571917   0.060618777416563    GL
      ZD50      0.013897440074263   0.097076381494207   0.713926257896652    BL
```

The second matrix is the tree's `PRINTED_DEC` and fixture words. The first
is the recommended D65 to D50 adaptation the derivation implements.

From ICC.1:2022-05, 7.2.16, the PCS illuminant field:

```text
The PCS illuminant field shall contain the nCIEXYZ values of the illuminant
of the PCS, encoded as an XYZNumber. The value, when rounded to four
decimals, shall be X 0,964 2, Y 1,0 and Z 0,824 9. See Annex A for further
details.

NOTE    These values are the nCIEXYZ values of CIE illuminant D50
```

The prose rounds to four decimals while the encoding the fixtures carry,
`0xF6D6, 0x10000, 0xD32D`, is the s15Fixed16 of `0.96420288` and
`0.82490540`. Nitpick 1 below records which of the two the derivation uses.

ICC.1:2022-05 Annex E.3, Equation (E.1), the linearized Bradford cone
response, is the matrix the tree's module comment carries at
`crates/ocelli-pixel/src/icc.rs:23` to `:24`:

```text
   0.8951   0.2664   -0.1614
  -0.7502   1.7135    0.0367   =  M_BFD
   0.0389  -0.0685    1.0296
```

and Equation (E.2) defines `M_adapt = M_BFD^-1 diag(rho_PCS/rho_SRC,
gamma_PCS/gamma_SRC, beta_PCS/beta_SRC) M_BFD`, with E.3 and E.4 taking the
source responses from the "actual adopted white" and the destination from
the PCS white, so the direction is D65 to D50. That is the construction the
derivation below implements. The module comment names the matrix but
carries no entries, and `grep -rn "0.8951" crates/` finds nothing, so the
plan states the entries itself.

### The derivation constants, and what this session verified

The candidate is derived, not printed. The constants, each with its status:

- IEC 61966-2-1 sRGB primaries R `0.6400, 0.3300`, G `0.3000, 0.6000`, B
  `0.1500, 0.0600`, and the D65 white chromaticity `0.3127, 0.3290`. These
  are transcribed from the sRGB note's A.1 and A.3 above, which
  attributes the primaries to ITU-R BT.709. The IEC 61966-2-1 publisher text
  itself has still never been read, by this session or by F-240's
  source-basis reconciliation of 2026-11-09, and the note is the ICC's
  interpretation of it, so the round 1 caveat stands with its scope narrowed
  to the IEC document.
- The record's D65 white is A.3's chromaticity white: the luminance weights
  are solved against `0.3127 / 0.3290 = 0.9504559270516717`, `1`, and
  `(1 - 0.3127 - 0.3290) / 0.3290 = 1.0890577507598782`. The derivation does
  not use A.4's rounded white `0.9505, 1, 1.089`, which only D3's guard
  below uses. Measured on this host, Little CMS's built-in `*sRGB` agrees
  with the chromaticity white and with ICC.1's Annex E entries:
  `echo "255 0 0" | transicc -t1 -n -i '*sRGB' -o '*XYZ'` prints
  `43.6041 22.2485 1.3920` on the 0 to 100 scale, the derived red colourant
  `0.436041, 0.222485, 0.013920`, not the printed
  `0.4360303, 0.2224385, 0.0138974`, and `echo "0 255 0" | ...` prints
  `38.5113 71.6905 9.7067` against the derived
  `0.385113, 0.716905, 0.097067`. A cone matrix with `[0][0] = 0.8950`
  instead of Annex E's `0.8951` would print `43.6043`, outside the probe's
  four decimals, so the probe pins the Annex E entry. That measurement is
  why R1 records agreement with Little CMS as non-discriminating.
- The linearized Bradford cone matrix of ICC.1:2022 Annex E, as the tree's
  module comments name it
  (`crates/ocelli-pixel/src/icc.rs:23` to `:24`):

```text
  0.8951000   0.2664000  -0.1614000
 -0.7502000   1.7135000   0.0367000
  0.0389000  -0.0685000   1.0296000
```

- The PCS illuminant D50 of ICC.1:2022 7.2.16, `0.9642, 1.0, 0.8249`,
  encoded `0xF6D6, 0x10000, 0xD32D` in every fixture header
  (`crates/ocelli-pixel/tests/icc.rs:152` to `:154`). The derivation uses
  the four-decimal prose values. Using the encoded values instead moves the
  derived colourants by at most `4.9e-6`, measured, which is why the choice
  is stated rather than left implicit.

The derivation, in `f64`: build the RGB to XYZ matrix whose columns are the
primaries in XYZ (each `x/y`, `1`, `(1-x-y)/y`) with the luminance weights
solved so the matrix maps the device white to D65. Then adapt D65 to D50:
the cone responses `s = M_A W65` and `d = M_A W50`, the diagonal `d/s`,
and `M_adapt = M_A^-1 diag(d/s) M_A`. The D50 colourants are
`M_adapt M65`, and the candidate is their inverse, rounded once to `f32`.

This session computed that derivation with a checked script
(`/private/var/folders/j7/6gyl30fs45s2k5v8fzdsmf4h0000gn/T/opencode/f271_derive.py`,
pure stdlib, assertion-guarded, still exiting 0) and reproduced every
recorded figure:

- Derived D50 colourants, `f64`: `0.436041251616 0.385112910798
  0.143045837586` over `0.222484540229 0.716905078608 0.060610381162` over
  `0.013920187471 0.097067238697 0.713912573832`. Against the note's
  printed decimals the largest entry difference is `4.607e-5`.
- Derived PCS to linear sRGB, `f64`: `3.134186364237 -1.617208958998
  -0.490694064006` over `-0.978748504191 1.916130096774 0.033433399160`
  over `0.071963927802 -0.228993873453 1.405753732896`. Rounded once to
  `f32`: `3.134186267852783 -1.6172089576721191 -0.4906940758228302` over
  `-0.9787485003471375 1.9161300659179688 0.033433400094509125` over
  `0.07196392863988876 -0.22899387776851654 1.4057537317276`.
- The Adobe red row through the quantised fixture words, in the two
  precision paths labelled. Through the pipeline's own `f32` arithmetic,
  the product computed once per parse as `product` computes it and `apply`
  applied to the normalised device triple: the shipped constant gives
  linear green `+1.0728987e-04` and blue `+3.8139522e-05`, encoded
  `0.3534772` and `0.125654` with red `254.999985` after the clip, and the
  derived constant gives green `-2.3114262e-06` and blue `+7.0836395e-06`,
  encoded `0.0000` clipped and `0.0233`. These are the figures the record
  and the fixtures assert. In truncated `f64`, the same `f32` constant
  entries times the same words with no intermediate rounding, the shipped
  constant gives `+1.072653e-04` and `+3.814127e-05`, encoded `0.3534` and
  `0.1257`, and the derived gives `-2.336752e-06` and `+7.082768e-06`,
  matching pass 4's recorded `-2.33e-6`, `7.08e-6`, `-0.00767`, `0.02334`
  and the tool's `-s` print `255.0000 0.0000 0.0233`. From the Adobe
  five-digit decimals the derived green is `-3.930256e-06`, matching pass
  3's `-3.9e-6` residue of the rounding.
- The shipped constant times the fixture colourant words deviates from the
  identity by at most `1.343e-5` per entry, matching the recorded `1.34e-5`.

These reproductions are the numeric cross-check that the constants above are
the ones the recorded measurements used. With the primary sources
transcribed above, the derivation is now checked against them directly as
well, under D3. The one document still never read, by this session or by
F-240, is the IEC 61966-2-1 publisher text itself, whose primaries the sRGB
note's A.1 restates.

### The AC12 comparison's relation to the input side

F-240 pass 4 discriminated the cause: feeding the Adobe red colourant
directly to `transicc -i '*XYZ' -o '*sRGB'` prints the same triple as the
profile route, so both engines receive the same PCS value and differ only on
the PCS to sRGB side. The measurement below therefore compares matrices, not
profiles, and the profile colourants stay what they are either way.

## Lead amendment after design round 1

The round 1 review found 5 defects, 3 smells and 9 nitpicks. It fetched both
primary sources and confirmed the derivation constants and every figure
except the shipped candidate's Adobe row ones, which the review could not
confirm as stated and which the derivation-constants section now states
from the `f32` pipeline first: linear green `+1.0728987e-04`, encoded
`0.3534772`. The defects and smells are ruled here. The nitpicks are
applied in place and listed at the end of this section. **Status stays
draft.**

### R1, the decision rule (lead ruling, closes open question 2)

The story row's rule, adopt only if closer to Little CMS on every row, is
superseded. The candidates are judged first against colorimetric truth on
the rows whose answer is known, and Little CMS agreement becomes a
secondary column. The known rows: the sRGB-colourant profiles' primaries
and greys map to the identity, and Adobe red's green and blue are 0 with
the `-3.9e-6` residue its five-digit decimals leave. Little CMS's `*sRGB`
shares the derived candidate's construction, primaries, D65 chromaticity
and Bradford, so agreement with it cannot discriminate: measured on this
host, `echo "255 0 0" | transicc -t1 -n -i '*sRGB' -o '*XYZ'` prints
`43.6041 22.2485 1.3920`, the derived candidate's red colourant on the 0 to
100 scale, not the printed note's `0.4360303, 0.2224385, 0.0138974`. Only
discriminating channels compare: those where the two candidates differ by
more than the `5e-5` code print resolution, half the tool's last printed
digit. The instrument states the predicted outcome and the tie count before
measuring. The counted unit and the judging light are amended by the round
2 ruling D4 below, and the predicted counts restated there.

### D3, the printed note's own consistency, and a Bradford guard

Three consistency figures, each measured this round from the transcriptions
above. The shipped `f64` constant is the printed A.7 matrix times the
inverse of the printed B.2 adaptation matrix, below 3e-15 per entry,
measured 2.220e-15, re-confirmed each round, with per entry differences
between `6.7e-16` and `2.2e-15`: the f64 residual of the printed digits, the
same claim as the round 1 figure `1.2e-15` at machine precision. A.7's
printed
matrix differs from the primaries-built inverse by `3.444e-4` at the
chromaticity white and `3.567e-4` at A.4's. Bradford with A.4's white
`0.9505, 1, 1.089` reproduces B.2's printed adaptation matrix to
`5.661e-6`, measured. The round 2 amendment's S1 below measures why that
residue exists and re-states the guard. The record names its white: the
candidate derives from A.3's chromaticity white, and A.4's appears only in
the guard.

### D4, the doc comment

The `docs` gate runs `-D rustdoc::private_intra_doc_links`
(`bin/ocelli.sh:113`), so the injection method's doc must not link the
private `PCS_TO_SRGB`. The doc refers to it as the plain code span
`PCS_TO_SRGB`.

### D5, AC7's swap-row figures restated

The viewer's swap rows shift by up to `0.0134` of 255, device green's blue
`0.0134` to `0.0000`, and device red's blue unclips from `-1.5e-6` to
`+1.9e-6` linear, `0.0000` to `0.0063` encoded. No stored byte flips on any
viewer or corpus row: the swap rows store `0, 255, 0` and `255, 0, 0` under
both candidates, measured.

### S1, inject at parse, superseded in shape by the round 2 amendment's D2

Round 1 ruled the injection point a transform method taking the PCS matrix
and recomputing through parse's own `f32` `product`, so the measured
candidate is bit for bit the one that would ship. The round 2 amendment's
D2 below keeps that principle and moves the injection to parse itself,
where the colourants already live. The shipped candidate's figures
reproduce in that `f32` path: Adobe red green `+1.0728987e-04` linear,
`0.3534772` of 255 encoded.

### S2, the fixture generator, superseded by the round 2 amendment's D1

Round 1 ruled the fixture generator reuse `scripts/corpus_synth.py`'s
`synthetic_icc_profile` for `gamma1`, `gamma22`, `srgb_para` and `swap`.
The round 2 amendment's D1 below drops that reuse with measured cause.

### S3, AC9's real dependency check

`scripts/source_provenance_check.py` watches dwv, Horos and Grok and says
nothing about Little CMS, so AC9 now checks the manifests directly:
`grep -c lcms Cargo.lock` prints 0 and `cargo tree` lists no Little CMS
crate, commands the reviewer re-runs. The no-source-reading claim is a
reviewer attestation recorded beside the figures, not a script's output.

### Nitpicks applied

1. The derivation uses the four-decimal D50 `0.9642, 0.8249`, not the
   encoded `0.96420288, 0.82490540`. The encoded values would move the
   colourants `4.9e-6`, measured.
2. Truncated `f64` and pipeline `f32` figures are labelled separately, in
   the derivation-constants section and in S1.
3. The F-240 identity fixture is named
   `parametric_type_three_srgb_is_the_identity`
   (`crates/ocelli-pixel/tests/icc.rs:378`) wherever AC5 means it, not
   "AC3's", which collided with this plan's AC3.
4. The palette fixture's adoption moves are named per channel: green
   `0.0064`, blue `0.0040`, red `0.0003`.
5. The viewer test is cited at
   `examples/folder-viewer/tests/preview.rs:8689`.
6. The stray "AC-scope" ID in Approach is replaced by the Scope section's
   name.
7. The fixture rows in Tests cite DICOM PS3.3 C.11.15, the section the
   tree's own ICC comments cite (`crates/ocelli-pixel/src/icc.rs:361`).
8. The four corpus ICC rows, `sc_rgb_icc_gamma1` to `_swap` at
   `corpus/manifest.tsv:111` to `:114`, keep their candidate bytes
   byte-stable under the oracle gate on adoption, measured this round: the
   `64, 128, 192, 255` grey rows and the swap pair store the same bytes
   under both candidates.

## Lead amendment after design round 2

The round 2 independent review found 4 defects, 5 smells and 6 nitpicks. It
re-measured and confirmed the derived colourants and inverse to every
printed digit, the D50 choice, the reversed Bradford, the identity
deviations, the D3 figures, the Adobe red row, the palette and swap shifts,
no stored byte flips, the transicc identity and `*sRGB` red, AC9, and that
R1's outcome at the selected5e-5 rule is keep with tie count0. The defects,
smells and nitpicks are ruled here. **Status stays draft.**

### D1, the fixture generator is stdlib-only and writes the builder's shape

The corpus generator cannot be reused. `synthetic_icc_profile`
(`scripts/corpus_synth.py:850` to `:928`) emits nine tags (`rXYZ` `gXYZ`
`bXYZ` `rTRC` `gTRC` `bTRC` `wtpt` `desc` `cprt`, lines 885 to 890), an MD5
profile ID (line 927), rendering intent 1 (line 912) and a date (line 909),
raises `unknown synthetic ICC case` on `table2` and `adobe` (the kinds set
at line 862), and writes560,560,612 and556 byte profiles for `gamma1`,
`gamma22`, `srgb_para` and `swap` (executed this session). AC3's byte
equality against the test builders' six-tag output can never pass against
those bytes. The new `scripts/icc_profile_fixtures.py` is stdlib-only and
writes exactly the builder's six-tag shape: version 4.4, `mntr`,
`RGB ` over `XYZ `, `acsp`, the D50 words `0xF6D6, 0x10000, 0xD32D`,
intent 0, no ID, the header `tests/icc.rs:134` to `:181` builds. The test
builders' own sizes, measured by replicating `profile`, `xyz`, `curv` and
`para` with their padding rule: 312 bytes for the five `curv` profiles and
360 for the `para` type 3 profile. AC3 pins the committed bytes against the
Rust builders byte for byte.

### D2, the injection point is `IccProfile::parse_with_pcs_to_srgb`

The injection moves to parse. `IccProfile::parse_with_pcs_to_srgb(bytes,
pcs)` is the parse with a caller-supplied PCS to linear sRGB matrix, and
`parse` and the instrument method both delegate to the private parse_with_matrix,
with parse supplying PCS_TO_SRGB, so there is one product path
and no caller-supplied colourants: the product is computed inside, from
the colourants the bytes carry, by the same private `product` the shipped
path calls. An in-crate unit test asserts
`parse(b) == parse_with_pcs_to_srgb(b, PCS_TO_SRGB)`. The method's doc
comment makes no AC3 claim: AC3 pins fixture bytes to the test builders
and says nothing about this method. The shape and the unit-test identity
replaces round 1's S1 and the transform method it named.

### D3, the instrument goes through the one public route, and tabulates nothing itself

Approach step 4 derives the inverse in `f64` and rounds each entry once to
`f32` in the `crates/ocelli-pixel/src/icc.rs:838` to `:843` cast pattern,
then goes through `parse_with_pcs_to_srgb`, `ColorTransform::with_icc`
(which tabulates, `crates/ocelli-pixel/src/color.rs:695`) and `map_into`,
with `with_sample_scale` for the 12-bit rows (`crates/ocelli-pixel/src/
color.rs:657`, depths from `DisplayScale::from_bits`). No instrument-side
product, and `tabulated` is `pub(crate)` (`crates/ocelli-pixel/src/
icc.rs:287`) so the example cannot call it. The measurement is the
production path end to end.

### D4, the counted unit, the judging light and the restated counts

The counted unit is `(profile, depth, row, channel)`. The judgement is in
linear light before the clip, with encoded values as a secondary column.
Only channels with a known colorimetric answer vote: the identity for the
sRGB-colourant and swap profiles' rows, plus Adobe device red's green
and blue zero channels. Adobe device red's red is reported, not voted:
its pre-clip value has no candidate-independent truth, being Adobe red Y
over sRGB red Y. The two candidates give1.3982843 and1.3983564.
Channels without one, Adobe device green's green and device blue's green
among them, are reported, not voted. A grey row is discriminating only if
the candidates differ by more than the threshold in linear, so f32 powf
noise cannot make one discriminating.

Restated counts, measured this session (`f271_round3.py`) in the pipeline's
own `f32` arithmetic over the primaries rows of all six profiles at both
depths. In linear light at the `5e-5` threshold: 4 discriminating units
per sRGB-colourant profile (device red's red and green, device green's red
and green), 4 for swap (the same four on its swapped rows), 5 for Adobe
(device red's green voted, device red's red and device green's red/green
and device blue's red reported), 25 per depth. Among the 21 voting units per depth
the shipped constant is closer on 20 and the derived on 1, Adobe device
red's green, the recorded D14 row. Ties 0. In encoded light at the same
`5e-5` of 255: 5 per sRGB-colourant profile, 5 for swap, 4 for Adobe, 29
per depth, the round 2 review's counts confirmed. Winners judged in
linear: shipped 20, derived 7, reported 2 per depth. Ties 0.

Three units sit near the linear threshold: device red's red at
`5.1379e-5` and device blue's red at `4.8548e-5`,2.904 percent below the threshold, near
`5e-5` on either side, and Adobe device blue's red at `5.0634e-5`. The
linear count and outcome are threshold-sensitive. Keep holds below
9.9983e-5. The band [9.9983e-5,1.096e-4) would adopt on Adobe red's green
alone, and an empty voted set keeps. The selected5e-5 linear threshold is
a convention carried from R1's printed-digit rationale in codes of255,
not a threshold derived for linear-light values. At that selected rule the
outcome stays keep, with no ties.

No grey row discriminates: the largest linear difference between the two
candidates over every grey code of all six profiles at both depths is
`2.98e-7`, and the largest encoded shift is `6.1e-5` of 255 at Adobe 8-bit
code 251's red channel, with no stored byte flipping at any code. The
round 2 review's own figure over its reconstruction was `4.58e-5` of 255.

### OQ1, closed without an operator hand-check

The observation file with SHA-256 `397d7b49...` is not recoverable. It is
not in the tree, not in git history and not on this host's scratch. The
verdict does not depend on the grey lists, because no grey row
discriminates and the 36 primary rows the record names, six profiles times
three primaries times two depths, decide it. The instrument asserts the
record's published fingerprints instead, from
`docs/lld/pixel-pipeline.md:692` to `:698`: 132 native triples and 264
references across both modes, 84 in-gamut rows, which forces the white row
into the list at both depths in every profile, table2's 12-bit code 102
present with an in-gamut maximum of exactly `0.0055186096`, code 136
excluded, where the wider set's `0.0063` would otherwise be the maximum, a
bounded maximum of `0.3534772098` at Adobe red's green, and six unbounded
flags all on Adobe's primaries with the largest `1312.3506`. A
reconstruction passing all of them is recorded as "reconstructed,
consistent with the record's fingerprints".

### OQ4, the retained artefact is a committed per-row table

The comparison's per-row table is committed as
`docs/benchmarks/f271-icc-inverse.tsv`, the precedent
`docs/benchmarks/s46-colour-comparison.json` sets. The instrument prints it
to stdout and the operator redirects it. Columns: profile, depth, code,
record-named or reconstructed, both candidates' f32 bits and encoded
values, transicc unbounded and `-s`, truth, discriminating flag, winner.
The LLD quotes the file's SHA-256, one summary per profile, the overall
maxima, the verdict and the discriminating and tie counts. The file is in
the write set.

### S1, the Bradford guard pins the note's own digits

The Bradford guard asserts that the Annex E matrix with `[0][0] = 0.8950`
and the A.4 white reproduces B.2's printed adaptation matrix to within
`1e-14` per entry, measured this session at `4.4756e-16`. With Annex E's
printed `0.8951` the same construction misses B.2 by `5.661e-6`, so a
bound at about `5.7e-6` passes last-digit errors and cannot pin the
note's digits, which is why the guard asserts `1e-14`. The sRGB note's own
B.2 matrix therefore corresponds to a cone matrix whose first entry is
`0.8950`, one last digit from ICC.1:2022 E.3's `0.8951`, and that is the
recorded cause of the `5.661e-6` A.4-white residue D3 above measures. The
derivation itself keeps Annex E as printed, which the transicc probe
pins: Little CMS's own sRGB colourants match the `0.8951` construction and
not the `0.8950` one, at the probe's four decimals. The `0.8950` fact is
recorded in the LLD.

### S2, AC5's asserts live in `src/icc.rs` unit tests

`PCS_TO_SRGB` and the product are private, so `tests/icc.rs` cannot reach
them and round 1's AC5 fixture asserts are unimplementable there. The
asserts move into unit tests under `#[cfg(test)]` in
`crates/ocelli-pixel/src/icc.rs`. Each names its input, the four-decimal
D50 `0.9642, 1.0, 0.8249` and the sequential `f32` sum of the pipeline's
own dot, and its bound, `f32::EPSILON` for the D50 white's `1 1 1`, which
the measured `0.99999994, 0.99999994, 1.00000000` satisfies at half an
epsilon.

### S3, F-279 shares the LLD file

F-279 also edits `docs/lld/pixel-pipeline.md`
(`.claude/plans/F-279-design.md:916`: the ICC read path note, one lookup
through `icc_profile_element`, and the palette depths cached at
`with_icc`). The two write sets stay disjoint inside the file: F-271
appends its record beside the AC12 record and edits the stage 4 matrix
paragraph only on adoption, F-279 edits the earlier read-path paragraph
and the palette-depth sentence. Order: F-271 lands first and F-279 rebases
on it, because F-279's palette-depth sentence names `with_icc`, whose
behaviour F-271's adoption branch could change. `F-273-design.md` is never
opened by this story and is excluded from every grep.

### S4, the instrument asserts its own check values

The instrument asserts the derived `f32` bits equal this plan's check
values, colourants `0.436041251616 ...` and inverse
`3.134186267852783 ...`, and exits non-zero otherwise, in the
`verify_jpeg2000.rs` pattern of `main` calling `verify` and aborting on
error (`crates/ocelli-codec/examples/verify_jpeg2000.rs:7` to `:10`). A
reversed Bradford, colourants near `0.3904, 0.2035, 0.0264`, fails
mechanically instead of printing a plausible table.

### S5, the injection point sits behind a cargo feature

`parse_with_pcs_to_srgb` sits behind a cargo feature of `ocelli-pixel`
named `icc-instrument`, and the example declares
`required-features = ["icc-instrument"]`, so no permanent public API is
added to the published crate's default surface and `cargo check
--all-targets` skips the example while the feature is off. The wasm build
does not enable it: `bin/ocelli.sh:666` runs `wasm-pack build
crates/ocelli-wasm --target web` with no `--features`, and
the product's normal edge in `crates/ocelli-cache/Cargo.toml` depends
on ocelli-pixel with the instrument feature off, so the method is compiled out of the product module. The native
cross-target proof checks features agree across targets
(`bin/ocelli.sh`, the native arm), and an off-by-default feature is off on
both.

### Nitpicks applied

1. N1. Grey rows shift at most `4.6e-5` of 255, the round 2 review's
   figure over its reconstruction, measured this session at `3.1e-5` over
   the printed-colourant profiles' greys and `6.1e-5` over every grey code
   of all six profiles, and `0.0021` is the palette's keep cost, not a
   grey figure.
2. N2. The corpus ICC rows are 8-bit only
   (`scripts/corpus_synth.py:939`, `BitsAllocated = BitsStored = 8`). The
   12-bit row is the viewer's `icc-12` (`colour.mjs:45`).
3. N3. `crates/ocelli-pixel/src/icc.rs:23` to `:24` names Annex E but
   carries no entries, and `0.8951` appears nowhere in `crates/`.
4. N4. On adoption AC7 also lists the `tests/icc.rs:20` to `:38`
   module-comment figures, the shipped pair's `1.34e-5`, `2.66e-5`,
   `0.0026`, `0.0029`, `0.0054`, `1.1e-4`, `3294.6`, `0.044` and `0.31`,
   which the adopted pair's values replace.
5. N5. The retained table is in the write set (OQ4).
6. N6. The A.7 times inverse-B.2 residual is below `3e-15`, measured
   `2.220e-15`.

## What the specification does not cover

1. Neither ICC.1 nor IEC 61966-2-1 ranks the two candidate matrices. The HLD
   names no PCS to device matrix at all. The printed matrix came from
   F-240's pass 1 D2 ruling, and the decision procedure is the pass 3 lead
   ruling as amended by R1 and restated per the round 2 ruling D4. Everything
   about the decision procedure is this plan's, as ruled.
2. The exact per-row code list of the record's 22 rows per profile is not
   recoverable from the tracked tree. The record states the shape, 12 at 8
   bits and 10 at 12 bits, and pass 4 records the arithmetic `9 + 3 + 7 +
   3 = 22`. The round 2 amendment's OQ1 closes the question without the
   operator: the instrument states its row table explicitly as data, marks
   each row record-named or reconstructed, asserts the record's published
   fingerprints and refuses to run otherwise. The verdict rests on the 36
   primary rows the record names, which no reconstruction doubts.
3. The unit and tie rule of "closer". The pass 3 ruling says closer on every
   row. Round 1 left the metric as open question 2. Closed by the round 1
   lead ruling R1, and the counted unit and judging light settled by the
   round 2 ruling D4: per `(profile, depth, row, channel)`, judged in
   linear light before the clip, encoded as a secondary column, known
   answers voting, reported channels not voting, ties keep the printed
   matrix.
4. The measurement needs a second candidate through the true pipeline path,
   and parse has no second-matrix entry point today. This plan adds one,
   feature-gated, per the round 2 rulings D2 and S5, and rejects the
   second-copy alternative under Approach.
5. Where an adopted change leaves the fixtures. The specification is silent.
   This plan computes the blast radius now, under AC7, so the adopting
   change is not a surprise.

## Problem and reproducer

The shipped constant is the inverse of the note's printed D50 colourants.
On the Adobe RGB 1998 red row the two engines answer on opposite sides of
the colorimetric zero, because Adobe RGB 1998 and sRGB share the red
chromaticity `0.64, 0.33`. Reproduce on this host, which carries the exact
tool the record used:

```console
$ shasum -a 256 /opt/homebrew/bin/transicc
8b54599cdced07536b7a8b882a2a63b508d42351b02433ac33ad244697d8c3eb
$ transicc 2>&1 | head -1
LittleCMS ColorSpace conversion calculator - 5.1 [LittleCMS 2.18]
```

With the Adobe clip fixture
`an_out_of_gamut_device_colour_clips_to_the_display_range`, built as
`tests/icc.rs:508` to `:520` build it, `transicc -t1 -n -s
-i adobe.icc -o '*sRGB'` on device `255 0 0` prints `255.0000 0.0000
0.0233` (recorded at `.claude/reviews/F-240-working-pass-4.md`), while
Ocelli's `f32` reply through `IccProfile::parse`, `with_icc` and `map_into`
is `254.999985 0.353477 0.125654`. The green gap is `0.3535` of 255,
`+1.073e-4` linear against the tool's `-2.3e-6`, recorded as a D14
divergence with the cause named. A derived Bradford matrix lands at the
tool's side of that row, `-2.33e-6` computed above. What is absent is the
measurement of that alternative across every row and the recorded decision:
the story exists because the ruling ordered the measurement before any
change, not because a defect was observed in the shipped constant.

## Scope, API and compatibility

In scope:

- `crates/ocelli-pixel/examples/verify_icc_inverse.rs`, a committed,
  host-only instrument in the `verify_*` pattern of
  `crates/ocelli-codec/examples/verify_jpeg2000.rs`. It derives the
  candidate in `f64` at run time from the published constants, rounds each
  entry once to `f32`, asserts the plan's check values and exits non-zero
  on any mismatch (S4), loads the six profile fixtures from
  `tests/fixtures/icc/`, maps every AC12 row through the public route of
  D3 for both candidates, runs `transicc` when the host has it, prints the
  per-row table, the discriminating units, the predicted outcome and tie
  count, and the verdict, and writes nothing into the checkout, the F-272
  rule. Declared as
  `[[example]] name = "verify_icc_inverse" required-features =
  ["icc-instrument"]`.
- `crates/ocelli-pixel/tests/fixtures/icc/`, six committed profile bytes in
  the test builders' minimal six-tag shape, generated by a new stdlib-only
  `scripts/icc_profile_fixtures.py` (D1), which prints sizes and SHA-256s
  and carries the provenance note. Four of the six (`gamma1`, `gamma22`,
  `srgb_para`, `swap`) carry the same colourant words and curves as the
  viewer's committed fixtures, and `lut` is not among them because a
  lookup-table profile is refused, not measured. The two the viewer
  fixtures lack are `table2`, the two-entry `curv`, and `adobe`, the Adobe
  colourants with the `0x0233` curve.
- A parse-time injection point behind the `icc-instrument` feature (D2,
  S5), so the instrument measures the candidate through the one pipeline
  path instead of a second copy:

```rust
impl IccProfile {
    /// Parses the subset with a caller-supplied PCS to linear sRGB matrix
    /// in place of the crate's own constant.
    ///
    /// The product with the profile's colourants is computed inside, by
    /// the same private `product` the shipped path calls, so an injected
    /// candidate is bit for bit the constant that would ship. Both this method
    /// and parse delegate to private parse_with_matrix. parse supplies the
    /// private PCS_TO_SRGB constant. The caller supplies the PCS side only,
    /// never profile colourants. This is the F-271 measurement instrument's entry point,
    /// behind the `icc-instrument` feature, and the production route never
    /// calls it.
    #[cfg(feature = "icc-instrument")]
    pub fn parse_with_pcs_to_srgb(
        bytes: &[u8],
        pcs: [[f32; 3]; 3],
    ) -> Result<Self, IccError>
}
```

  The shared body is a private `parse_with_matrix` function that both
  `parse` and the featured method call, taking the bytes and the three by three PCS matrix, so
  the refusal order and every parse behaviour stay one code path. One
  in-crate unit test asserts `parse(b) ==
  parse_with_pcs_to_srgb(b, PCS_TO_SRGB)` for one committed fixture (D2),
  compiled under the feature.
- The decision, applied by the R1 rule with D4's counted unit, and the
  record either way.
- The retained per-row table `docs/benchmarks/f271-icc-inverse.tsv`
  (OQ4).
- If adopted: the constant and its doc comment change, the derivation unit
  test is rewritten to recompute from the published primaries, Bradford and
  PCS D50 and assert the constant bit for bit in the
  `the_pcs_to_srgb_matrix_is_the_printed_d50_inverse` pattern
  (`crates/ocelli-pixel/src/icc.rs:794` to `:849`), the `tests/icc.rs`
  module-comment figures are re-derived (N4), every affected fixture
  expectation is re-derived by hand from the published texts and the new
  constant, and the full comparison is re-run and recorded.

Non-goals: any change to `encode_srgb`, to the clip, to `product`, to the
TRC parsing, or to any refusal. No profile bytes change, corpus or fixture.
No tolerance changes. No Little CMS dependency, source or shipped artefact.
No GPU route change: `ColourLut::icc` stays unavailable. No new deviation.
The feature ships enabled for no product target.

Compatibility: the injection method is additive API behind an off-by-
default feature with one named caller. If the matrix is kept, the method
stays as the instrument's entry point and the product behaviour is
unchanged.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Stage 4 parse, once per held frame | `IccProfile::parse` at `crates/ocelli-pixel/src/icc.rs:122` | Product from `PCS_TO_SRGB` and the profile's colourants at `:213` | The converted colour, unchanged unless adopted |
| The F-271 instrument | `examples/verify_icc_inverse.rs` through `parse_with_pcs_to_srgb`, `ColorTransform::with_icc` and `map_into` | Host-side, manual, `icc-instrument` on, no checkout writes | The per-row table, the discriminating units, the predicted outcome and tie count, the verdict, the record's figures |
| The injection point | `IccProfile::parse_with_pcs_to_srgb`, private `parse_with_matrix` body | Instrument only, feature-gated | A profile whose product is `product(&pcs, &colourants)` |
| The colour window and bytes | F-239's `ColourWindow` and `colour_bytes_into` at `crates/ocelli-render/src/cpu.rs:907`, the colour route's `map_colour` at `:952` | Unchanged, windows the unrounded output | Unchanged unless adopted |
| The folder viewer's ICC fixtures | `examples/folder-viewer/tests/fixtures/icc_*.icc` | Unchanged | Unchanged |
| The AC12 record | `docs/lld/pixel-pipeline.md` | Append the F-271 record beside it | The decision and its numbers |
| The retained table | `docs/benchmarks/f271-icc-inverse.tsv` | Operator redirect of the instrument's stdout | One row per `(profile, depth, code)` |

Units, rounding and selection stay owned where they are: the device
normalisation by `2^n - 1` at `crates/ocelli-pixel/src/icc.rs:710` to `:718`,
the clip before the encode, the tier C byte rule in the viewer. The story
changes at most one constant and adds one feature-gated method.

## State transitions and invariants

Not applicable. The constant is fixed at build time and the pipeline is
stateless over a held frame. The one stateful artefact is the record, which
is append-only prose in `docs/lld/pixel-pipeline.md`, and the adopted-or-kept
decision changes no runtime state: a retry of any transform gives the same
answer before and after, because the transform depends on the bytes and the
build, not on history.

## Ownership, commit and recovery

Not applicable as to runtime state. The instrument owns nothing: it writes
nothing into the checkout, creates no file, and holds no resource beyond the
transicc child process it spawns and waits for. If the tool is absent the
instrument prints the native half and says the tool half did not run, which
is an observation and never a pass. A fingerprint or check-value mismatch
exits non-zero before any table is printed, so a failed run cannot leave a
plausible half-table behind. An identical repeated run repeats the child
process and prints the same table for the same build, because both
candidates are pure functions of the committed fixtures and the published
constants.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|---------------------|-------------------------------|------------------------|
| AC1 | The candidate is derived at run time in `f64` from the sRGB note's A.1 primaries and A.3 chromaticity white, the ICC.1:2022-05 E.3 linearized Bradford cone matrix and the 7.2.16 PCS D50 decimals, and each entry is rounded once to `f32`. The record's white is the chromaticity white, named per D3. The check values are this plan's: colourants `0.436041251616 ...`, inverse `f32` `3.134186267852783 ...`. The instrument asserts the bits and exits non-zero on any mismatch (S4) | The instrument's own assertion, and its printed derivation against this plan. A reversed Bradford, colourants near `0.3904, 0.2035, 0.0264`, measured this session, exits non-zero | A matrix transcribed from a third-party table, or a Bradford direction reversed, which fails the asserted bits mechanically | implementation |
| AC2 | The instrument is committed and re-runnable: `cargo run -p ocelli-pixel --features icc-instrument --example verify_icc_inverse` dumps both candidates' `f32` replies for every row, and with the host tool present prints the distances, the discriminating units, the predicted outcome and tie count, and the verdict. It writes nothing into the checkout. With the feature off, `cargo check -p ocelli-pixel --all-targets` skips the example and the public surface carries no new method (S5) | The example builds under `check --all-targets` with the feature on and runs on the developer host, and the feature-off check compiles clean | A scratch instrument deleted after the run, the F-240 failure that lost the row set, or an unguarded method that ships in the default feature set No-feature cargo doc HTML absence check rejects an unguarded public method. | implementation |
| AC3 | The six committed fixtures are pinned to the test builders: a test in `crates/ocelli-pixel/tests/icc.rs` rebuilds each profile with the existing `profile`, `xyz`, `curv` and `para` builders and asserts byte equality with `tests/fixtures/icc/` (D1). The builders' sizes are 312 bytes for the five `curv` profiles and 360 for the `para` type 3 profile, measured with the padding rule of `tests/icc.rs:134` to `:181` | `icc_fixtures_match_the_test_builders`, and the generator's printed SHA-256s beside them | An instrument whose profiles drift from the record's, silently changing the row set's transforms, or a generator reusing the corpus generator's nine-tag556 to612 byte shape | implementation |
| AC4 | The comparison covers every AC12 row: the row table stated in the instrument as data, 22 rows per profile, 12 at 8 bits and 10 at 12 bits, 132 native triples and 264 tool references across both modes, the record's own counts. Each row is marked record-named or reconstructed, and the instrument asserts the record's published fingerprints per OQ1 and exits non-zero if any fails: the 84 in-gamut rows, table2's 12-bit code 102 with the in-gamut maximum exactly `0.0055186096` and code 136 excluded at `0.0063`, the bounded maximum `0.3534772098` at Adobe red's green, and the six unbounded flags counted per row triple, eight if counted per channel, on Adobe's primaries with the largest `1312.3506` | The instrument's row table and its printed per-profile counts against `docs/lld/pixel-pipeline.md:692` to `:698`, and its non-zero exit on a mismatched reconstruction | A row set smaller than the record's shape, an unstated one, or a reconstruction whose fingerprints do not match the record's | implementation |
| AC5 | The round-trip bound is stated from the two standards and asserted. On adoption a unit test in `src/icc.rs` (S2) asserts the adopted constant times the fixture colourant words within `1.2e-4` per entry, the implementer recomputing the actual maximum from their own derivation, and names both causes, the s15Fixed16 quantisation ICC.1 Table 4 gives and the adaptation residue between the note's printed D50 matrix and the primaries-derived one, and asserts the D50 white maps to linear `1 1 1` within `f32::EPSILON`, input the four-decimal D50 and the sequential `f32` sum, computed `0.99999994, 0.99999994, 1.00000000` in the pipeline's own `f32` arithmetic. The IEC encode round trip stays exact and the `parametric_type_three_srgb_is_the_identity` fixture (`crates/ocelli-pixel/tests/icc.rs:378`) keeps passing | The adopting unit tests, hand values in their comments citing ICC.1:2022 Table 4 and Annex F.3, the sRGB note A.7 and B.2, and DICOM PS3.3 C.11.15 | Copying the shipped pair's `1.34e-5` onto the derived pair, which fails at the measured `f32` maximum `1.126e-4`, or widening any bound to pass | implementation |
| AC6 | The decision is all or nothing, under the R1 rule with D4's counted unit: judged against colorimetric truth in linear light before the clip on the voting units, Little CMS recorded as a secondary column with the non-discrimination sentence, reported channels not voting, and ties keep the printed matrix. The instrument prints the predicted outcome and tie count before measuring, and what the wrong rules would conclude through a `--rule` flag so the reviewer sees the difference | The example's #[test] decision truth table: derived wins all votes adopts, derived21/shipped1 keeps, derived21/tie1 keeps, no voted units keeps, run by cargo test -p ocelli-pixel --features icc-instrument --example verify_icc_inverse. The printed verdict and predicted outcome beside the `--rule any-row` demonstration, and the D4 restated counts: linear25 discriminating per depth,21 voted, shipped20, derived1, ties0, reported4, encoded 29 per depth with shipped 20, derived 7, reported 2 | Adopting on the encoded column alone, on the Adobe row alone, on a majority, on a tie, or on Little CMS agreement, which cannot discriminate | implementation, reviewer |
| AC7 | If adopted: the constant, its doc comment and the derivation test change together, the `tests/icc.rs` module-comment figures are re-derived (N4), every affected expectation is re-derived by hand from the published texts and the new constant, never from the product's own output, and the full comparison is re-run. The minimum extent is computed now: the palette fixture goes red, its green reply moving `0.0064`, blue `0.0040` and red `0.0003` against its 1e-3 bound, the D1 Adobe clip fixture goes red, its red row's green moving from `0.3481` to `0.0000` and its blue from `0.1255` to `0.0233` against the 0.05 bound, and the printed-inverse unit test is replaced. The viewer rows: the grey and primary rows of `preview.rs:8689` and `colour.mjs:40` to `:45` shift at most `4.6e-5` of 255, measured `3.1e-5` over the printed-colourant profiles' greys, and their clipped channels stay exact, and the swap rows shift by up to `0.0134` of 255, device green's blue `0.0134` to `0.0000` and device red's blue unclipping from `-1.5e-6` to `+1.9e-6` linear, `0.0000` to `0.0063` encoded, with no stored byte flipping anywhere | The adopting diff, with the re-derived values' hand computations in comments, and the suites green | Editing the constant and leaving those three red, or deriving new expectations by reading back the edited constant | implementation, reviewer |
| AC8 | If kept: no product change, the printed matrix stays, the record states both candidates' per-row distances, the decision, the tool identity and the window consequence, and the Adobe row remains the recorded D14 divergence with the derived candidate's figures beside it. The retained table `docs/benchmarks/f271-icc-inverse.tsv` holds the per-row data and the LLD quotes its SHA-256, one summary per profile, the overall maxima, the verdict and the discriminating and tie counts (OQ4) | `docs/lld/pixel-pipeline.md` and the committed table | A silent keep, a keep that deletes the instrument, or a record without the per-row table | implementation, reviewer |
| AC9 | Little CMS is a host tool only. No manifest gains a dependency, verified by the S3 check: `grep -c lcms Cargo.lock` prints 0 and `cargo tree` lists no Little CMS crate, commands the reviewer re-runs, and the record names the tool version and binary SHA-256 beside the figures, compared with the AC12 record's `8b54599c...`, verified identical on this host. No Little CMS source is read: a reviewer attestation recorded beside the figures | The record, the S3 grep and `cargo tree`, and the attestation | A lcms2 dependency in a manifest, or a source reading without the attestation | implementation, reviewer |
| AC10 | Either way, no non-ICC regression: `no_profile_is_byte_identical_to_f_239` and the F-239 colour fixtures stay byte-identical, the wasm size gate passes with neither budget file edited and any delta attributed, the example and fixtures being outside the wasm graph (S5). The four corpus ICC rows' candidate bytes stay byte-stable under the oracle gate on adoption, measured: the `64, 128, 192, 255` grey rows and the swap pair store the same bytes under both candidates. The corpus ICC rows are 8-bit only (`scripts/corpus_synth.py:939`), so their 12-bit stability is claimed nowhere, and the viewer's 12-bit row is
`icc-12` (`colour.mjs:45`), byte-stable, measured per N2 | `bin/ocelli.sh gate wasm`, `cargo test -p ocelli-pixel -p ocelli-render`, and on adoption `cargo test -p ocelli-folder-viewer` with `bin/ocelli.sh gate viewer-browser` | An instrument or API that reaches the product's wasm graph and moves a budget, or an adoption that flips a stored corpus or viewer byte | implementation |

Unrun ownership. The comparison runs on the developer host, where AC12 ran
and where `transicc` 2.18 is verified present. If the tool or the host is
unavailable, AC2's tool half, AC4's reference column, AC6's verdict and the
record stay open with that owner named, per F-240's evidence-feasibility
rule. A missing observation never becomes a passed row.

## Approach

1. `scripts/icc_profile_fixtures.py`, stdlib-only, writes the six minimal
   profiles into `crates/ocelli-pixel/tests/fixtures/icc/` from the
   published words and curves in the builder's six-tag shape, prints sizes
   and SHA-256s, and carries the provenance note (D1).
2. The pin test of AC3 lands in `crates/ocelli-pixel/tests/icc.rs`.
3. The private `parse_with_matrix` body, the `parse` delegation and the
   feature-gated `parse_with_pcs_to_srgb` land in
   `crates/ocelli-pixel/src/icc.rs`, with the in-crate identity unit test
   behind the feature (D2, S5).
4. `crates/ocelli-pixel/examples/verify_icc_inverse.rs` derives the
   candidate in `f64`, rounds each entry once to `f32` in the
   `crates/ocelli-pixel/src/icc.rs:838` to `:843` cast pattern with the
   same one-line cast justification, asserts the check values and exits
   non-zero otherwise (S4), then maps every row through
   `parse_with_pcs_to_srgb`, `ColorTransform::with_icc`, which tabulates,
   and `map_into`, with `with_sample_scale` for the 12-bit rows (D3). It
   never computes a product of its own and never calls `tabulated`, which
   is `pub(crate)`. It runs the tool and prints the row table, the
   discriminating units, the predicted outcome and tie count beside the
   measured verdict, and the record.
5. Run on the developer host, the table redirected to
   `docs/benchmarks/f271-icc-inverse.tsv` (OQ4). Record in
   `docs/lld/pixel-pipeline.md`.
6. Apply AC7 or AC8.

Rejected alternatives:

- An instrument that recomputes the chain itself, curves included, would be
  a second copy of stage 4's arithmetic against HLD section 18's rule, even
  with a validation column, because the copy could be right while the
  pipeline is wrong and the comparison would then measure the wrong thing.
- Feeding a companion profile whose colourant tags pre-multiply the
  candidate would inject the candidate through the existing parse, but the
  `s15Fixed16` encoding of the derived tags adds about `1e-5` linear of
  quantisation noise, the same order as the distances near black being
  measured. Rejected for precision, stated so it is not reinvented.
- Averaging the two matrices, switching per row, or adopting on the
  identity window are rejected by the R1 rule with D4's unit: judged
  against colorimetric truth in linear light on the voting units, all or
  nothing, ties keep printed.
- A transform-level injection taking the finished product or the colourants
  as arguments would let a caller supply an inconsistent pair or measure an
  instrument-side multiplication. Rejected by D2: the injection is at
  parse, the colourants come from the bytes, and the product is the
  pipeline's own.

## Dependencies, write ownership and resources

Depends on F-240, which is done. In S48 the only other story near these
files is F-279, which also edits `docs/lld/pixel-pipeline.md`
(`.claude/plans/F-279-design.md:916`), on which S3 above fixes the
disjoint sections and the order, F-271 first, F-279 rebasing. No file in
this plan's write set is in another S48 story's write set on the same
reading. `F-273-design.md` is never opened and excluded from every grep.

Writes: `crates/ocelli-pixel/src/icc.rs`,
`crates/ocelli-pixel/tests/icc.rs`,
`crates/ocelli-pixel/tests/fixtures/icc/`,
`crates/ocelli-pixel/examples/verify_icc_inverse.rs`,
`crates/ocelli-pixel/Cargo.toml` for the `icc-instrument` feature (S5),
`scripts/icc_profile_fixtures.py`, `docs/lld/pixel-pipeline.md` and
`docs/benchmarks/f271-icc-inverse.tsv` (OQ4). On adoption, no other
product file changes. The instrument is native-only and needs no new
dependency: the example is a separate host target of a `no_std` crate, in
the `crates/ocelli-codec/examples` pattern, and links `std` as
`verify_jpeg2000.rs` does. The fixture generator is stdlib-only (D1) and
needs nothing beyond the Python standard library on the generating host.
No GPU, no browser, no corpus access, and no reading of `corpus/data`.

## Verification and evidence reuse

### Lead amendment, CI invocation of the expanded test gate

The feature floor attempt on staged implementation tree
`efb1360bb8b80396e4243b987e01c751593a2b04` refused CI coverage. The
expanded `test` arm has multiple commands joined with `&&`, while CI invokes
only `cargo test --workspace`. Direct commands in separate steps do not
prove the arm's order or failure propagation.

Add `.github/workflows/ci.yml` to this story's write set. Replace its direct
workspace-test invocation with `bin/ocelli.sh gate test`, after the existing
Rust toolchain setup. Preserve every gate, command, feature invocation and
failure condition. Do not split the arm into independent CI steps or exempt
it from the floor. The CI-floor guard and its unmutated sandbox control must
pass, followed by independent review and verification of the new staged
union. Removing the gate-name invocation must make the CI-floor guard refuse
again. The prior clean review remains evidence for its exact earlier tree,
not approval of this repair.

The next floor attempt found an affected probe fixture. The selector
`_a_gate_whose_arm_names_a_test_suite` in `scripts/guards/catalogue.py`
accepts any command carrying ` -p `. With `test` now invoked by name, it
selects Cargo's package option instead of unittest discovery's test-pattern
option. The existing `ci-floor.narrowed-arm-command` then reaches the
multi-command refusal, not its declared narrowed-discovery refusal.

Add `scripts/guards/catalogue.py` to this story's write set. Constrain that
selector to an actual unittest-discovery command with its pattern option.
Preserve the tested wrong pattern, the refusal marker, all probes and the
production CI-floor guard. The existing permanent probe must pass on the
corrected runner and fail at the wrong refusal if the broad selector is
restored. Run the complete guards gate before returning. No new guard
exemption, widened match or changed expected refusal is authorized.

A separate checkout-write failure occurred while the coordinator ran the
oracle beside the floor's producer-tree snapshot test. Finish the oracle
run, then replay the test and final verification serially. If it still
fails without a competing writer, investigate that as a separate defect.
Do not weaken the producer-tree snapshot guard.


The existing floor `test` gate adds both feature-on invocations:

```bash
cargo clippy -p ocelli-pixel --features icc-instrument --all-targets -- -D warnings
cargo test -p ocelli-pixel --features icc-instrument
cargo test -p ocelli-pixel --features icc-instrument --example verify_icc_inverse
```

The first two join bin/ocelli.sh's existing test arm so default profiles
compile and exercise the instrument feature. The example test invocation
also belongs there because its decision truth table lives in the example.
All are CPU-only and need no corpus or external Little CMS binary. The
measurement itself still runs separately with the pinned host tool.
bin/ocelli.sh joins the explicit write set. AC2 additionally builds
`cargo doc -p ocelli-pixel --no-deps` with no feature, then asserts
parse_with_pcs_to_srgb is absent from IccProfile's generated HTML page.


Focused checks while iterating: `bin/ocelli.sh check ocelli-pixel`,
`bin/ocelli.sh test ocelli-pixel`,
`cargo test -p ocelli-pixel --features icc-instrument` for the
feature-gated unit tests, `bin/ocelli.sh clippy ocelli-pixel` and
`cargo fmt --all --check`. The instrument is exercised by
`cargo run -p ocelli-pixel --features icc-instrument --example
verify_icc_inverse` on the developer host, with `TRANSICC` overriding the
tool path and stdout redirected to
`docs/benchmarks/f271-icc-inverse.tsv` (OQ4). Final profile once at the
integration tree, and on adoption also `bin/ocelli.sh gate wasm`, the
viewer's Rust suite `cargo test -p ocelli-folder-viewer` and its browser
gate `bin/ocelli.sh gate viewer-browser`, because the converted bytes of
the profiled rows move within tolerance, and because the stored bytes are
measured byte-stable under both candidates, D5 and AC10. Evidence
identity: the tool version string and binary SHA-256, the fixture SHA-256s,
the instrument's own printed derivation and its non-zero-exit assertion,
and the native executable path. Two design-round observations on this host
are recorded for the implementer: the Little CMS `*sRGB` probe under R1,
and the byte-stability sweep of the viewer rows (`preview.rs:8689`,
`colour.mjs:40` to `:45`) and the four corpus ICC rows. Evidence
invalidates on any later stage 4 change, which re-runs the comparison
through the committed instrument, and on any tool upgrade, which
re-records the identity. The AC12 record stays as the historical
observation. This story adds no benchmark subject and claims no timing,
the docs/benchmarks file being a comparison record like its s46 precedent.

## Boundary and tier

- wasm-bindgen: not touched
- Pixels across the boundary: no
- Render-loop allocation: none. The constant is build-time and the instrument is host-side
- unsafe: none
- Tier A (WebGPU): unavailable for a profiled frame, unchanged from F-240. `ColourLut::icc` keeps returning unavailable and a GPU route reports it rather than drawing device RGB. The story changes no tier behaviour
- Tier B (WebGL2): unavailable, same as tier A
- Tier C (CPU): full for the subset, unchanged. The conversion is CPU arithmetic through `ColorTransform::map_into` on every tier that draws it, and this story changes at most the constant that path reads

All three rows are required. The feature is off in the wasm build (S5), so
no tier's wasm module changes.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | The six committed profile bytes equal the test builders' output, DICOM PS3.3 C.11.15 cited for the profile's place in the stage | `crates/ocelli-pixel/tests/icc.rs`, AC3 |
| unit | `parse(b)` equals `parse_with_pcs_to_srgb(b, PCS_TO_SRGB)` on one committed fixture, the delegation identity | `crates/ocelli-pixel/src/icc.rs`, behind the feature, D2 |
| fixture | On adoption, the constant equals the `f32` rounding of the `f64` derivation from the published primaries, Bradford and PCS D50, the sRGB note A.1, A.3 and B.2, ICC.1:2022-05 E.3 and 7.2.16, and DICOM PS3.3 C.11.15 cited | `crates/ocelli-pixel/src/icc.rs`, unit test |
| unit | On adoption, the Bradford construction with the Annex E matrix and `[0][0] = 0.8950` and the A.4 white reproduces B.2's printed adaptation matrix within `1e-14` per entry, so a wrong Bradford entry fails, measured `4.4756e-16` this session, per S1 | `crates/ocelli-pixel/src/icc.rs`, unit test |
| unit | On adoption, the round-trip asserts of AC5 in `src/icc.rs`: the product bound `1.2e-4` with both causes named, and the D50 white to `1 1 1` within `f32::EPSILON` from the four-decimal D50 and the sequential `f32` sum, DICOM PS3.3 C.11.15 cited | `crates/ocelli-pixel/src/icc.rs`, S2 |
| conformance | The two-candidate comparison over every AC12 row against `transicc`, both modes, with the discriminating units, the predicted outcome and the tie count | The recorded run in `docs/lld/pixel-pipeline.md` and `docs/benchmarks/f271-icc-inverse.tsv`, AC4 and AC6 |
| integration | Untagged and non-ICC frames byte-identical | `crates/ocelli-pixel/tests/icc.rs`, AC10 |

The fixture rows are mandatory for the matrix arithmetic per HLD 27.2 R3,
and their expected values are hand-computed from the two published texts
and DICOM PS3.3 C.11.15, never from the implementation.

## Parity surface covered

None. `grep -n -i icc docs/hld/B-parity-surface.md` finds no row, and
cornerstone3D 5.8.2 applies no ICC profile, so there is no parity claim here
either way. The six ICC colour views in
`tools/oracle/compare-expectations.json:145` to `:160` are unmeasured under
D-16 and stay so. Those six are corpus views and not the measurement's six
profiles, two of which, `table2` and `adobe`, are not corpus rows at all.

## Deviations

None new. The record's shape follows decision D14. D-23, D-29 and D-30 are
touched by nothing here.

## LLD impact

The measurement's keep verdict establishes the printed inverse for profiles
carrying printed colourants. Twenty voted units belong to profiles whose
exact inverse is the shipped constant. This does not establish a verdict
for primaries-derived colourants such as Little CMS's *sRGB. Record that
scope explicitly. The normal dependency edge to ocelli-pixel includes
ocelli-cache/Cargo.toml, not merely a wasm dev-dependency. The measured
Bradford residual is below1e-15, distinct from the guard tolerance1e-14.


- `docs/lld/pixel-pipeline.md`: the F-271 record beside the AC12 record,
  the derivation with its check values, the round-trip bound and its two
  causes, the per-row comparison and the decision, and on adoption the
  stage 4 matrix paragraph at `:663` to `:690` rewritten to the adopted
  constant. The record states the `0.8950` fact of S1: the sRGB note's own
  B.2 adaptation corresponds to a cone matrix whose first entry is
  `0.8950`, one last digit from ICC.1:2022 E.3's `0.8951`, which is the
  cause of the `5.661e-6` A.4-white residue, and quotes the retained
  table's SHA-256, one summary per profile, the overall maxima, the verdict
  and the discriminating and tie counts (OQ4).
- No other LLD file. The injection method is documented in the same file's
  stage 4 section, not in a new one. F-279 edits this file's read-path
  paragraph, disjoint from both, per S3.

## User-facing documentation impact

No change, either way. `README.md:626`,
`examples/folder-viewer/src/use.html:219` and `:778` and
`examples/folder-viewer/src/more.html:190` describe the subset and its
application and quote no matrix number, so an adopted constant changes no
sentence there. The implementer still searches all three for every name
this story adds, per the implement-feature section 7 rule, and finds only
`verify_icc_inverse` and the `icc-instrument` feature, neither of which is
user-facing.

## Open questions

1. **The exact grey code lists of the record's 22 rows per profile.
   CLOSED by the round 2 lead ruling, OQ1 in the amendment:** the
   observation file is not recoverable, the verdict does not depend on the
   grey lists because no grey row discriminates and the 36 primary rows
   decide it, the instrument asserts the record's published fingerprints
   and refuses a reconstruction that fails them, and a reconstruction
   passing all of them is recorded as reconstructed and consistent.
2. **The unit and tie rule of closer. CLOSED by the round 1 lead ruling,
   R1 in the round 1 amendment, with the counted unit and judging light
   settled by the round 2 ruling D4:** per `(profile, depth, row,
   channel)`, judged in linear light before the clip, encoded as a
   secondary column, known answers voting, reported channels not voting,
   ties keep the printed matrix. At the selected5e-5 rule per depth:
   25 discriminating,21 voted,shipped20,derived1,ties0,reported4, so keep.
   Keep holds below9.9983e-5, the band[9.9983e-5,1.096e-4) would adopt,
   and no voted units keeps. This threshold is a convention, not a theorem.
3. **The injection point's API shape. CLOSED by the round 2 lead ruling,
   D2 with S5:** `IccProfile::parse_with_pcs_to_srgb(bytes, pcs)` behind
   the `icc-instrument` feature, `parse` delegating through the private
   shared body, the in-crate identity test, the example's
   `required-features`, and no wasm build enabling it. The rejected
   options stand: an instrument-local recomputation violates the one-copy
   rule, and a `#[doc(hidden)]` method hides from rustdoc while staying in
   the wasm graph.
4. **Whether the record names one bound number or a per-row table.
   CLOSED by the round 2 lead ruling, OQ4:** the per-row table is
   committed at `docs/benchmarks/f271-icc-inverse.tsv`, the instrument
   prints it and the operator redirects it, and the LLD quotes its
   SHA-256 and the summary figures.

No material question remains open. **Status stays draft** for the
coordinator's approval, which is this round's gate and not this plan's to
set.
