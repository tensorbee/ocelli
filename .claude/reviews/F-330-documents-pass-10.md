# F-330 review, pass 10

Codex reviewed the DeepSeek changes at application tree
`71f42dc56c3c2724557bf066bbd47a5795622423`.

**Result**: 1 defect, 0 smells, 0 nitpicks

The packed readers preserved Lésion, 測定 and Δ μήκος in synthetic
reports from both generations of the writer. No group was unread.
The parser reuses the envelope's implementation UID to recognise
the undeclared encoding in legacy Ocelli files. Unrelated undeclared
files retain the previous behavior. The 13 Rust and 161 TypeScript
tests, focused Clippy, ESLint and TypeScript checking passed.

D1. The earlier semantic comparison did not include every coding
scheme attribute. An independent recursive comparison with pydicom
found Coding Scheme Name (0008,0115) as SH and Coding Scheme Responsible
Organization (0008,0116) as LO in all three basic reports. The DICOM
dictionary and legacy writer use ST for both. The 20-character name
exceeds SH's 16-character limit. Correct the explicit writer and
implicit mapping, then compare complete datasets including VRs.
