# F-265 waveform device extent design review

Result: 0 defects, 0 smells, 0 nitpicks. The bounded metadata clarification is approvable. Resize implementation and AC28 remain open.

Reviewed `/private/tmp/F265-waveform-device-extent-clarification.md`, SHA-256 `3e5bac6bbc8754494a91d9cf7f841e14f874e18d199f31fc4d8b7ac8b64c92c4`, against approved worker protocol685485 and existing native canvas/shared waveform consumers in frozen `8b7ec1a7380b45e290f64d83e808ab64f70d77b0`.

The actual native bind sizes the supplied OffscreenCanvas from the native device extent, binds the CPU session and verifies agreement before retaining that same canvas/publication. The render worker can retain its JS object reference and read actual width/height after successful binding, without rebinding or adding a native export. Its actual positive u32 dimensions are therefore the authoritative initial device basis. A placeholder HTML canvas's dimensions can lag a rendering update and must not substitute for those values at metadata arrival.

Adding exactly deviceWidth/deviceHeight to the strict top-level waveform ready relay preserves metadata as channels/parseCount and leaves view unchanged. These are canvas viewport scalars, not DICOM image dimensions or samples, and do not alter the76-byte image ABI. They must be validated and adopted only with the existing live source/show/frame, both generations and actual intent. Replacement retires them. Invalid extent cannot authorize ready metadata or drawing and uses a source-qualified static waveform-record fault rather than source values.

The page's single conversion is `(clientX - rect.left) * deviceWidth / rect.width` and the corresponding y expression using the actual canvas DOM rectangle. For a400-by300 CSS rectangle and native800-by600 at DPR2, relative CSS100/75 becomes device200/150. At DPR1 native400-by300 gives100/75. A stale300-by150 placeholder would yield75/37.5 and fail these literal golds, and multiplying DPR again would produce400/300 and fail. Nonzero rectangle origins and transform scaling should retain the same actual-rectangle subtraction/ratio contract. Shared readout/caliper providers already consume device coordinates.

The renderer continues using its own actual canvas dimensions for draw and helpers. ecg-view requests do not supply an extent to override them, and successful draw ACK shape does not change. Initial ready metadata may precede drawing and placeholder updates, while controls/input stay hidden until the qualified true-draw acknowledgement. Therefore this relay does not prematurely treat metadata or a stale DOM bitmap as physical publication.

Future resize acknowledgements use the same actual extent scalars only after qualified native resize plus redraw success. That is a reserved followup contract, not existing implemented ACK support. No current resize handler, native future-extent/preflight bridge or never-blanks guarantee is supplied by these two fields. AC28 remains explicitly open without a new refusal exception.

Read-only design and immutable source review. No product/worktree/index edits, builds, tests, native/browser/security/performance/measurement/GLM execution or nested agents. Only this report was written.
