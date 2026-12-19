# F-121 review, pass 2

**Reviewed**: staged `afc76668dc2dd1a7f260ca0cd9be559ac72a351f` over `c9a09778ebce384aaeed9a2e7cf87878714659f2`.
**Author / reviewer**: DeepSeek through OpenCode / Codex. The reviewer coordinated design and exercised the physical GPU and browser paths.
**Result**: 0 defects, 0 smells, 0 nitpicks

## Findings retested

D1 closed. Checked the registration reserve against level zero depth and
the device brick slot cap. Staging and rollback reuse the same RayScratch.
The length subtraction is necessary because reserve takes additional
elements relative to the length. The volume test checks capacity across
both levels. The Wasm lint failure from the earlier revision was fixed
by sharing the scratch and using the existing u32 step count.

D2 closed. The browser now reports actual coarse and fine brick counts
and distinguishes the successful reset from the later refused rebind.
The WebGL2 case bounds the slot count by the pinned backend limit and
exercises a visible source even when the brick grid is a single row.

## Evidence for AC1 through AC4

Linux Quadro P400, Chrome 159.0.8154.112, Node 24.23.0. Synthetic fixtures.
No tolerance changes. The independent renderer selection preceded the
Wasm scratch refactor. The renderer and shader stayed unchanged.

| Command | Selection | Exit / observation |
|---|---|---|
| bin/ocelli.sh test ocelli-render --test raycast --test ray_gradient -- --ignored --test-threads=1 | Native GPU | 0, 28 ray and 6 gradient cases, 18 ordinary cases filtered |
| bin/ocelli.sh gate wasm | Author rerun after lint fixes | 0, release builds and Wasm lints |
| node examples/folder-viewer/tests/browser/volume-ray.mjs | Equipped A, final release | 0, 16 coarse and 38 fine bricks under 46 slots, refused rebind retained image |
| Same command with OCELLI_F255_TIER=B | Equipped B, final release | 0, 10 coarse and 11 fine under 14 slots, peer and recovery checks passed |
| Same browser runs | Tier C | 0, refused 3D with the acquired display retained |

The first A attempt timed out setting the folder before any GPU row
was observed. A fresh attempt using TMPDIR=/tmp/opencode passed with
the original timeout. Both equipped runs exercised finer binding, capacity refusal, reset,
seams and a return from remote presentation. Full verification still
belongs to the staged tree with the review reports.
