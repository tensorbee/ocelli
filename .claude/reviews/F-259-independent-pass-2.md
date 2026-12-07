# F-259 documentation clearing re-review

Reviewed alternate staged tree cd17a8804fe7b960d4abc2d81f2a7e50fb483229 against frozen feature tree b7bc929f3c345285e9f4ada113000d94927e0358.

Result is 0 defects, 0 smells and 1 retained nitpick.

The alternate index matches the proposed tree and the active feature index
still matches b7bc929f. The tree difference is limited to CLAUDE.md and
15 Rust documentation-comment lines at their existing line numbers in
crates/ocelli-codec/src/jpegxl.rs. The executable Rust lines, provider pins,
wire code and fixture sources match. Git whitespace checking passed.

The comments now agree with the active registry. The two raster adapters
retain their existing path. The .111 adapter restores admitted original
Baseline JPEG bytes within the shared first-phase account and then
uses the Baseline decoder with a separate second phase. The 80 MiB
description covers the retained JPEG and Baseline workspace together.

Both existing tracker diagnostics still say “tracker pair” for the
five-component slot. This known nit is intentionally retained to preserve
the existing dependency, build and transport identities. It has no
observed effect on the typed Busy refusal.

This source-only clearing pass ran no build, browser or benchmark and
left the exact feature worktree untouched. The final release profile
and qualified paired AC8 timing still need their direct receipts.
