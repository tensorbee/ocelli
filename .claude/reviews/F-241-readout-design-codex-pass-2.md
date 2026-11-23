# F-241 converted query design, pass 2

Draft still not ready. One defect, zero smells, zero nitpicks at plan SHA256
`385f8951a6a0d7e97b4ca8f8f18f8ef37e696f85a52e312e9314d5ed3d3ebe10`.
Reports are `/private/tmp/S48-F241-readout-design-review-2.md` and
`/private/tmp/S48-F241-readout-design-consumer-review-1.md`. The independent
consumer/boundary review is otherwise clean. No query implementation is
authorized or claimed.

The typed-point ownership, u32-before-intent domain and native matrix/range
qualification fixes close their targeted gaps. The input/readback arithmetic,
numerical fixtures, source identity and read-only ordering are coherent.

D1 remains for a concrete additional provider allocation.
polygon_crosses_itself builds an infallible Vec of nonzero edge pairs.
At4000 vertices it can own192,000 bytes beyond the typed points and packet.
Name a fallible caller-scratch path into the SAME geometry implementation,
with its storage charged to the query owner. An explicit earlier edge phase
can release that allocation before membership reservation, so this finding
does not itself prove the proposed1MiB cap is exceeded. Do not hide its
capacity with clear(), duplicate intersection math, silently change folder
semantics or claim every query allocation is fallible while calling this
allocating entry.

The revised proposal needs another bounded delta review for that concrete
provider seam, lifetimes and complete phase accounting. These are design
readiness findings, not observed query product failures or new operator
questions. Current implementation leases and the private approved library
plan remain unchanged.
