# F-241 local Part10 design review, Codex pass 2

Date: 2026-11-16
Design author: GLM through OpenCode
Reviewer: Codex root
Reviewed full plan: 46d7a9cdf9b1c099b17a742e4f89358e4592d8dee3c6e575f44077519ce27cf2
Approved preceding prefix: e8767d0c624b40c82ad4ebe32f87b2e7ba50ecaf17dda40e9d0aff527161fc96

## Counts

0 defects, 1 smell, 2 nitpicks. The appended design remains unapproved until the smell is resolved.

## S1: duplicate production acceptance notifications add unnecessary protocol cases

The operation-local opened result now carries the source epoch and metadata and adopts by the last accepted intent, preserving each promise's actual outcome. That resolves pass1 D1 without a second response kind. The added production accepted signal carries the same result and is posted immediately before opened from the same worker continuation. It introduces a second adoption entry, duplicate-delivery and idempotence cases without eliminating the delivery gap, because that signal is asynchronous too. Source-qualified commands must already handle the interval before the shell receives acceptance.

Use one production opened result with the epoch, captured metadata and the existing request identity. Adopt by actual acceptance and last adopted intent, then settle the operation's own outcome. Preserve the planned source-qualified commands. Keep the FIFO-preserving acceptance signal only in the test wrapper, where it schedules the newer issue before the original opened delivery and demonstrates that the defect does not require spontaneous FIFO reordering. A test signal is not a second production notification. This follows the repository structural test and the pass1 request to reuse existing identities.

## N1: issued and owned intent are distinct

The await-free install stretch proves the candidate is current among owned native intents, not necessarily the newest logical request already issued by the shell. A newer message can still be in transit. Correct the explanatory claim while retaining own-outcome settlement and ordering from existing issued identities plus FIFO worker delivery and native supersession. Never restore suppression by the newest logical issue.

## N2: distinguish first decode from held recovery

The delayed accepted-A control creates a newly accepted source whose shown claim is cleared. Its first setFrame requires its normal first decode. State its exact expected decode count and distinguish it from the other control retaining an already shown nonzero source after refusal, where changed resize must republish without a recovery decode. The phrase without a recovery decode must not become a zero-decode assertion for a source never shown.

## Other reviewed contracts

The original approved prefix is byte-identical and the staged product remains3b3ce80a31f8ab7d79f6b743902c5ff15f6ac166. Native stack epochs are correctly treated as opaque equality identities with wrapping allocation. Owned-input intent precedes validation, foreign tickets preserve the current allocation, parser limits and dependency direction remain bounded, and the shared extractor remains authoritative for UID and declarations. No tolerance, size budget, HLD or whole-feature completion is changed. Current source inspection covered native intent/install, shell open/show/geometry identity and worker select/publication order. This is design review only, with no new browser or performance observation.
