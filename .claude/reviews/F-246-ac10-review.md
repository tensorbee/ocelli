# F-246 AC10 raster reservation review

Date 2026-12-04. Scope is the RGB scratch reservation, its typed refusal,
and the separate built-Wasm acceptance fixture.

Operator ruling keeps AC10 required in S49. The previously recorded
controlled comparisons and the existing canvas and worker cases remain
part of the evidence.

The bounded Wasm fixture on the original renderer failed before returning
the required refusal. With fallible reservation, the same fixture
received the typed refusal, kept the raster generation, interpolation and
allocation count, and completed a smaller valid retry. The ordinary Wasm
control accepted the same large source and reused its scratch for the
smaller request. The test limit applies to the fixture build only.

The native CPU raster suite passed 35 tests. The existing Wasm gate
passed with all production size budgets and the existing gate membership.

Local DGX GLM-5.3-Flash-EXL3 reviewed the final staged repair and fixture
with zero defects, zero smells and two non-blocking nits. The fixture
checks the typed refusal and its host entry explains that it must run as
WebAssembly. The bounded run is a separate direct raster observation.
The existing CPU-canvas and worker cases establish presentation and retry
through their own boundary.
