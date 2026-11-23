# F-202 bounded native repair independent review

Repair-delta verdict: 0 new defects, 0 new smells, 0 nitpicks. The unapproved transport-header parser shim is removed, the independent fixture now satisfies the existing input contract, and native OW scratch sizing covers the actual bounded whole Pixel Data value. This is not approval of the complete native candidate or F-202.

## Exact input and boundary

Reviewed immutable staged full tree `93d493cbba5e6a436fca4831fdf4a9e7f6393ccf` against `6269109288220cd3fcfc4f442189129c907e0789`. Exactly two paths differ: `crates/ocelli-wasm/src/remote.rs` and `crates/ocelli-wasm/tests/remote_independent.rs`. Complete diff inspected, with surrounding stage, parse, prepare, OW decode and slot ownership consumers. All reads used Git objects because the live worktree may advance.

Known D2 facts_ptr lifetime, D3 per-step allocations, D4 encoded identity and S1 mono RGB allocation remain OPEN and outside this bounded fix. The recorded clippy failure also remains open. No counts in this report erase or reclassify those findings.

## Transport and fixture correction

stage_body now passes the actual outstanding slot bytes directly to its existing single parse_bounded helper. complete_part_headers and its private find_from helper are removed in full. No alternate reduced multipart parser, fabricated Content-Location/Length, completed-body allocation or hidden parse view remains in this delta. DicomwebSource's existing bounded parse and refusal behavior remains authoritative.

The synthetic independent fixture now writes the existing source contract's Content-Type, Content-Location and Content-Length headers, with length derived from its own finished Part10 bytes. The location is a valid synthetic absolute URI containing the declared instance UID. This matches the existing positive multipart construction in ocelli-dicom tests. It changes only transport framing, not the encoded image, per-frame expected samples, literal76-byte expected facts or desired out-of-order behavior. The staging assertion now preserves the actual refusal code in its diagnostic.

The added input-contract test invokes the actual DicomwebSource.consume_borrowed on the fixture with an explicit multipart kind, one-part bound and fixed4096-byte encoded/decoded limits. It requires a real Instances result containing exactly one instance. It neither routes through the removed shim nor substitutes an expected parser result. This tests fixture admission independently of the new decoder route. It is not a second production parse per decode step.

The temporary_diagnosis module is removed entirely, including its deliberately incomplete transport fixture and unconditional diagnostic panic. Permanent independent tests remain outside production. Nothing in the deletion changes runtime exports or creates a new success path.

## Whole-value OW reservation

The original reservation was based on one frame's stored sample count/container width, while decode_frame reconstructs all native OW words before indexing the requested frame. That was too small for the three-frame independent input. The new prepared native_words count is the byte length of the actual parsed complete native OW element, including frame data and word padding. This is bounded by the actual admitted source bytes rather than a declared number-of-frames multiplication.

Staging allocates its byte vector from that prepared whole-value count. The existing decode copy checks words.len()*2 against capacity, writes each u16 in the selected transfer syntax byte order and exposes only the filled prefix to the native frame index. The source length and output frame length remain separate, so a later frame cannot require reconstructing more words than were reserved from the same parsed value. Native OB and encapsulated paths reserve no unnecessary OW vector. No pixel formula, padding tolerance or frame index policy is altered.

This review does not certify the existing to_multi_int or other per-step allocations as allocation-free. Those remain D3. The stage-time to_bytes call used to obtain length is allowed to materialize a bounded value at this stage, but any broader reservation/peak-memory claim still needs the separate allocation and measurement work.

The removed private Staged boundary/path fields were unused retained values. The stage path still selects preparation and decode behavior through its actual existing dispatch inputs. The boundary remains available to the sole bounded stage parser and has no post-parse decode role. Removing these fields does not remove public source identity qualification, actual parsed attributes or slot lifetime ownership.

## Executed receipts and outstanding checks

Inspected `/private/tmp/F202-root-corrected-transport-check/repaired-results.json` and the actual retained clippy log. Coordinator-executed independent tests report decode-only own0 and combined-feature own0 at exact93d493. Decode-only all-target clippy remains own101 with six findings: two redundant u32 conversions, two unnecessary fallible u16-to-usize conversions, one indexed slice and one simplifiable map_or. These are not silently called green, and no lint allow or gate change is approved.

The test passes qualify their native consumer behavior only. They do not establish wasm pointer stability, no per-step allocation, encoded cache identity, absence of unnecessary mono RGB scratch, production browser behavior or full feature acceptance. Those known findings and later source reconciliation remain required.

No Cargo, rustc build, browser, guard, security/CSP check, probe, encoding, timing, memory or performance acquisition was executed by this reviewer. No tracked source, index, canonical record or artifact was edited. The bounded repair is source-clean while the whole candidate remains unapproved and unmergeable pending its other findings and required acceptance.
