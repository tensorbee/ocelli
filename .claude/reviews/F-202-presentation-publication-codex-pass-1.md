# F-202 presentation publication design review

Result: 0 defects, 0 smells, 0 nitpicks. The bounded clarification is approvable for implementation.

Reviewed canonical F-202 plan blob `a619189095a90ba2289ad9e2e5f722a0aa8fcd6f`, final section `Coordinator presentation publication clarification`. Exact section SHA256, from its heading through EOF: `7dbb518c33a341de89a8213e0710fc56449925b411d8d25c17ca7e7c98a1c13b`.

The publication rule is feasible with the actual existing render-worker protocol in frozen source `4fc4951cc400a7f1856fda8b80adcc9dec04444d`. runCommands already validates source generation and intent, applies the packed commands, and returns its correlated status on success. Its existing refusal path returns that request's id. runSettle separately publishes a retained record. Delaying the posting of settle until the exact commands operation succeeds prevents the previously identified command-refusal then queued-settle publication. It needs no worker reply or native export changes. The id selects the captured operation, whose owner/show/frame/generation/intent checks provide the full qualification even though status does not itself echo show or frame.

This does not conflict with F-280's remote window rule. Logical choice still commits when its packed buffer is successfully sent. The existing status gates only the later publication request. It does not confirm or defer the logical window-state commit. F-280's prohibition on adding an acknowledgement outside F-202's protocol remains satisfied. A superseded command success must not post a settle for the retired operation, as the clarification explicitly requires.

The facts rule closes the second finding without disrupting resident hits or unknown-intent recovery. Resident facts consume their live show entry. A cold-miss status converts that authority into a frame entry with the immutable show/frame/generation/intent. Facts or terminal refusal consume it once. A superseded show can retain one bounded resolver until its actual intent becomes known, but that resolver cannot restore paint authority. This also prevents an old same-frame facts reply from clearing a retry's unrelated selection wait.

Implementation review should verify current command refusal emits no settle, logical window commit still occurs at send, stale or duplicate command success cannot publish, duplicate facts cannot queue presentation, and terminal-job facts cannot alter a same-target retry awaiting selection ACK. These are the two existing implementation findings' closure controls, not a claim that the repaired product exists.

Read-only design preflight. No product, worktree or index edits, tests, native builds, browsers, GLM, nested agents or performance acquisition. This review does not approve the unrepaired 4fc product or establish full F-202 acceptance.
