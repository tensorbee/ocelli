# F-122 review, pass 10

**Reviewed**: Mac peer ownership repair before staged tree `e91dc6efa2695be7adfe99ce953e48ae8a7a64cb`.
**Author / reviewer**: Mac coordinator / independent Mac graph reviewer.
**Result**: 1 defect, 1 smell, 0 nitpicks

The no-bound settle branch still counted retained speculative keys as
released. In addition, slot creation reserved speculative scratch for
stack, slab and plane rows as well as ray rows. Defer approval until
the branch reports the actual change in residency and only ray rows
reserve speculative capacity.
