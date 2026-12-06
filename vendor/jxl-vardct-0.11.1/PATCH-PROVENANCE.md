# jxl-vardct 0.11.1 qualification patch provenance

Status is F-259 candidate. JPEG XL JPEG Recompression qualification is open.

- Package `jxl-vardct` 0.11.1 under MIT OR Apache-2.0.
- Archive https://crates.io/api/v1/crates/jxl-vardct/0.11.1/download
- Repository https://github.com/tirr-c/jxl-oxide
- VCS revision `f37ac036ef3b6b74be3c76e88fb5f371efeb5b07`.
- Published archive SHA-256 `ce72a18c6d3a47172ab6c479be2bdb56f22066b5d7092663f03b4490820b4511`.
- Verified the cached archive against the original lock before extracting
  its fifteen files. Original inventory SHA-256
  `ecbeabea36d806bb82059b30a3c7636a2759fe9661ecc0793fa6566759487377`.
- Original MIT notice SHA-256
  `23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3`.
- Original Apache notice SHA-256
  `62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a`.

| File | Published SHA-256 | Candidate SHA-256 |
|------|-------------------|------------------|
| `src/dequant.rs` | `44cf3c563249cbd73c3e9a88008eb663726aee167909835fce2e6f246259a968` | `6752df0a7beb6b501a786c763a4c2b27613cb054a6419d9cf7e6f904639e824d` |
| `src/hf_pass.rs` | `80f7d6529daf2b74a2b02ade38a292a9490e6b39c208dfd500b3ad266df9c5fb` | `78f2b9a3c94a4046d78d4175f72d01cb3d8ad1c682d043822c3454bdea5376fe` |
| `src/lf.rs` | `595ead76a5b1433a5a1b8c24e5635e47eccfd2d2d4201ae05b9df73966b3abf7` | `3297942672bd2ab7f892517871b6fdd70ffda1a08fca5920d6205b6f55f8b590` |
| `src/hf_metadata.rs` | `ea468db75db9d20c16bcd041c41b7f8f25f517bee54655305d02a0a6c75683b5` | `4bdd861897ede3fffe27f991ac589a45df9c6f2ba8de5b5e3837894710bfe02d` |
| `src/hf_coeff.rs` | `3376eaa21f27c78e552e41804c5e78da2b052abd9288c15b2730f0f7b69583d6` | `666b78fb9a86d7a5cd4ce79778ad71d65f6090df3841943a5a23a870ef96c238` |

The dequantization transpose values and retained table descriptors use
fallible exact reservation. The controlled frame charges both destination
allocations to its existing separate workspace tracker before reserving
them and holds both charges with the transpose tables. Raster consumers
retain the original matrix calculation and API. Controlled pass setup
forwards the same workspace to the prefix alphabet count table owner
for both direct decoders. The three published unsafe constructs are
byte-identical in their original files.

The temporary fixed matrix parameter descriptors, retained raster
descriptors and retained JPEG integer matrix copies also reserve
fallibly. The workspace charges both the JPEG values and descriptors
before reservation. The parameter descriptor charge releases after the
parameters are consumed. Raw parameter decoding passes the controlled
workspace to the modular tree descriptor list. The three input channel
descriptors use a single fallible charged reservation through the
Modular parser. Each descriptor retains the original zero-shift
interpretation. Raw raster matrix values use fallible reservation with
a retained charge derived from their checked dimensions and three
lanes. The original denominator calculation is preserved. Non-raw
DCT interpolation uses a fixed stack array with the 16-band limit
from the encoded parameter count. The direct DCT raster matrix family
charges each lane's checked geometry before reserving its aggregate
output and holds that charge for the lifetime of the matrix set.
The shared interpolation function reserves its result fallibly.
Hornuss, Dct2, Dct4, Dct4x8 and AFV use their fixed 8 by 8 lane size
for separate retained charges and share a fallible exact constructor.
Dct4 and Dct4x8 write their 4 by 4 and 8 by 4 intermediates into
fixed stack storage. AFV keeps both its 8 by 4 and 4 by 4 interpolation
results in fixed local arrays through raster construction. Default and
encoded Dct4 and Dct4x8 parameter lanes fit inline within the already
charged parameter descriptors. The four-bit count bounds all three lanes
for each family. Default values and encoded scaling are preserved. Entropy state and
remaining modular owners remain subject to full candidate qualification. AFV keeps 27 fixed bias values in the charged
parameter descriptor. Each of its two independent band sets reserves
exactly three lanes of coefficients after an optional workspace debit.
Both charges live through AFV interpolation and release when its
temporary parameters are consumed. Default values and encoded scaling
are preserved.
Direct DCT uses the same fallible contiguous owner as AFV. Default
lane arrays have six to eight coefficients. Large transform defaults
write their leading coefficient and seven common bands into the same
eight-coefficient lane without a growing temporary vector. Direct
encoded bands keep the bitstream count, lane order and leading scale.

Raw VarDCT quantization passes the reconstruction workspace to the
Modular header reader as well as its subimage decoder. The already
charged quantization channel descriptors and sample grids retain their
own budgets.

The raw quantization arm reserves separate shared charges for the
three channel descriptions and three destination grid descriptors.
It refunds channel descriptions when it consumes the Modular image,
and retains the grid descriptor charge through sample conversion.
Transform and borrowed subimage storage remain separate owners.

Controlled raw matrix preparation passes the existing shared
workspace through the Modular subimage handoff, including the
independent mutable entropy state.

Raw matrix decoding also calls the fallible shared-workspace inverse
before handing the resulting grids back to VarDCT. An inverse refusal
leaves the matrix unavailable to the remainder of reconstruction.

Controlled low-frequency coefficients and block metadata use the
bounded Modular parser, decoder, and inverse. Fixed channel inputs
have separate short-lived charges. The coefficient result retains its
source and image descriptors. The metadata conversion releases source
descriptors when it consumes them and retains the grid charge
through conversion.

The high-frequency context parser reserves each threshold vector and
the block context map before filling them. Both the default map and
explicit clustering retain their workspace charges. The ordinary
bundle entry preserves the preceding bitstream and map semantics.

Pass coefficient decoding uses a fallible, independently charged
entropy clone in the reconstruction path. The clone and its mutable
decoder state are released before their enclosing charge.

Controlled custom coefficient orders retain exact charges for all
three colour lists. The entropy permutation parser receives the same
workspace. Controlled large natural orders use a fallible cache
owned by each parser or coefficient decode. Ordinary callers retain
the existing lazy order table and the audited unsafe source.
