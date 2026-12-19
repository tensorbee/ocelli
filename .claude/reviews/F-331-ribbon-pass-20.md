# F-331 ribbon review, pass 20

**Reviewed**: `3d9ae58db4f9e10e1554f96b00f2106a4a79968e`
**Author / reviewer**: Codex ribbon implementer `/root/ribbon`, Codex sprint integrator and independent Codex reviewer `/root/pet_review`.
**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

AC1, AC2, AC3 and AC5. From either Compare popover, use a keyboard shortcut
for a tool in another tab. Close the sidebar from a tab and from a
control within its panel. Focus should move to a visible control.
Standing browser routines should reveal the owning panel through its
visible tab and retain the control's existing eligibility rules.

## Evidence

| Check | Source | Execution | Observation |
|-------|--------|-----------|-------------|
| Focus repair and README pointer | `1814de3628c079ace03079a58b43aa1f5450b14e` | Independent pass 2 | Previous two defects resolved |
| Design and feature-availability docs | Staged pass 3 tree | Independent pass 3 | Documented tab routing matches commands and helpers |
| Shared Images control observer | Staged pass 5 tree | Independent pass 5 | Real tab selection keeps origin, control uniqueness, visibility, enabled and result checks |
| Prose, diff and test syntax | Staged source and browser driver | Independent passes 2 and 3 | Checks passed |

## Verified clean

The focus regression uses visible controls and asserts both the current
focus and popover expansion state. The README directs readers to the
Segmentation sidebar. The tab switch reveals the original control and
keeps the existing command's mode rules. Pass 4 found that the standing
rotation receipt observed its tool before entering Image. The shared
observer now opens the tool's tab by clicking its visible button.

The DICOMweb source opens in the left Series column. The Priors case
checks both remote canvases at their physical centers and retains its
separate composed pixel checks. The history case checks the narrow
remote canvas and actual keyboard focus. The preferences case exercises
focus transfer triggered by another tab without writing from the listener.
Targeted release-viewer runs passed for Priors, Preferences and history.

Pass 9 found that the histogram receipt captured a hidden graph after
the Rectangle control entered Annotations. Real View tab clicks after
drawing and deletion preserve the ROI and expose the graph. The direct
histogram case passed all six graph observations and the selected ROI
returned the required 36 samples.

The final routing repair affected four browser test actions in waveform,
remote display, MPR and segmentation history. The real tabs and controls
are clicked before the existing outcome checks. The checks still cover
refusal text, held rendering state, physical pixels and the segmentation
history response. No viewer product source changed in this repair.

The later MPR case calculates the exact coronal bitmap dimensions from
its fixed physical fixture and the measured parent cell. This preserves
the held oblique band's pixel assertions and the released resize and
refit check across the ribbon's viewport-height change.

The final test-only delta declares the browser context globals used by
the ribbon test and replaces fixed-popup positioning mocks with real
Source, release, and viewport relayout checks. All 216 targeted
remote-page tests and targeted ESLint passed. The left dock still has
real canvas hit-test coverage in the equipped browser suite.

## Limitations and handoff

This was a source and documentation review. The sprint integrator owns
the browser evidence and integrated comparison.
