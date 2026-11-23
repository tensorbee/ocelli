# F-241 synthetic corpus design independent review, pass 2

Reviewed canonical full-plan SHA-256 `e13f8c2bed03428e897b56335560380973946cdb08538208625e457f37002c10` against pass 1 SHA-256 `38e0c922b7484e800b311367a518c3b97f339a1fde026287f5e5b825fc81d4ec`. The literal full-plan diff changes only the Basic Offset Table and audit clarification in the final corpus amendment.

Result: 0 defects, 0 smaller issues, 0 nitpicks. S1 is closed.

All eight generated stream fixtures explicitly use an empty Basic Offset Table, including non-fragmentable MPEG-2. Three even fragments on the .1 cases and one fragment on non-fragmentable cases remain distinct from decoded picture count. The audit checks the actual parsed pixel sequence's table and fragment count before passing that same parsed object to shared preparation. This avoids both the pydicom populated-table default and a second parse. A dedicated MPEG-2 nonempty-table negative makes this conformance requirement falsifiable. Product stream input policy stays unchanged.

This resolves the only pass 1 issue and agrees with the [PS3.5 8.2.5 requirement](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.5.html). Other pass 1 conclusions and evidence limits still apply. No source edits, generation, actual host encode/decode, Cargo, browser, GPU, performance or process acquisition occurred. This is design closure, not corpus implementation or coverage acceptance.
