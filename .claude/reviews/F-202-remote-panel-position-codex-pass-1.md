# F-202 remote panel position independent review

Result: 0 defects, 0 smells, 0 nitpicks. Approvable for the bounded placement repair and actual click replay.

Reviewed frozen tree `6b515f1b263272f043d31c307f7e02e1316e6082` over `a70ec3f73868eab6348d7dd2076f8244b1fbfa1d`. Only page.html and page-remote.test.ts change, blobs `cc095b9fddc61fa66b429ab71a7531e74fc170ab` and `af9e455ed30d6f235bbe5241535986ae836bb4d3`. Read the handoff. Native/worker sources and the physical camera browser source remain unchanged.

positionRemotePanel reads the actual toolbar rectangle only while the panel is visible. It places the panel8 CSS pixels below the nonnegative toolbar bottom and bounds maxHeight to remaining viewport height less12 pixels, never a negative CSS size. This handles toolbar wrapping and widening without retaining a stale height assumption. Existing right/width/overflow styling is preserved, and the page-wide border-box rule bounds the panel box. At a viewport too short to contain the toolbar plus panel, maxHeight0 is a bounded placement result, not proof that all panel contents remain readable at that impossible extent. The repair does not claim a new short-viewport accessibility layout.

The helper is called after actual Source visibility toggling, after forced-visible remote publication and at the beginning of relayout. Existing window resize, wrap ResizeObserver, fullscreen and panel relayout routes provide updates without another scheduler or observer. The fixed-position panel does not change the observed wrap's dimensions, so these style writes do not create a sizing feedback loop. Hidden state returns before any geometry write. The toolbar node is an existing unconditional page element.

The helper writes no viewport camera, source, pending RPC, ownership flag or publication state. The existing source action gate still refuses published remote source changes, and forced panel display still leaves Show local visible. The new placement therefore removes toolbar click interception without force-clicking, hiding controls or altering camera golds.

Actual extracted-function controls cover hidden no-touch, toolbar bottom44 and122, reverse wrapping changes, changed viewport height, clamped short height, existing relayout and actual Source/forced publication handlers. Other viewport state and layout-call isolation are checked. The coordinator's earlier physical click-interception failure remains valid prior evidence, and the author reports75 units/static checks. This reviewer did not run those checks or the actual browser replay.

Read-only exact Git source review. No source/worktree/index edits, builds, tests, native/browser/security/performance/measurement/GLM execution or nested agents. Only this report was written.
