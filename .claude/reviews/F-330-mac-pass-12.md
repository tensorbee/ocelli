# F-330 review, pass 12

**Reviewed**: Linux checkpoint `e54a0c1acb64bb67df535d1622ea9b4733814637` and the intermediate cross-realm reader repair.
**Author / reviewer**: Linux implementation lane and Mac document lane / independent Mac document and volume reviewers.
**Result**: 3 defects, 0 smells, 0 nitpicks

The synchronous reader rejected genuine cross-realm byte inputs
accepted by the previous API. The intermediate brand check still used
shadowable byte range properties. The viewer Use and More books also
described the old policy and omitted the image page's document Wasm
permission.
