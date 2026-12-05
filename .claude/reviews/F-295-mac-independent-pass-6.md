# F-295 independent Mac attribution review, pass 6

**Reviewed**: staged tree `969bcbcfccae9edf90fb7e2d758f0184fcaec93b`,
limited to the Mac observation in `docs/lld/benchmarks.md`. Its path-scoped
binary patch SHA-256 is
`5578562ed3fc843c0451932a0069e68f0534cdf737057e330400050b78ca8f5e`.
The receipt's measured tree `08bdcf6310fa6501083f9b97982dd6fef32eab7b`
differs from the reviewed staged tree only in the benchmark documentation.
The measured receipt SHA-256 is
`2d30360ac9387bfb77cfb2d1198bbb0cf661487cf626295465749355faf45c46`.
**Author / reviewer**: root integrator / independent `/root/mac294_review`.
The reviewer authored none of F-295.
**Result**: 0 defects, 0 smells, 0 nitpicks in the bounded attribution pass.

## Observations and numerical controls

Recomputed each median from the six raw sessions with Python
`statistics.median`. All twelve reported decimal GB values match the
three samples per viewer. The paired pixel precheck reported maximum pixel
delta zero. Browser version, renderer, generated CT count, browser-side
environment and terminal
physical marker match all six sessions. The scroll loop dispatched 150
keys each time and its transition lists show 148 to 149 changes for
Ocelli and 60 to 75 for the reference. The final settled frame is 150
at window center40 and48 for both viewers. Different redraw delivery is
now recorded beside the matched inputs and physical endpoint.

The release-phase intervals each contain one qualifying complete collection.
Native PIDs contributed 300.942272, 301.827008 and 299.975616 MB in those
three samples. The native free list reported 26.214400, 25.690112 and
25.165824 MB. These round to the documented ranges. Both products' named
study counters cleared, while the process observations stayed close to the
window sequence values. That comparison is conditioned on the immediate
window after release and does not settle idle attribution.

Verified the recorded host, reference versions, load averages and available
memory. Load and free memory were captured after pixel precheck and before
the paired sessions, and the text names the concurrently active build work.
The default cache capacities and parallel decoder counts are distinguished
from measured footprint. The cache owner counters agree with the observed
bytes, cache entries and physical measurements, and the text keeps them
separate from process totals.

## Ownership trace

- `readFolder` holds original File references and uses `countedFilePost`
  during selection admission. `/held` exposes posted files in the native
  LRU and separately reports decoded frames. The first-paint 507 to 509
  files support prioritizing their lifetime. This evidence does not
  estimate the browser's encoded heap bytes.
- `cacheKey` includes the File identity, frame, window, invert, mask and
  display extent. The page's 188 to 190 grey entries support measuring
  the settled variants and their reuse before an eviction change.
- `MemoryCensus.free` counts decoded sample bytes on the return list,
  while `releaseSyntheticMemory` checks held files, frames and in-flight
  bytes and page cache release. The reference's file manager, image cache
  and data set cache are independently cleared by its release path.
  Free-list bytes describe one source-level owner and cannot explain the
  whole native PID sample or retained browser footprint.

## Corrections confirmed

The staged prose now labels dispatched key presses and presentation
changes distinctly, names default policies and qualifies the release
observation at one sample per session. The proposed grey-cache work is
framed as a measurement of existing entries. It does not claim a product
change or an observed saving.

## Limitations

This was a read-only numerical and attribution review. No browser was
launched, no benchmark was rerun and no feature-profile verification is
claimed here.
