# F-320 review, pass 1

**Reviewed**: Worker HEAD `24db7d930578e0cfb9934de7d89433eb820a797c` with
the three working blobs below.
**Author / reviewer**: Codex worker `/root/design_320` and independent
Codex reviewer `/root/design_321`.
**Result**: 0 defects, 0 smells, 0 nitpicks.

| Working path | Git blob |
|--------------|----------|
| `packages/core/src/video.ts` | `2c9e6450e13412128b3fdb87f34bbec518b2e330` |
| `packages/core/src/video.test.ts` | `be6be1a89b3ce626ea8d88f0d734762e43fcd9f2` |
| `docs/lld/public-api.md` | `cee8d116cd58bad44102a985d1d0c7f3867dfca0` |

## Acceptance challenged

- AC1. The public source entry point passes the exact tuple registered in
  `OPTION_KEY_LISTS.VideoSourceOptions` to the real guard. Replacing only
  the production loader with the base version reproduced the identity
  assertion failure. The edited production blob passed that assertion.
- AC2. The focused suite exercised all three registered routes through
  `index.ts`. It observed the caller-supplied MPEG-2 worker start URL and
  stream open, the startup-held instance open and its selected byte
  range, and the typed DICOMweb open on the caller-supplied transport.
- AC3. In two independent temporary cases, a nonenumerable unknown
  symbol won over a throwing canvas getter and empty module URL, with
  zero getter reads. With a valid canvas shape and the unknown key
  omitted, the empty URL produced `VideoControlRefused` for
  `moduleUrl`. An unknown string also won over conflicting
  `stream` and `dicomweb` inputs. Omitting that string produced
  `VideoControlRefused` for `input` before the canvas could transfer.
  Reading the canvas before the guard made the first case fail with the
  getter's sentinel error. The standing tests also verified zero
  startup effects and successful retry from valid DICOMweb options.

## Evidence

All behavioral checks ran on macOS with Node 26.6.0, npm 11.18.0 and
Vitest 4.1.11 in a temporary checkout populated with the reviewed blobs.

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `npm test -- packages/core/src/video.test.ts packages/core/src/options.test.ts` | Exact working blobs above and standing scripted workers | Executed now | 0, 258 cases passed |
| `npm test -- packages/core/src/video.test.ts -t 'independent F-320 acceptance'` | Reviewed loader, two temporary public-caller precedence tests | Executed now | 0, both cases passed |
| Same precedence selection | Canvas read moved ahead of the guard in the temporary checkout | Executed now | 1, the throwing getter became observable |
| `npm test -- packages/core/src/video.test.ts -t 'uses the registered options for an MPEG-2 stream'` | Reviewed test on base production loader, then on reviewed loader | Executed now | Base exit 1 at tuple identity, reviewed exit 0 |
| `git diff --check` | Unstaged working review diff | Executed now | 0 |

## Defects

None.

## Smells

None.

## Nitpicks

None.

## Verified clean

The registered tuple covers the seven public option keys with the
existing compile-time completeness assertion. The import from
`options.ts` already existed, and the reverse edge imports only types.
The package export map exposes the root and the removed tuple had no
repository consumers outside the replaced call. Canvas, module URL and
input validation retain their order after the shared shape guard. The
README and viewer guidance still describe the supported input routes
and MPEG-2 module policy. The three public open paths support the LLD
wording.

## Limitations and handoff

This pass covers the TypeScript public source entry point, scripted worker
requests and pre-startup refusal policy. Real browser rendering and packaged
artifact verification remain part of the sprint gate. The integrator owns
staging, feature verification and completion metadata.
