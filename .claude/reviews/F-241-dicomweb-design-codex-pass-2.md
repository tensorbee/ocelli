# F-241 DICOMweb design, pass 2

Approved component design. Zero defects, zero smells, zero nitpicks.
Consumer delta reviewed SHA256
`74db4be95601b7cd65b209e0d81a2d1bf2c33666401900440601c4809607dea0`.
Reports are `/private/tmp/S48-F241-dicomweb-design-review-1.md` and
`/private/tmp/S48-F241-dicomweb-design-consumer-review-2.md`. The earlier
one-defect consumer report is retained as review history. Approval bookkeeping
and a private-plan lease wording update follow the reviewed content.

D1 closes. Initial pre-post ownership includes readiness before HTTP. The
operation is reserved before geometry setup/ready awaits, owns abort and
startup subscriptions, observes losing continuations and cannot post after
retirement. Its abort makes no native open. Cleanup preserves the primary
error and existing ownership: only a default-created worker is terminated,
any supplied factory remains caller-owned. Canvas transfer does not roll back.

Method local0 versus initial-loader control refusal, transport promise errors
and existing posted-native/worker callbacks now have explicit boundaries.
The common logical id survives fetch into native post. Only older unposted
transport is retired by a new normalized input. Already-posted actual native
acceptance keeps its established adoption rules. Native epochs remain opaque.

The single-ticket kind2 envelope,32MiB encoded body,64MiB decoded data and
1024-byte context fit existing limits. Shared native MIME/UID and parsed-video
composition are implementation obligations, not supplied by this approval.
Per-response ownership bounds are not combined memory high-water evidence.
No budget, tolerance, software decoder or rendered fallback is approved.

Implementation starts only through a bounded GLM grant. Real source controls,
shared-consumer regressions, module closure and matched Chrome remain later.
No DICOMweb product, canonical integration, measurement, ledger, commit or push
is claimed by this design confirmation.
