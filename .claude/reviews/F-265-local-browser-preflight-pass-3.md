# F265 local browser instrument preflight pass 3

Reviewed ROOT-authored `/private/tmp/F265-local-page-controls/waveform-browser-first.mjs`, SHA-256 `d49ff24314b9328746ca261e57ad6e8f3472b5f4751427d29b64126b9aa8c928`. Scope: concrete filePosts collection access and optional white-trace suppression instrument only. Read-only source review, no browser/native/build execution, edits or product acceptance.

Result: **0 defects, 0 smaller issues, 0 nitpicks** for this bridge.

The actual page declares filePosts as WeakMap. The prior iteration was invalid and was missed in both earlier preflights. The replacement now obtains the actual File from the admitted waveform series and calls filePosts.get(file). This uses the correct concrete collection API and the exact object identity used by ensureFile. The synthetic directory has exactly one waveform file, and the subsequent held-id assertion prevents a missing File/key from becoming a vacuous preview-request check. It neither clones the File nor substitutes a string key.

The optional environment value F265_SKIP_WHITE_TRACE=1 installs the stroke wrapper only for that negative run. On the actual page canvas class view, the shared waveform provider sets strokeStyle to #ffffff for trace strokes. Canvas2D serializes that explicit white style as #ffffff, so the wrapper suppresses the actual trace and forwards red grids, brown baselines and label fills. Other canvas classes and all nonwhite strokes forward via Reflect.apply with the original receiver and arguments. With the flag absent or any value other than1, the stroke method is not replaced at all. The separate thumbnail fillText observer continues forwarding actual drawing.

The expected negative failure is the three positive trace-band assertions, while labels and off-trace background should remain valid. A negative run that fails setup or collection access would not establish this sensitivity, so ROOT should retain its actual intended assertion and restored positive receipt. The existing ROOT positive results.json records own exit0 at the earlier corrected script SHA927714c0, with unchanged matched product source and compiled Core identities. It does not certify execution of this newly instrumented SHAd49ff243. No new execution is claimed by this review.

Prior fixture, normal first-draw and 4x4 opaque128 image-return scope remains unchanged. Actual ECG controls, readout, calipers, remote ECG and full acceptance remain open.
