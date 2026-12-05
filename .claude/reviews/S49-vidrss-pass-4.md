# S49 video RSS collector review, pass 4

**Reviewed** Parser blob 5993d1726d0d982361813f24ee800b99f850e880 and test blob da127bd22c6962c61d0716edee7c6fdddda63673 over 2effdc9d.

**Result** The guard incompatibility from passes 2 and 3 is closed. No defects or code smells remain from the independent Codex review.

An inventory without a qualified browser root again requires a positive RSS row for every process and returns a Map. With the CDP browser root, both the browser and native viewer must have positive readings. Exited browser children may have zero RSS or be absent. Malformed, foreign and repeated rows still fail.

All 171 focused tests passed on the proposed union. Three targeted mutations each made their new check fail, covering the strict omission rule, the browser root and the native viewer. All six existing video RSS guard probes drove their mutations red for the expected reason and both healthy controls passed. A live Chrome churn control recorded 145 usable RSS samples, including reads with 33 zero rows and six omitted rows in total. Both owning processes had positive RSS in every usable sample.

GLM-5.3-Flash-EXL3 independently verified the staged parser contract and both production callers in a read-only review. It found no defects and raised four maintainability findings. The coordinator dispositions follow.

1. The generic error intentionally strips subprocess arguments and stderr from acquisition output. The suggested raw console logging would expose the same data through the acquisition logs. The existing refusal behavior is retained.
2. The existing runner's sampler cleanup can replace an earlier page error when both fail. Both faults already refuse publication. This is an existing runner diagnostic issue outside the parser repair and should be evaluated with the real run if it occurs.
3. Both callers get the root from the same Chromium CDP target that supplies the inventory. A disagreement would already refuse through row validation or the positive root check. The review found no path that accepts a reading without the qualified browser root.
4. The guard catalogue describes the unqualified parser exercised by that probe. The rooted contract and its required owner readings are pinned by the matching parser and collector tests. The existing guard definitions and probes are unchanged.

GLM's four minor notes concern existing root validation placement, injected wait behavior, the target cadence and test titles. The actual sample timestamps remain available alongside the nominal cadence.
