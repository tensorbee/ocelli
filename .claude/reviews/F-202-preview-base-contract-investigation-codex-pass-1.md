# Folder preview base contract investigation

The three reported failures are stale page-source assertions after F-241's video integration. No ordinary-image cine, identity-cache or series-auto-window regression was established by these failing assertions. This is a source-only attribution, not a replacement for executing repaired controls.

Examined immutable combined base e07b664052e5fb960880b30bb2861d7b34d966ed and F-202 slice1 tree9f57a3707e4e0f4f06727d14a0e249a7c718fab0. Both page.html and tests/preview.rs are byte-identical between those trees. This rules out a slice1 change to either side of these three page-contract comparisons. Identities are /private/tmp/F202-preview-and-F274-source-identities.json. GLM's recorded selection at /private/tmp/F202-GLM-slice1-final-test-preview.log has149 passed and3 failed, own101. No test or browser was run by this investigator.

## 1. play_uses_the_file_frame_time

Failing assertion: preview.rs:1221 pins the entire old fileInterval function. Current page.html:7519 first honors useSlider, then delegates video to videoInterval, then retains the ordinary same-file and positive Frame Time checks. This is the intended separation of stream PTS timing from DICOM Frame Time. The ordinary branch still checks sameFileNext before reading frameTimeMs. stepInterval still prefers fileInterval and otherwise uses the slider.

There is a second stale assertion later in the same test: its entire const offered assignment predates the video branch in syncCineLine. Repairing only the first failed literal is insufficient.

Proposed scoped changes, keeping the remaining current checks:

- Extract fileInterval with the existing function_body helper. Require these short branch fragments in that body: `if (useSlider) return null;`, `if (videoImage(from) || videoImage(to)) return videoInterval(from, to);`, `if (!sameFileNext(from, to)) return null;`, `if (!info || info.cine !== "frame-time") return null;`, `const ms = Number(info.frameTimeMs);` and `return Number.isFinite(ms) && ms > 0 ? ms : null;`. Check their positions in that order. This retains the source-level contract without forbidding a video dispatch before the ordinary branch.
- Keep the complete unchanged stepInterval and sameFileNext checks, as well as the vector/rate/unusable/unreadable/default-slider sentences and the anti-slider-only check. Scope the ordinary status sentences to cineText rather than searching unrelated page text.
- In function_body(page, "syncCineLine"), require the two offered branches together: `videoImage(image) ? videoInterval(image, next) !== null : Boolean(sameFileNext(image, next) && image.info && image.info.cine === "frame-time" && Number(image.info.frameTimeMs) > 0)`. Also retain `fpsInput.disabled = offered && !useSlider;` and the Use the slider control. This proves the ordinary eligibility condition remains connected to the actual offered control.
- Separately scope videoInterval's source identity checks and call to folderVideoInterval, and cineText's video branch. Do not reuse a video interval as evidence that the ordinary Frame Time branch still works. The existing actual-inline-page CPU controls in page-video.test.ts already separate stream adjacent-PTS timing from ordinary Frame Time/vector/rate/slider behavior. Their earlier results are separate evidence, not a run performed here.

The static test remains labelled a source contract. A meaningful repair check should remove the same-file guard, invert Frame Time/slider priority or force the ordinary offered branch false and confirm the corresponding scoped assertion fails. Those are proposed controls for root, not executions claimed here.

## 2. the_page_keys_pixels_by_file_and_probes_for_changes

Failing assertion: preview.rs:5473 expects the previous single-line visible condition. Current visibilitychange handler at page.html:1746 has a hidden branch that stops playback and retires video work, followed by an else branch that calls probeActive and reissues shown video views. For an ordinary image, resume still probes the active series. Focus and loadSeries/setActive probe paths, file-serial cache identity and changed-file rejection remain present.

Replace only the stale visibility substring condition with scoped branch checks. The current block_from helper captures this entire handler. Split its body on the unique `\n  } else {` delimiter after requiring `if (document.visibilityState === "hidden") {`. Require `probeActive();` in the resume half, not merely somewhere in the handler. Separately require stopPlay and releaseVideoCell in the hidden half and the conditional video showIndex call in the resume half. Reject a probe that exists only in the hidden half.

Keep every other assertion in this test: copy-before-reset-before-open, series-selection probe, viewport activation count/probe, focus probe, one-byte slice rather than whole-file read, cacheKey based on fileSerial rather than fileIdentity, and changedFiles refusal before reading filePosts. No broad deletion of the cache/probe contract is justified. Existing changed.mjs remains the runtime consumer proof.

## 3. the_page_draws_a_series_at_its_automatic_window

The first failing assertion is the page-wide ban on fullRange at preview.rs:9363. Its only current page occurrence is page.html:7615 in videoSourceText, where colour.fullRange selects the displayed stream range fact. It is not the removed monochrome full-range window mode. Deleting the legitimate video fact would damage the inspector contract.

Scope the old full-range-window rejection to the actual auto-window producers and UI functions: autoEligible, seriesHeader, seriesWindowWanted, ensureSeriesWindow, askSeriesWindow, autoWords, windowWord and windowRows. Reject the old labels/state there. Separately qualify videoSourceText's `colour.fullRange ? "full" : "limited"` and rangeSource display. This allows the video's defined colour range without reintroducing a monochrome full-range window choice.

Two additional stale literals would fail after that first repair:

- The main fetch now calls `fetchGrey(image, vp, { owner: vp, purpose: "render", ... })`, preserving the existing consumer while qualifying video ownership. In the pumpMain block, locate `const grey = await fetchGrey(image, vp,` and require its owner/purpose fragments. Preserve the ordering assertion that await ensureSeriesWindow precedes this fetch. Do not remove the first-paint wait check.
- showIndex's cache gate is now `const hit = videoImage(image) || seriesWindowWanted(vp, image) ? null : takeGrey(cacheKey(image, vp));`. Pin that small gate inside showIndex, rather than the old whole-page literal without the video exclusion. It retains ordinary series-window waiting and prevents video cache hits from bypassing native-want admission.

Preserve the tests for original reply text in askSeriesWindow and seriesHeader, id-only initial request, changed-file dash, bounded repost progress, thumbnail exclusion, series cache key, one job per series per open, reset of stored jobs/windows/refusals, Auto row and response-derived corner labels.

A further composition collision is already visible in stopped F-274: the old global ban on `Number(entry.` rejects fileWindowNumbers's validation of the numeric-copy source, although that helper returns the original entry.center/width text. Narrow the no-round-trip assertion to askSeriesWindow and seriesHeader, the two functions that store/send the series-window text. Keep both positive original-text assertions. Give F-274's numeric-copy helper its own exact-text-preservation assertion. This is not permission to convert series window text during storage or transport.

The existing linked-Reset assertion describes F-227's original per-target-default behavior. Do not silently weaken it as part of this F-241 base repair. F-274 deliberately changes that behavior and owns its replacement numeric-copy assertions and review. Its browser auto Reset case is separate from these stale base expectations.

## Conclusion and execution boundary

All three first failures and the additional stale literals have concrete replacements that preserve their original ordinary-image protections while qualifying video separately. This does not attribute any failure to the F-202 shared resolver implementation, approve all149 other tests' meaning, or certify the stopped F-274 work. Root should execute the three repaired selections and then the complete preview target on the final composed source.

This investigation used immutable source reads, log inspection and read-only object/hash comparisons only. No tracked edit, Cargo/test run, browser, security/CSP check, guard, encoding or measurement was performed. Root retains ownership of tests/preview.rs and all executions.
