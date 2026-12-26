# F-146 review, pass 2

**Reviewed**: Staged tree `d3bebae41141c5d9ebd9de7b9f272bde6e536418`.
**Author and reviewer**: Codex primary and independent reviewer `s70_review`.
**Result**: 5 defects, 0 smells, 0 nitpicks.

1. Invalid sparse frames could consume the planning budget and trigger a profile fetch.
2. An invalid sparse frame could determine the shared focal plane.
3. Rejected navigation could retain old pixels without restoring the prior camera.
4. Unsupported levels could block a usable anchor or leave ordinary viewing blank.
5. Excluded channels could be omitted without disclosure.

The strict-depth and disabled-channel browser controls addressed the
prior evidence gap.
