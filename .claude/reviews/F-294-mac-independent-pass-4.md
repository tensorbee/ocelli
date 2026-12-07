# F-294 independent Mac review, pass 4

**Reviewed**: HEAD `b302d0386d56107a6bddb84d35efab281cbb0cbd` and the first
staged Mac preferences repair, binary patch SHA-256
`fa4839a0b0c1f7f22e9cc5d7e805a4421c3d9799a45fa373af5398a0cada25ee`.
**Author / reviewer**: root integrator / independent `/root/mac294_review`.
This reviewer authored none of the product change.
**Result**: 2 defects, 0 smells, 0 nitpicks.

## Defects

1. The root README directs the reader to choose **Display** in the DICOMweb
   flow. The actual button at `examples/folder-viewer/src/page.html:1012`
   reads **Display remote frame** for the documented image path. The
   README quickstart should match the visible label.
2. The new TypeScript README example tests introduce Node built-in imports
   absent from the repository's test-only declarations. The initial Mac
   `bin/ocelli.sh gate --floor` run reported TypeScript errors TS2307,
   TS2305, TS2724 and TS2580. Add the exact test-only interfaces and import
   the process executable path without creating a production type dependency.

## Verified clean

The preferences repair describes the same five user choices as the live
viewer, including the browser origin scope and the Mouse section's failure
notice. The adjacent More policy test retains the full technical storage
and refusal contract. Product prose no longer needs to duplicate it.

## Limitations

The initial floor also resolved a Python interpreter without `tomllib`.
This is a host execution issue separate from the two source findings. The
coordinator owns the independent browser, package and full feature receipts.
