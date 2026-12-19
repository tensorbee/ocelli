# F-329 integrated review, pass 3

**Reviewed**: staged tree `b10de279fbf91865bd3f028211754bdbab3a795b`.
**Author / reviewer**: Codex coordinator / independent Codex reviewer.
**Result**: 0 defects, 0 smells, 0 nitpicks.

After the workspace removed adm-zip, the standing install-script probe
could no longer find its old live lock entry. Its disposable fixture now
seeds the matching manifest, exact version in the lock and exception.
The install-script case adds the one property it must refuse. The actual
published manifests, lock and advisory policy remain free of that fixture.
All four selected exception probes reached their declared refusals.

The independent follow-up also reviewed the solid camera compatibility
repair described in F-122 Mac pass 14.
