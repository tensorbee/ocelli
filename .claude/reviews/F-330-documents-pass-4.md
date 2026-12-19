# F-330 review, pass 4

**Reviewed**: staged tree `1d0ddc3f4aecf5a7fb1daed0b0fc6f95bd45c7d2` against `94bcb6df3d7b4f3c0eb915fc371edfbb6b4f7f8d`.
**Author / reviewer**: DeepSeek through OpenCode / Codex.
**Result**: 0 defects, 0 smells, 0 nitpicks

## Evidence

The floor exposed a public link to a private Rust module and two stale
graph test expectations. The repair touched the module comment and the
graph tests alone. No production logic, guard or limit changed. The earlier
acceptance evidence in pass 2 still applies.

I compared the three Cargo feature lists to independent literal lists
with Python tomllib. Conformance and waveform each enable only ocelli-dicom.
The document feature adds exactly serde and serde_json. Exit 0.
The tests preserve the two reader cases and cover missing and extra edges,
a missing feature and an alternate entry through another feature.

| Command | Result on Linux |
|---|---|
| python3 -m unittest discover -s scripts/tests -p test_decode_graph_check.py | Exit 0, 24 tests |
| bin/ocelli.sh gate docs | Exit 0, private and broken links denied |

The earlier floor execution is invalid. A new feature profile is required.
