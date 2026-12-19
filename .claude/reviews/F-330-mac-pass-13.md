# F-330 review, pass 13

**Reviewed**: staged tree `0145bf48f1a699587a4496afd64553ef769f111d`.
**Author / reviewer**: Mac document and volume lanes / Mac coordinator for the byte admission code. The reviewers checked the product policy independently of the documentation edits.
**Result**: 0 defects, 0 smells, 0 nitpicks

A real foreign ArrayBuffer and a foreign offset Uint8Array reach the
public Secondary Capture reader with their exact bytes. Intrinsic
buffer, offset and length are checked before constructing the plain
view. A shadowed byteLength cannot bypass the maximum. The focused
foreign-input and decorated-view tests failed before their repairs.
All 163 document and viewer document tests then passed. Core tests
type-checked and targeted ESLint passed. Use and More now describe
the actual image and help page policies.
