F-252 LLD pass 1: 1 defects, 3 smells, 1 nitpicks.

Commit reviewed: 216b45a3 "F-252, the LLD updates its plan lists, prepared for completion".
Files: docs/lld/feature-availability.md, docs/lld/public-api.md, docs/lld/viewport.md, docs/lld/volumes.md.

Checks run on the worktree: `bin/ocelli.sh gate docs` ALL GREEN, `python3 scripts/prose_check.py` clean over 2211 files. The worktree had another run's edits in progress, so both ran over that tree, not the commit alone. No em-dash and no prose semicolon in the added lines.

## Verified

- Every name the diff writes exists with the stated meaning: `point_on_plane`, `locate_on_plane`, `nearest_slice_to_point` and the private `signed_plane_distance` in `crates/ocelli-viewport/src/link.rs`. `PlaneLocation`, `Follow`, `FollowRefusal`, `HeldPlane::follow`, `HeldPlane::offset_from_plane`, `nearest_index`, `round_half_up_nonneg`, `within_display_threshold`, `page_from_index`, `index_from_page`, `page_inside`, `DISPLAY_THRESHOLD_MM` 5.0, `DEAD_ZONE_MM` 0.5 and `PAGE_PIXEL_CENTRE` 0.5 in `crates/ocelli-volume/src/sync.rs`. `ObliquePlane::locate`, `named_hold` and `voxel_nearest` in `ortho.rs`. `volume_cursor_cell` and `volume_cursor_point` in `crates/ocelli-wasm/src/volume.rs`. The re-exports in `link.rs` match the viewport.md list exactly.
- The refusals match the code: zero spacing and non-finite answers for `point_on_plane` and `locate_on_plane`, the empty or all-non-finite stack for `nearest_slice_to_point`, the `None` cases of `ObliquePlane::locate`, `PlaneOutOfRange` for `named_hold` including a zero dimension through `in_range`, and `Edge` and `Unavailable` in `nearest_index`.
- The follow rule's order (offset, dead zone, rounding), the edge behaviour of `nearest_index`, the shared rounding step with `voxel_nearest`, the highest-index tie and the `None` skip all match.
- `cursor.rs` calls exactly the functions viewport.md names, and uses the thirteen-field plane token.
- The `volume-worker.js` contract comment's `cursor` kind (lines 35 to 39 and 117 to 130) matches `MESSAGE_KEYS.cursor`, `CURSOR_SOURCE_KEYS`, `CURSOR_TARGET_KEYS`, `validateCursorSource` and `runCursor`'s two reply shapes. It landed in an earlier slice commit, so this commit correctly leaves it alone.
- The feature-availability F-252 row and F-IDs entry landed in c0f08638. This commit only bumps the date, which is consistent.
- F-IDs lines and Last updated dates are bumped on all four files. No history section was appended. Placement matches the plan: viewport.md under "Linked viewports", volumes.md under "Oblique planes", "Named planes", "One patient point on a held plane" and the types table, and public-api.md after the F-088 paragraph. Nothing outside the plan's list was changed.

## Defects

D1. docs/lld/viewport.md, the paragraph that begins "The folder viewer's `POST /link` and `POST /cursor`", says that the page "places the `/cursor` route's returned point through the same half-pixel convention, `ImagePoint::from_index` over the re-exported `PAGE_PIXEL_CENTRE` rule". That is not true. `ImagePoint::from_index` is Rust, in `examples/folder-viewer/src/value.rs`, and `cursor.rs:189` calls it inside the route. The route returns page coordinates, and page.html (the F-252 comment at about line 17034) only places them through `imageToClient` and does no half-pixel shift. Suggested fix: the route converts its answer to page coordinates with `ImagePoint::from_index` over the re-exported `PAGE_PIXEL_CENTRE` rule, and the page places that point without shifting it.

## Smells

S1. docs/lld/README.md was not updated. Its own header says the F-IDs column is edited "in the same hand" as each file's header line. The rows for viewport.md, volumes.md, public-api.md and feature-availability.md do not name F-252. viewport.md's and volumes.md's Area cells also do not mention the linked cursor or the follow rule, although "the index of one patient point on a held plane" does. Those rows had already drifted before this commit, for example F-203 and F-284 are missing, but F-252's entries are this commit's to add.

S2. docs/lld/viewport.md "Linked viewports" still opens with "`link` holds the geometry of linked scroll and reference lines". The section now also documents the cursor's projection, inverse projection and nearest-slice scan. The code's own module doc says "the stack cursor a patient point drives". This stale opening was not replaced.

S3. docs/lld/public-api.md, the F-252 paragraph, says "The behaviour is cornerstone3D 5.8.2's `ReferenceCursors`" without qualification. viewport.md says in the same commit that `nearest_slice_to_point` is deliberately the scan, not cornerstone's `getClosestStackImageIndexForPoint` walk. The plan also records the full-span lines in place of the four-arm cursor. Name the departures or point to them, so the parity claim stays measured (D14).

## Nitpicks

N1. Neither viewport.md nor volumes.md says that `within_display_threshold` is strict (`abs < 5.0`, sync.rs:46). Today a reader cannot tell from the LLD that a point exactly 5 mm from the plane is hidden.
