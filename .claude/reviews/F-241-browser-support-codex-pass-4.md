# F-241 Part 10 empty-newer browser review, pass 4

Accepted bounded B1c case. Zero defects, zero smells, zero nitpicks.

GLM candidate `6d05c538c0da02601afbd2670830acf79f7d8ea0` extends accepted
`017261a0642519ad926dac685a00c7fa1041546a`. Only browser/video.mjs changes,
SHA256 `7105ba76ad233dbac7751b53f3467f2bb29b9c43328228e4d1a728a96594aa3b`.
Codex root reviewed the full delta. Independent reviewers
review_f241_identity and review_f279 separately reviewed operation/lifecycle
and module/pixel evidence, both with zero findings.

The static shim forwards the actual glue's named bindings, delegates its
original default initializer and returns the same instance exports. Its
live copy_state probe uses the existing state parser. It reports selection,
sample count and initializer invocation count, not raw memory or a shadow
selection. Identical original module URLs preserve its initializer and
relative wasm resolution. Probe controls are separately nonce-correlated.

The accepted instance seed publishes independently identified sample3.
Its older raw candidate's actual support answer is held. A newer attached
empty instance reaches its own native20, and the released older candidate
settles16. Request ids, issued intents and kinds bind the observations.
Before any recovery show, native selection3, full metadata, public shown3,
exact frame callback, physical publication and decoder-call count persist.

The changed64x48 resize then returns its own geometry acknowledgement,
seed epoch and index3. The probe still reads selection3 and decoder-call
delta remains zero. Worker and DOM publication are opaque and agree.
Every resized RGBA byte equals the saved seed's top48 rows at full64 width.
That retains the distinguishing right-side marker. The saved Ocelli bitmap
is preservation gold, not a claim of equality with ffmpeg RGB. No recovery
setFrame or hidden initializer repairs the tested state.

Root independently passed syntax and all35 browser checks on stable
Chrome157.0.8103.79, with stable source, staged tree and compiled artifacts.
The resized comparison reports zero differing bytes. The author separately
passed35 checks and normal guards after repairing a listener registered
after its seed event. That first diagnostic failure remains separate from
the final run. All34 prior check blocks remain unchanged. Both browser runs
closed their browser/server resources. No rebuild was needed.

Four invalid-input permutations, B2/B3, native browser mutations,
library/folder work and whole-feature verification remain open. No mutation
execution, performance acceptance, feature completion or integration is
claimed. Runtime measurements remain deferred.
