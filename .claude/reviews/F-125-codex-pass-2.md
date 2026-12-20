# F-125 independent review, pass 2

**Reviewed**: staged tree `e3248fa369002c2eb89c891dd7b3f5c6e036e59e` against `67e4496e`.
**Reviewer**: Independent Codex reviewer.
**Result**: 0 defects, 0 smells, 0 nitpicks.

The equipped coverage checks the device's axis and invocation limits
at dispatch, keeps a bank occupied across submit until polling progress,
and executes and reads back the integer kernel on a replacement device.
Raw wgpu handle restrictions are documented as caller obligations.
