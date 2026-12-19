# F-122 review, pass 4

**Reviewed**: staged tree `04c5e5c8fbc5776de2e478f19ebd426a29267224`.
**Author / reviewer**: DeepSeek through OpenCode / independent DeepSeek lane and Codex.
**Result**: 1 defect, 0 smells, 0 nitpicks

D1. Residency::begin takes indices from the settled free list.
Residency::commit records the new resident but leaves its index available
for a second upload. Two successive full-bank reclaims returned index
zero for two different keys. The second write can replace visible pixels.

I reproduced the collision with two peer cells kept pinned throughout,
a four-cell U16 bank and one staging cell. After a mandatory move and a
speculative move, only three distinct indices backed four live keys.
Exercise a full bank, mixed admissions, rollback, settlement and repeated
uploads. Confirm that live pins keep both their index and their pixels.
