# F-270 zero-precinct resolution amendment, independent pass 1

Reviewed 2026-11-15. Author of the qualification and isolated diagnostic: root Codex coordinator. Product decoder author: GLM. Reviewer: independent Codex agent review_f265.

Disposition: the bounded geometry design amendment is approvable. Counts: 0 defects, 0 smells, 0 nitpicks. The qualified controls establish the packet-domain defect, replacing checkpoint S1's earlier uncertainty for this specific case. This does not approve an unimplemented permanent repair, the complete feature, or the original varied-image source assertion.

## Sources and identity

Reviewed the coordinator supplement, original independent decoder checkpoint, current zero-precinct amendment and relevant existing geometry scope, frozen packet reader and isolated diagnostic. Loaded canonical dicom-expert and dicom-tooling instructions before pixel work. The primary-source review used the supplied T.800 edition and rendered pages rather than a copied equation alone.

| Source | SHA-256 |
| --- | --- |
| Worker `.claude/plans/F-270-design.md` | `7ac0ef76ec93437f9072c5d43be88c9982fd64f10231b21c36b4991ac1c0cc6e` |
| Canonical odd-tile qualification supplement | `bebc2c0046204de2cd618570f4df48b46cacc5884703f18e3b4ea3b7fca07384` |
| Canonical independent decoder checkpoint pass 1 | `138680a1f7a4d5345967ce6df8803d305d6f5bc19096ffc4cbcb8ddd710446a4` |
| Frozen packet reader | `7e842066dfed38628673e1d2361bb7c92dfb62abde10e07a3906b467cf68efaa` |
| Isolated diagnostic packet reader | `dfab0d140c5702b19d49f761740e788306a1e32d5ac856ef2c3b4765afee52ec` |
| Qualified probe `src/main.rs` | `ffd197a958af3da0d9c10be11ab84f178db3e348034f520ec2e4610f0450fc90` |
| T.800 (08/2002) PDF | `f6623d00cc7451c339db45dfcce3dd5d2524490e45e01f42e1eb5221cb4abf28` |
| Physical PDF page 65 render | `4b5bd286ebdc6a7e4a1aa787d18a7d99341cbabd9019a1fc38f0b9478d7da3d0` |
| Physical PDF page 66 render | `48525d78cd881349003ec6ee50d91d193e47b6eae0f59fb75d2c75347ae881ca` |

Frozen source: `/private/tmp/S48-f270-frozen-source`, snapshot base `bcb40b67`. The snapshot records full worker patch SHA-256 `94cc04fb61cdb2b24d1985addfe7c52187872249489d3aee3937e43f052573af`. I independently matched all 22 vendor source digests in its identity JSON to the immutable bytes. Among those same files, only packet/reader.rs differs in `/private/tmp/S48-f270-zero-resolution-source`. I inspected its single diagnostic hunk. The patch identity itself is carried from the retained snapshot, not a newly reconstructed git diff.

## Primary rule and independent geometry

Visually inspected the retained renders of T.800 printed pages 49 and 50, physical PDF pages 65 and 66. B-16 is piecewise: equal reduced endpoints give zero precincts on that axis. The next page explicitly distinguishes zero precinct count, which has no packets, from an existing empty precinct, whose packets must still appear. This supports the amendment's packet-presence rule and rejects inferring packet absence merely from missing sub-band coefficients.

The adjacent B-14 ceiling expressions were also checked in PDF text extraction. Independently applying them to each true tile-component axis `[65,66)` with two decompositions gives:

| Resolution | Divisor | Reduced interval | Default precinct consequence |
| --- | --- | --- | --- |
| 0 | 4 | `[17,17)` | Zero count, no packets |
| 1 | 2 | `[33,33)` | Zero count, no packets |
| 2 | 1 | `[65,66)` | One default precinct |

Thus the existing reader's unconditional packet-header consumption at the coarse resolutions can consume the real finest-resolution packet in the wrong context. Skipping before both the header read and its end-of-data check is necessary. The amendment correctly preserves LRCP ordering, component/layer semantics and the existing named refusal of unsupported multi-precinct domains.

Checked arithmetic is explicitly required. The diagnostic's raw `1usize << k` and endpoint addition are suitable only for its tiny retained fixtures. They are not an approved target-width-safe permanent implementation. The design does not permit unchecked shifts, endpoint overflow or a support-domain widening.

## Qualified fixture construction checked independently

For all three retained controls, parsed the original full constant codestream and the isolated codestream. The isolated SIZ fields are exactly `(Xsiz,Ysiz,XOsiz,YOsiz,XTsiz,YTsiz,XTOsiz,YTOsiz) = (66,66,65,65,64,64,65,65)`. Each has one tile-part, reindexed to Isot 0. The shared header differs only in four origin bytes. Each retained sole tile-part after its Isot field is byte-identical to the original final tile-part, including its packet body. SOT length traversal lands at the terminal EOC. This is an isolated real tile domain, not arbitrary packet-body surgery.

| Known stored value | Bytes | Isolated codestream SHA-256 |
| --- | --- | --- |
| 32769 | 132 | `9d9369b989c8676f60a88193bd4d8a1883fcc956efdb97bcbac27f9ceed808e5` |
| 40000 | 134 | `1e9a8031c8ecbbd3c7f81f76a323dce07174944a1c528d50532bef14f1d9408f` |
| 48064 | 133 | `d8cfab480a14a3b3ea9eae123666543e1b0ad13f5b0cbb3b9c13746ebecaa9ed` |

Parsed the retained PGX headers as big-endian, unsigned, 16-bit, 1 by 1, and checked their words and the independent little-endian expected files against the known constants. As an arithmetic cross-check, twice applying the odd single-sample inverse halving to HH values `4 * (stored - 32768)` restores the three known stored values. This cross-check is not a claim that this review independently decoded and inspected every coefficient in the packet body.

The full 65 by 65 constant images have their own observed encoder/reference edge discrepancies. Qualification here is limited to their isolated final one-pixel tiles whose domains, bodies and known samples were checked. It does not establish exact reconstruction for every other tile in those original images.

## Own independent execution

Repeated OpenJPEG decompression for all three isolated inputs. Each command exited 0 and each newly generated PGX contained exactly its known stored value. OpenJPEG binary SHA-256 was `29f46b837c299a9001d73ec07ec39f157d80c3fa482c3b91121189302ce0282a`. New references are under `/private/tmp/S48-F270-zero-review-opj/`. This supplements, rather than merely repeats in prose, the coordinator's retained decompression observations.

Created two isolated scratch harness manifests pointing respectively to the frozen and diagnostic codec sources. Their program bytes exactly match the retained qualified public-adapter probe SHA above. Each uses its own build target directory. Ran cargo offline with actual process exits, with no output pipeline:

| Own command | Exit | 71 by 71 sibling | Three qualified one-pixel controls |
| --- | --- | --- | --- |
| `cargo run --offline --quiet --manifest-path /private/tmp/S48-F270-zero-review-baseline/Cargo.toml` | 1 | Zero differences | One differing sample in each |
| `cargo run --offline --quiet --manifest-path /private/tmp/S48-F270-zero-review-diagnostic/Cargo.toml` | 0 | Zero differences | Zero differences in each |

Both builds emitted existing dead-code warnings. The baseline failure was semantic sample disagreement, not a compiler, tool or fixture failure. Both calls exercised the real public lossless adapter and the same supplied expected bytes. No tolerance, rounding policy or original fixture assertion changed.

## Control design and remaining implementation

The amendment correctly places supplemental geometry controls outside the fixed 42-case matrix and preserves that matrix's source pins and counts. Its required X-only and Y-only zero-domain controls challenge using an AND condition where either zero axis must suppress the packet. The required nondegenerate sibling guards against indiscriminately skipping resolutions. The required existing-empty discriminator is essential and remains a permanent GLM deliverable.

A concrete independent geometry candidate for that discriminator is an even-origin one-sample tile `[64,65)` on each axis with two decompositions. B-14 gives nonempty resolution domains `[16,17)`, `[32,33)` and `[64,65)`. B-15 gives empty high-axis bands `[16,16)` at decomposition 2 and `[32,32)` at decomposition 1. Thus the detail resolutions can have an existing precinct without contributing code-blocks. Their required packet headers must still be consumed. This is a hand-derived design candidate, not a newly encoded and qualified fixture claimed as passing in this review. The implementation must qualify the actual retained stream and demonstrate the wrong empty-band shortcut fails it.

The amendment also requires restoring unconditional header consumption to fail the real one-pixel adapter case and restored correct source to return GREEN. The present independent baseline-versus-diagnostic result qualifies the defect, but it is not a substitute for the final permanent mutation evidence against GLM's checked implementation.

The original varied 65 by 63 source assertion remains unqualified. The coordinator reports that diagnostic and OpenJPEG still differ from the encoder source at 63 samples and that the separate original program still exits 1. This review does not rerun or promote that source assertion, change its truth, or convert it into a tolerance. The exact qualified probe deliberately excludes it on both source variants, openly and consistently.

Checkpoint D1's coefficient-domain repair remains separate. This design review supplies no acceptance for that implementation, the complete matrix, marker damage catalogue, final provenance/pins, wasm32/release profile or benchmark observation. GLM must implement the permanent checked presence logic and required controls, after which fresh independent code review and the remaining story checks are still required. No feature completion or extra operator decision is implied.

Final plan hash was rechecked unchanged before report completion. Only isolated scratch harnesses/references and this canonical review were written. No author product, plan or index edit, staging, commit, delegation, browser, GPU or performance measurement occurred. No patient data, F-273 plan or prohibited source was accessed.
