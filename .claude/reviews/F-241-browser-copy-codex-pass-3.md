# F-241 residual wait cleanup, pass 3

Changes required. One defect, zero smells, zero nitpicks.

Reviewed GLM tree `388d20360c209feb8e382a85f619d4cbd5a2f466`, browser
SHA256 `9b90cb31314ea843246e905c82e85205b9c08977c36bbf9f446bce79a29b532e`.
Root independently passed syntax and all41 functional browser checks with
stable source, staged tree and compiled bridge. Independent reviewers
review_f241_identity and review_f279 confirmed the bounded source findings.

D2 remains in b2Command. Its acknowledgement promise and listener/timer
are created before postMessage, but the post is outside the executor and
before await ack. A synchronous post failure abandons an unobserved,
unregistered acknowledgement. The checkpoint incorrectly says this helper
uses the shared disposal path. Root challenged this exact caller after an
initial clean opinion, and both reviewers confirmed the remaining defect
before approval. Use the existing row wait provider or register and safely
observe this acknowledgement before posting. Exercise this actual caller.

The other D2 repairs hold. Pending held/armed/resize waits register real
disposers, cleanup errors fail otherwise-successful rows and primary errors
survive. The corrected primary-plus-cleanup negative observes one pending
wait disposed. The latest cleanup-error-only negative fails by its named
assertion after real termination. Earlier diagnostic runs, including the
missing-registration run with zero disposal, remain separate evidence.

D1 reply/ring histories and exact pixel preservation remain clean. The
existing90-second Promise.race deadline is already rejection-observed and
changes no shared state. It is not the abandoned acknowledgement defect.
No claim is made that every page timer is cancelled. B2a remains unapproved,
with B2b/B3, native mutations, library/folder and full feature work open.
