# F-280 independent review, pass 3

Reviewer: Claude (independent, read-only). Subject: F-280 slice 10, tree
`00069504` over pass 2's `f9595009`. Authority: `.claude/plans/F-280-design.md`,
byte-identical on both trees. GLM's slice 10 handoff and the coordinator's
`results10.txt` were read as evidence of what ran, not as authority. Line
numbers are on `00069504`.

Method. Pass 2 was read whole. The whole diff between the two trees was read
hunk by hunk. Every site in page.html that resizes a tile canvas, writes
`paintedKey` or `paintedImage`, or hides or rebuilds the tile DOM was listed.
Both new or rewritten controls were walked against the old source and against
the mutation each names. GLM's amendment text was read against the plan rows
it amends.

## Defects

None.

## Smells

### S1. Pass 2 S4 is only partly repaired, and the handoff says otherwise

The handoff's S4 row says AC6's aborted half in window.mjs replaced its 800 ms
and 400 ms sleeps with Node-side waits on the refusal counter. window.mjs did
not move there. `window.mjs:1633` (800 ms) and `1639` (400 ms) still stand
between the source's commits and the `unroute`, exactly as on `f9595009`. The
diff for window.mjs carries only the kind fault control, its reader, its wiring
and the AC13 comment.

The window-link.mjs D9 case (`window-link.mjs:1595` to `1599`) replaced its
400 ms with a wait on `currentImage(viewports[0]).file.name === "WL-R1.dcm"`.
That fact is true synchronously after the ArrowDown, so the wait gates nothing.
What the release needs is the hold having caught the reset trial, which the
case asserts afterwards as `heldCount >= 1`. A late trial request now makes the
case flaky red, not vacuously green, so no pixel claim is weakened.

Correct content: AC6's aborted half waits Node-side until `refused` reaches 1
after the first commit and 2 after the second, which is what the handoff
describes. The D9 case waits Node-side until the journal holds at least one
entry since `mark`, the AC11 shape, and keeps the WL-R1 wait as the move's
precondition.

### S2. GLM's S3 amendment text is accurate as far as it goes, and owes four additions

Items 1 to 4 are accurate against the tree. `trialAbort` is in `chooseWindow`
at `page.html:8094` and nothing aborts it. The AC15 comment at `6984` to `7006`
names OQ4 option (a) and slice 8 and lists the three reset sites. Item 3's
three decisions are what slices 6 and 9 and pass 1 S6 did. Item 4 matches
`publishVideoGrid`'s `current()`. Before the coordinator writes it:

- Item 1 names "AC13 and AC7, and D8's old-source claims". The plan states
  the GREEN-on-old claim in five places, and each needs the RED-on-old
  wording: D8 at line 92, the AC7 row (360), the AC13 row twice (366, the
  behaviour cell and the RED cell), and the sentence "AC4, AC7 and AC3's
  colour arm are GREEN on both sources" at line 377, which must drop AC7.
- AC15's row gains the D1 control, `observeKindTilesAcrossFault` with
  `kindTilesAcrossFaultProblems` in window.mjs, as its red-capable fault arm.
- The remote W/L drag arm (`page.html:3467`) now calls `remoteChooseWindow`
  directly, because `chooseWindow` is async. Plan Approach item 11 (259) and
  the routing row at 289 say the remote choice "enters `chooseWindow`". The
  call is behaviour-equivalent: `chooseWindow`'s only work before its remote
  return is the waveform refusal, and `remoteChooseWindow`'s own owner check
  (`8156`) refuses any viewport the remote owner does not hold. Record it.
- Item 4's "because none could be verified in the slice that found the
  residual" misnames the finder, which was review pass 2. Write "no control
  exercises the single-view arm".

The handoff's S4 row is not part of the amendment and must not be recorded as
done (S1).

## Nits

- N1. `auto.mjs:1699` keeps a 400 ms sleep before `beforeCounts`, which no
  problem reads. Delete both, or assert `beforeCounts` is empty.
- N2. AC11 reads `heldCounts` on the rAF poll after `frameWindows` is set, and
  an unguarded repaint would put its first tile only after its `/preview`
  reply. The leg that reliably goes red under the mutation is the cumulative
  `settledCounts`, because the probe never resets. One comment line saying so
  keeps a later reader from moving the settled read.

## The five checks

1. **D1. Repaired, red-capable.** `showFault` clears `node.paintedKey` and
   `node.paintedImage` before the 1 by 1 resize (`7675` to `7678`). The AC15
   comment is now true. A sweep finds exactly three tile-canvas resets: the
   undrawable branch (`7020` to `7023`), the catch (`7093` to `7096`) and
   `showFault`. Each now clears both fields. The tile canvases are static
   markup (`884` to `887`), so no rebuild path exists. `resetViewports`,
   `showIndex`'s undrawable branch, `setTileMode` and `dropCache` hide or
   abort without touching canvas pixels, so the key still names the drawn
   state there. `paintGrey` resizes only on its way to a paint that sets the
   key. The `!context` branch neither draws nor resets. The control walks
   images 0 and 2 painted, ArrowDown to the RGB-Spp1 slice (`showIndex` at
   `5940` calls `showFault` directly, with no tile paint in between, and
   `gridAllowed` keeps tile mode), and ArrowUp. On the old `showFault`, tiles
   1 and 3 keep their keys, `paintTiles` skips both, the width wait times
   out, and the control throws naming the widths. The golds recompute:
   ((40 - 39.5) / 399 + 0.5) x 255 = 127.82, grey 128, and HU -800 clamps to
   0. Clearing `paintedImage` also stops a faulted video tile being retained
   over a blank canvas, which is right.
2. **D2. Repaired, red-capable.** ArrowDown twice reaches `images[2]`, frame 1,
   and the wait requires `image.frame === 1`. `/inspect` is posted only by
   `postInspect` (`8232`), and frame 0 never asks (`8193`), so
   `heldInspects >= 1` can only be frame 1's ask. The problems function also
   refuses zero. The release waits on `images[2].frameWindows != null`.
   GLM's `!= null` is right: the field is never initialised, so `!== null`
   would pass at once. Zero paints are asserted while held and one per
   painted tile after, with tile 2 at `file0/` naming `F1ONLY`. With the
   `seriesWindowWanted` term at `8226` deleted, the list's landing calls
   `paintTiles` while the pooled window is wanted. The plain tiles paint at
   their per-image keys and then again at the pooled key, so their settled
   count is 2 even if the held read races (N2). The tile-2-twice clause is
   gone.
3. **S1 to S5 and N1 to N5.**
   - S1: repaired. The early return is live because `remoteChooseWindow`
     returns synchronously. See S2 for the plan record.
   - S2: repaired in `window.mjs:1782` to `1789` and
     `preferences.mjs:1335` to `1340`. Both name the pump signal's abort.
     The plan text is owed through S3.
   - S3: owed to the coordinator, see S2 above.
   - S4: AC11 repaired. AC15's settle stays as allowed. AC6 not repaired and
     D9 waits on the wrong fact, see S1 above.
   - S5: no control was added. The departure is declared only in the
     amendment text, which pass 2 allowed. It lands when the coordinator
     writes item 4.
   - N1 to N5: repaired as written. N4 reads the epoch captured before
     Reset. The viewport.md addition is accurate.
4. **The S3 text.** Accurate in what it says, and incomplete in the four
   places S2 lists. Complete once those land.
5. **Nothing else moved.** `git diff --stat` lists eight files, all of them
   pass 2's sites or the plan's write set plus `bin/ocelli.sh`'s
   description. The page diff is exactly the S1, N1, N2 and D1 hunks. The
   auto.mjs diff is AC11 and its log line only. No Rust file and no pin
   moved. The coordinator's single changed.mjs miss on its 1000 ms bound came
   right after a release build and passed twice in isolation. changed.mjs did
   not move, and the page's only new work on a fault is a repaint that was
   owed anyway, so a cold-start timing miss is the likelier reading. The
   sprint gate run will settle it.

## Readiness

`00069504` is ready to compose onto the sprint composition once the
coordinator writes the S3 amendment with S2's four additions into the plan.
No defect remains and the page's behaviour is right on every path checked.
The two test-timing smells (S1) and the nits can be repaired on the
composition, but the review loop's zero-smell bar is not met until they are.

0D/2S/2N
