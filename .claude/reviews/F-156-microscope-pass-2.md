# F-156 review, pass 2

**Reviewed**: Staged tree `467748e2518fb5545aaa4bb05b3817de0b55774f`.
**Author / reviewer**: Codex primary and independent Codex reviewer `s70_review`.
**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

AC1 through AC6 through the Compare local presence workflow and the
separate browser adapter. Checked initial discovery, expiry with a held
packet, invalid native scalar windows, selected-peer Follow, ordinary
room resumption, accepted-frame cursor projection and source retirement.

## Evidence

| Command or case | Source and input identity | Executed | Exit and observation |
|-----------------|---------------------------|----------|----------------------|
| Dedicated Vitest presence tests | Synthetic membership clock and real adapter | Author replay checked by independent reviewer | 0, fresh challenge after expiry, no renewal for malformed values, reconnect has a fresh identity |
| Real three-window display workflow | Chromium 151.0.7922.34, virtual displays, synthetic local stack | Author browser replay and reviewer trace | 0 on the lifecycle repairs. The test checks that the same cursor reprojects after zoom, a third peer cannot drive Follow, and a refused preview preserves the prior frame before recovery. |
| Standing display registration | Five exact display leaves and packets | Reviewer inspected | Recipe and normalizer count agree and the catalogue regression checks the count. |

## Verified clean

Expiry is checked before accepting state for a peer. Scalar window values
must fit the native preview domain. Follow release resumes ordinary room
presentation for the explicit release and departed-target cases.
Cursor clear is immediate on frame change and loss of focus or visibility.
Presence notification and reprojection are separate from the stack draw.

## Limitations

The feature evidence uses the linked local grayscale stack path. Full
equipped sprint verification follows the feature commit.
