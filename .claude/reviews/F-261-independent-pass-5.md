# F-261 review, pass 5

**Reviewed**: `ac6aec74dbccd00dfa0e3768f72ca82684f8223f`
**Author / reviewer**: Codex implementation and independent reviewer f264_review
**Result**: 0 defects, 0 smells, 0 nitpicks after the test assertion repair

The combined release returned the public refusal
`fractional-resize-unpresented` with code 99. The separate Tier B browser
case still expected its standalone value, 96. The merged Rust and worker
maps reserve 96 for internal codec admission and emit 99 for the named
public resize refusal. The case now checks both the exact public name
and its numeric code.

The production tree is byte-identical to the registered browser pass
on `a512b1cc`. Its default MPR selector runs the Tier C branch. The
changed assertion belongs solely to the explicit Tier B selector. Its
other canvas, readout, probe, same-generation retry and peer assertions
remain in place. Independent source review confirmed the exact change.
The actual Tier B rerun then passed, including both failed target copies,
restored fractional pixels and the successful retry.
