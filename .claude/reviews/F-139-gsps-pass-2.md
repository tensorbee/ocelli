# F-139, GSPS writer and export, review pass 2

Codex implemented the change against base `712d5deb`. The independent
review agent reviewed the updated writer, preview and browser test. Their
SHA-256 prefixes were `14e6cd99`, `a867438b` and `8741fb60`, respectively.

**Disposition.** Zero defects, smells and nitpicks. Output UID roles and
DICOM root assignments are checked before serialization. Graphic text
admits CR LF and refuses a bare separator. The manual-invert check
compares the two orders of quantisation using the decoded current
samples. The browser acceptance holds a successful export reply across
a real local source replacement and proves a fresh export after reopening
the original image with a different selected window.

**Reviewer verification.** `git diff --check` exited zero. The reviewer
checked the Tier C case receipt and the unmeasured A and B entries. They
did not run Cargo, Chrome or GPU checks.

**Author evidence reviewed.** Eight Rust GSPS tests passed. Replacing the
one-based frame conversion with the zero-based ordinal made the focused
test exit 101 with a reference error. Independent pydicom readback checked
the restored synthetic multiframe output and the equipped browser workflow
checked the download, refusals and reapplication.
