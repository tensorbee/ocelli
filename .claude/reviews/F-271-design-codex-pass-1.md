# F-271 design review, Codex pass 1

**Reviewed**: coordinator's recovered round 4 repair, SHA-256
`aa435fea5313ac6c49ca239b29b6884b664eb4029b338af5f3def05d4a0309c8`.
Product HEAD is `0f6e455843abd6e35ed82b0da1fd1242adba009a`.
**Author / reviewer**: GLM authored the earlier draft, coordinator repaired it,
this separate Codex agent independently reviewed it.
**Result**: 3 defects, 0 smells, 1 nitpick. Keep draft pending repair.

## Acceptance challenged

The counted units were independently recounted with Adobe red's red excluded
from voting. Threshold proximity was checked numerically instead of accepting
the rounded prose. The feature-off API was followed through its proposed
shared parser and the actual normal-dependency path into the product module.

## Evidence

| Command / source | Executed now / prior | Exit and observation |
|------------------|----------------------|----------------------|
| `shasum -a 256` of plan | Executed now | 0, hash above |
| Read recovered brief and all changed clauses plus conflicting earlier clauses | Executed now | 0, missed replacements below |
| Read prior f271_round3.py helpers, then independently iterate candidate products and corrected voting rule in memory | Executed now | 0, 25 discriminating, shipped 20, derived 1, ties 0, reported 4 per depth |
| Python threshold percentage | Executed now | 0, device blue red at 4.8548e-5 is 2.904 percent below 5e-5 |
| Read ocelli-wasm and ocelli-cache manifests | Executed now | 0, direct pixel edge at wasm line 102 is dev-only, cache normal dependency carries pixel types |
| Read bin/ocelli.sh gate table and test arm | Executed now | 0, test is an existing CPU-only floor gate that can own the new feature-on checks |

The recount used the previous design's retained pure-f32-emulation helpers
and independently selected its units and corrected nonvote. It is not a run
of the future Rust instrument or a new Little CMS comparison. No transicc,
wasm build, cargo test, benchmark or product mutation was executed now.
The measured Bradford residual, profile byte sizes, tool digest and original
comparison figures remain named prior observations.

## Defects

### D1, proposed API comment still sends parse into the feature-gated method

**Where**: Scope's Rust doc comment around lines 927 to 932.

The comment says parse delegates here with PCS_TO_SRGB, referring to the
featured parse_with_pcs_to_srgb method. The paragraph immediately below
correctly says both methods call private parse_with_matrix. With the feature
off, parse cannot delegate to a method that is compiled out. N4 explicitly
required changing this claim in both the public description and the shared
body design.

Replace the stale doc comment with the actual two callers of the private
body. Keep the feature-on equality test and feature-off rustdoc absence
control, both of which now have meaningful observations in the plan.

### D2, S5 still cites a dev-dependency as proof of the product dependency

**Where**: S5 feature paragraph around lines 804 to 808.

It cites ocelli-wasm/Cargo.toml:102 as the product's dependency on ocelli-pixel.
That entry is under dev-dependencies. The later LLD paragraph supplies the
correct normal edge through ocelli-cache, but it does not correct this
specific false source claim. Replace S5's citation and name the actual normal
path, wasm to cache to pixel, whose default feature configuration keeps the
instrument off. The no-default-feature product claim then has actual graph
evidence rather than a test-only manifest edge.

### D3, remaining threshold prose contradicts the corrected sensitivity rule

**Where**: D4 proximity paragraph around lines 701 to 707 and OQ2 around
1244 to 1245, with the older round 2 introduction around 626.

The new convention and adopting band are stated correctly. The proximity
paragraph nevertheless still says both first units are within 2.8 percent
of the threshold. Device blue's red, 4.8548e-5, is 2.904 percent below it,
the exact N1 correction requested by the brief. Use the stated 2.9 percent
rounded figure rather than the false common bound.

OQ2 still predicts keep under every reading and omits the new requested
25/21/20/1/0/4 linear summary. That broad prediction now conflicts with the
explicit threshold band that adopts on Adobe red's green alone. Qualify keep
by the chosen 5e-5 convention, include the corrected counted units in OQ2,
and qualify the same broad historical introduction if it remains as an
active assertion. No operator choice is needed and no threshold is to be
changed to obtain adoption.

## Nitpicks

N1, the shared-parser paragraph still calls the supplied PCS matrix four by
three. Its concrete signature has three rows of three f32 values, and the brief requested three
by three. Correct that remaining shape typo.

## Recovered brief disposition

D1's Adobe red/red exclusion and revised counts are correct in D4 and AC6,
with OQ2's missing summary in D3 above. D2's constructed-vote #[test], its
four required outcomes and exact example-test invocation are present in AC6.
S1's selected convention and threshold band are present, with stale broad
claims noted above. S2 names the existing floor test arm, feature-on clippy,
feature-on tests and the example decision test, with bin/ocelli.sh explicitly
added to the write set. S3 supplies a feature-off cargo doc HTML absence
check. S4 limits the LLD keep conclusion to profiles carrying the printed
colourants and disclaims primaries-derived colourants such as tool *sRGB.

N1 has three named units and correct raw figures, but its percentage bound
remains wrong. N2 gives generator sizes 560/560/612/556 and AC3's 556 to 612
range. N3's normal dependency appears in LLD but S5 is still wrong. N4's
private-body delegation appears in prose but the Rust doc comment is still
wrong. N5 remains as the shape typo above. N6 correctly distinguishes six
row-triple flags from eight per-channel flags. N7 gives the measured Bradford
residual below 1e-15 and separates it from the 1e-14 guard tolerance.

## Verified clean

The corrected linear recount is 25 discriminating units per depth, of which
21 vote. Shipped wins 20, derived wins one, there are zero ties and four
reported units. Adobe red's red has no candidate-independent preclip answer
and is correctly excluded. This keeps the verdict under the selected rule.
The feature-on example decision test is now mechanically reachable, and the
no-feature public API has a negative observation beyond compilation alone.
The candidate path remains one parser/product implementation rather than an
instrument-local arithmetic copy. The LLD evidence scope no longer claims a
general verdict for colourants the instrument did not independently judge.

## Limitations and handoff

No patient data, Little CMS source or F-273 plan was opened or searched. No
product/plan edits, staging or commits were performed. Correct the remaining
source and API assertions and threshold summary in place, then review that
repair independently. The underlying design direction is settled. Actual
instrument execution and every implementation acceptance row remain open.
