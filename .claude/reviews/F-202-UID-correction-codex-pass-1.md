# F-202 unsupported-syntax UID correction review

Date: 2026-11-16. Author: root Codex. Reviewer: Codex /root/review_f279.

**0 defects, 0 smells, 0 nitpicks.** The bounded factual correction is justified. This is not whole-plan reapproval or implementation acceptance.

Prior approved plan SHA-256: `7429ca56fa4ae1288a01a88b52f904be233055eb7e4a35bf3ad2fa15585406cd`. Corrected working-file SHA-256: `24b61d698f9d3b83f9161dc6483271a8801a6e5ce50f65ba6d736dfcf28fb16a`. Own reconstruction reversing precisely three substitutions on two lines reproduces the prior hash. AC8 line 1768 changes UID .110 to .111 and registry.rs citation 37 to 38. Unit-test inventory line 2376 changes UID .110 to .111. Every other byte is unchanged. An initial reconstruction preceded root's final citation-alignment notice and failed the expected old-hash check. No file was written by that setup attempt.

Current `crates/ocelli-codec/src/jpegxl.rs` defines JPEGXL_LOSSLESS_UID as `1.2.840.10008.1.2.4.110` and JPEGXL_RECOMPRESSION_UID as `1.2.840.10008.1.2.4.111`. Its module contract states .111 is known but unavailable, and registration documentation says no .111 bytes are passed to jxl-oxide. `registry.rs` includes both in KNOWN_TRANSFER_SYNTAXES, with .111 at line 38. Thus the planned unsupported known recompression fixture must use .111, while .110 cannot serve as the claimed unavailable-syntax discriminator.

The correction preserves the unsupported-syntax refusal, worker recovery requirement and test intent. It changes no tolerance, capability, product source or public protocol. No stage, test, build, browser, CSP/cybersecurity-specific probe, acquisition or measurement was performed. Normal graph guards remain required and are not removed by the current restriction on cybersecurity/CSP-specific probes. Root owns staging and final scope reconciliation.
