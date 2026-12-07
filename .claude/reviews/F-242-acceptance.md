# F-242 author acceptance declaration

The accepted benchmark operands are the two workloads in the approved
F-242 plan. AC16 and AC18 are recorded for both workloads in all three run
receipts. For AC17, use run 2's ordered SD result and run 1's ordered HD
observation. Both used the same source tree, release artifacts and fixtures.
Run 3 independently repeated the SD result. HD has no minimum rate.

The measured staged tree is `1bdf2e606e11d4ffb4fb7acb3f1728bb4ade2d40`,
based on commit `783a1424188b673a25bcdddecaa15b266c2bec18` and tree
`a8d481650eb5bfc55e78a9e7c2ea6fbb4d95b881`. Intermediate tree
`43a3fd64fbfba81aed3763feae8df1268dc44c3b` records the approved mounted
first-Play dwell change. The final measured tree adds the approved exact
converted draw and its tests. The earlier cosine cache trial was archived
and the measured decoder uses the original IDCT.

## Physical playback and reference

The Apple M4 Max has 16 logical CPUs and 48 GiB RAM, with Darwin 27.0.0,
Node 24.13.0 and Chrome 158.0.8127.108. All three commands exited 0 and
verified unchanged source and artifacts on return. Each workload contains
300 progressive pictures and a closed 30-picture GOP. SD is 720 by 576
at 25 fps and HD is 1920 by 1080 at 30 fps. Each library run verified all
300 shuffled frame identities for each clip before a fresh ten-second
physical observation.

| Run | Workload | Physical changes | Observed fps | Cine identity misses | Late increments |
|----:|----------|-----------------:|-------------:|---------------------:|----------------:|
| 1 | SD | 249 | 24.9 | 0 | 249 |
| 1 | HD | 196 | 19.6 | 0 | 197 |
| 2 | SD | 250 | 25.0 | 0 | 250 |
| 2 | HD | 197 | 19.7 | 1 | 198 |
| 3 | SD | 250 | 25.0 | 0 | 250 |
| 3 | HD | 197 | 19.7 | 1 | 198 |

Run 1's SD result missed the 25 fps floor. Host counters during that
attempt showed 54,891 swap-ins, 50,823 swap-outs and 19,466
decompressions, with the pageout counter unchanged. Memory pressure was
1 at entry and exit for all three runs. Run 2's HD observer expected
frame 58 and saw frame 59. Run 3 expected frame 196 and saw frame 197.
The raw HD rates from those runs remain recorded with their ordering
refusals. The accepted HD observation comes from run 1.

In every run, the pinned Cornerstone3D 5.8.2 viewport returned media
error 4, readyState 0 and zero publications for each original MPEG-2
clip. Its H.264 positive control displayed frame identity 0 through the
same file input.

## Native release measurements

All six native decodes met their respective rate floors and verified all
300 frame identities. Each workload measured 50 seeded exact seeks with
zero identity misses. Owned process RSS was sampled every 20 ms.

| Run | Workload | Decoded fps | Seek median, ms | Seek p95, ms | RSS samples | Peak bytes |
|----:|----------|------------:|----------------:|-------------:|------------:|-----------:|
| 1 | SD | 310.770 | 22.498 | 39.110 | 111 | 9,584,640 |
| 1 | HD | 62.185 | 115.262 | 196.385 | 555 | 31,457,280 |
| 2 | SD | 307.671 | 22.886 | 38.747 | 111 | 9,584,640 |
| 2 | HD | 61.825 | 114.463 | 191.688 | 553 | 31,457,280 |
| 3 | SD | 311.030 | 22.842 | 39.409 | 110 | 11,141,120 |
| 3 | HD | 62.345 | 113.777 | 195.888 | 551 | 31,473,664 |

## Receipt and artifact identities

The worker scratch directories are `f242-mac-direct-grid-formal-1`,
`f242-mac-direct-grid-formal-2` and `f242-mac-direct-grid-formal-3`. Their
pre- and post-run SHA-256 manifests match. Each records the native binary,
package locks, both video WASM modules and glue, library shell and worker,
and both stream, Part 10 and gold fixtures.

| Run | Run receipt SHA-256 | Comparison SHA-256 |
|----:|---------------------|--------------------|
| 1 | `009e1221919990eff365d34cbf2c816ec386d583d006fbb6ebf049f20465d23b` | `fc3e0c440b74e2330a7acc937bc9efd264bf04b1d63b602f930b6c794f8e01f0` |
| 2 | `1565109647dd81d1d8fb9543083d12c1ef06982b5ab69cb88daf5e10840da56e` | `f2647233e7a8df56885dea9edca42baf349516fbf97edc9319034964cd89801b` |
| 3 | `6d628b5fda8d975b72d14da9568394a35dfd8f29b35f8ade168cb5bf7366b16b` | `7cab7ca025a855000843c3e7a509089b28ba4005f00d364779d40bdaf1f7adea` |

| Release artifact | SHA-256 |
|------------------|---------|
| Native decoder benchmark | `6541639728fbd69db1e2dcc39ddf8eab7157df7204677708309722c8f1e58a64` |
| Built library video shell | `acdc495e28f196ddf3a008cd3241fa2c85c83ca4356d700424a99094b1d79ef9` |
| Built library video worker | `f31b3cae39699c06d53bc87ba21b5cf244d14880e7b7d66abf0a914612a62422` |
| Plain video WASM | `e39b2f4cb2e4a64ea2f7afd7e1d7b5c721c4872bbe9f60569c9135082f67df94` |
| MPEG-2 WASM | `7926ca0ee0620ad935cb527aa9c2955d049d77280c6bad59a9a5900395258587` |

## Supporting controls

The renderer and viewport run passed 412 Rust tests and records 158
ignored cases. All 94 checks in the actual built Chrome library run
passed. The release size gates passed at 3,104,766 bytes for plain
video and 3,196,721 for MPEG-2, each under its existing ceiling.

The separate paired SD stage diagnostic matched all 300 full RGBA
hashes at 1,658,880 bytes per frame. Median raster fell from 7.7 to
1.7 ms and p95 from 8.2 to 2.0 ms. Both instrumented lanes observed 249
ordered changes. The pair receipt SHA-256 is
`15a286bfa2bd3b6dafea62dc97505f8435eb29331d0521750f8e67f3502f2757`.

The Mac Folder-video invocation painted 60 identities for each of eight
inputs and checked three MONOCHROME2 pictures. It then exited 1 at the
assertion for a portable cache miss and upload. The Mac source used the
native delivery route. The failed invocation remains part of the record.
F-241's browser-library Main 10 carry remains separate and open.
