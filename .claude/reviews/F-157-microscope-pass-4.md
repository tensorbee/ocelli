# F-157 review, pass 4

**Reviewed**: Staged tree `80f74b1221f0f51009f132bc58ac3640b28e2567`.
**Author and reviewer**: Codex primary and independent Codex reviewer
`s70_review`.
**Result**: 0 defects, 0 smells, 0 nitpicks.

## Evidence

The new presence validation admits the entire batch against the current
authenticated membership and topic epoch before it can refresh liveness
or alter relay queues. The service refusal test rejects a changed sender
and a sender already held by another active member. Its adjacent control
delivers a valid state and a probe without a sequence.

The latest service and workflow unit run passed all 46 tests. The
packaged standalone consumer drew both views under its embedding policy
without contacting another origin. The primary's post-binding display
run in Chromium 151.0.7922.34 exited zero. It observed source refusal and
recovery, an updated paint after rejoining, mark replay, and immediate
presence and Follow teardown on opt-out.

## Limitations

The room workflow uses independent browser contexts with a loopback
relay and the synthetic grayscale stack. There was no deployed reverse
proxy or external identity provider in this test.
