# S54 Mac shared check repairs

**Reviewed**: staged tree `5a834ecfb55a00c1519951114ad8680167c9fb7f`.
**Author / reviewer**: Mac coordinator / independent reviewer.
**Result**: 0 defects, 0 smells, 0 nitpicks.

Both explicit benchmark runners now include the stack trial builder tests.
The ledger and browser probes use Linux's declared VA-API backend. The
wrong-host, wrong-tree, malformed record and incompatible backend each
reach their own refusal. A Windows fixture tests unavailable trailer
serialization. These repairs change test selection and fixtures only.

The two focused benchmark suites passed 12 tests. Four native-video
probes reached their declared refusal and their two healthy controls
passed. The complete guard unit suites, including 10 ledger tests,
passed independently.
