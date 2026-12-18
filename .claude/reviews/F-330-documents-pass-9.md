# F-330 review, pass 9

Codex and an independent DeepSeek review lane examined staged tree
`6f7cb0a2eaa04f9ddfa8f77cb11e135dda263283`.

**Result**: 1 defect, 0 smells, 0 nitpicks

D1. A synthetic NUM whose concept means Lésion loses its meaning on
round trip. The basic writer emits UTF-8 without declaring a character
set. The basic reader decodes the meaning as Latin-1 and the grouped
reader returns no groups with unread equal to one. Reproduced using
the public build. Declare UTF-8 for non-ASCII text, respect that encoding
on read and keep the legacy file comparisons.
