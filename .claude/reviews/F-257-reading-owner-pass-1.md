# F-257 independent reading-cell composition review

Reviewed exact staged tree `bcf2aa863472fb7f710eb3e373360ed75dc88b5f`.
The index matched this tree when checked, and the viewer page blob was
`e0547cf196890cb7596d68a2cb605dea5dc560f2`. Read the implementation,
approved F-257 and F-260 acceptance, and the actual standing browser cases.
The isolated VM evidence loads the named tree's page functions and real
button handlers, with synthetic owners and fetches. No browser or GPU ran.

1. **Cross-study pixels and metadata.** The public MPR preset in
   `page.html:20027` passes Current's remote source to every cell in its
   layout, first leaving an independent Prior's MPR. `volumeEnterCell`
   prefers that supplied source at line 19004. The Prior stack owner stays
   in `remoteOwners` and supplies Headers and Checks at lines 15138 and
   15729. Prior can therefore show Current pixels with Prior metadata. The
   VM observed both the Prior teardown and Current UID given to Prior.
2. **Global Show local during a scoped pending Display.** The frozen
   `remoteSyncActions` near line 3150 makes Show local available wherever
   `remoteDisplayBusy` is true. The handler at line 5117 falls through
   to global release with one committed Current and a pending Prior focused,
   because Prior has no committed owner. The working-copy fix scopes that
   case correctly. A third, unowned active cell still shows the button and
   falls through to global release in the working-copy fix. The VM exercised
   all three paths against the corresponding handler.
3. **Late WADO after its own role closes.** `remoteReleaseCell` at line
   2665 retires the display attempt and committed worker, and leaves staged
   and fetching acquisitions. The asynchronous WADO path at line 2979
   can therefore publish a fresh staged receipt after this scoped release.
   The VM held one fetch through release and witnessed it restage. Tag both
   fetching and staged receipts with the target and retire only matching
   ownership. The public provider's global cancel from core line 663
   also aborts volume owners and cannot be used as the scoped close.
4. **Checks cache drops a still-live source on focus.** Lines 15728 to 15739
   retain one remote report on the active Checks target. A focus change
   calls `checksRemoteReleased` and a return creates a new target without
   the old report, despite unchanged owner, pair, generation and UID tuple.
   This defeats cached-return behavior under F-260 AC8. The VM observed
   exact A→B→A eviction. Preserve each bounded live owner's result and
   continue qualifying publication by the active target.
5. **Unpublished replacement waveform fault affects old Headers.** At
   line 4048 the candidate's viewport equality is enough to settle or clear
   the sheet for the different committed image owner in the same cell.
   The fault path below keeps that old committed source and canvas. Scope
   by request owner or allow the viewport-only fallback when the failed
   owner is also committed there.
6. **Hidden Current assignment can become unusable.** The stored Current
   at line 2966 takes precedence over active visible cell even after its
   old viewport was hidden and released by layout line 16798. The VM
   observed the Current target return null with an unowned visible cell.
   The binding can recover by re-expanding or globally resetting the layout.
   Define whether the closing transition reassigns or clears the now-hidden
   role slot and exercise a two-up to one-up public transition.

The prior three search fixes passed caller inspection. An unfiltered settled
hierarchy or its fallback remains usable after a global release, a failed
series or instance level installs a live Back to the original filtered
page, and reopening the panel preserves an in-flight query or reuses the
current filtered page and offset. Existing plane and reading-cell browser
acceptance uses per-cell MPR selection, so it does not exercise the cross-
role preset path. Browser-test claims remain those of their original runs.

The combined DICOMweb LLD lines 298 to 302 still describe a global one-pair
invariant and a permanently hidden remote Checks badge. Update that old
paragraph when the scoping and cache behavior settle.
