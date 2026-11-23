# F-241 owned worker refusal sentence review

Result: **0 defects, 0 smaller issues, 0 nitpicks** on `6158679190ed2f8bfdb57b0b53eaf059f2f323e5` versus `704d81f0dcffc591ee411e26cdd82d4d5cc5b667`. Only video-folder-page.ts and its test change.

The generic typed reason previously became Error.message, losing the existing producer's named format limitation. The new optional message parameter preserves the code/reason/status/matrix fields. Matrix-specific errors still take their numeric static sentence. Only a nonempty string no longer than512 code units from the already qualified owned-worker reply is selected, otherwise the existing generic fallback remains. No HTTP response body is read, interpreted or echoed by this repair.

The existing receive path first qualifies the concrete worker/context, command ID, expected reply type and full want/destination before the accepted check sees it. Thus the new message does not relax ownership or make an old worker's refusal current. The test controls actual retarget/show command progression and injects the known producer code7 sentence on the owned show tuple, then requires the same typed code/reason and that sentence. The coordinator's corrected old-source failure is the meaningful negative observation. Its earlier undefined-worker mock typo is not sensitivity evidence.

This is source review only. Actual Chrome Main10 unsupported-format observations and66 passing controller controls belong to the coordinator's receipts. A named format refusal is not successful Main10 frame coverage. No product edit, Cargo, browser, GPU or measurement was performed by this reviewer.
