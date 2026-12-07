# jxl-grid 0.6.2 qualification patch provenance

Status: F-259 candidate. This record identifies the package and patch.
JPEG XL JPEG Recompression still requires complete qualification.

- Package: jxl-grid 0.6.2, MIT OR Apache-2.0.
- Package URL: https://crates.io/api/v1/crates/jxl-grid/0.6.2/download
- Repository: https://github.com/tirr-c/jxl-oxide
- VCS revision: 74c45ba52f6aa6a1eb370cefc41b591fe247ec0c.
- Published archive SHA-256: 01671307879a033bfa52e6e8784b941aca770b3f3a7d33830b455b6844f793fb.
- Verified the cached archive against the original workspace lock before
  extracting its 14 files.
- Original file inventory SHA-256: b11901b7ad20731942fd2c04412321fe1dbad83c14c0490d4a17c75c9e293bfb.
- LICENSE-MIT SHA-256: 23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3.
- LICENSE-APACHE SHA-256: 62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a.

The original package metadata, manifests, lockfile and notices remain intact.
The workspace uses one patched package identity. Other original files match
the archive. The only additions are the inventory and this record.

| File | Published SHA-256 | Candidate SHA-256 |
|------|-------------------|------------------|
| `src/alloc_tracker.rs` | `31eee621d4871b7d8f10c08e331b417b220037a3697cc5ead845a5ccb193370e` | `16089eacc634204a5ce4309466ad104baed5d1fd349ac561da8657461fde7c3a` |
| `src/lib.rs` | `edcd67265ec4ad9aaa1a27e4f193656f906822c03b95eadbb7519b4cae5af3bd` | `3ed492a3d1fe03d1b73db8e5e029a1845510242450e5cb3f64da01e5b2a2541c` |
| `src/test/mod.rs` | `b32a4968d9284fa00d761884cbe63cd5a8b5e035843422c22b5dbabacbbc5e32` | `6c20d0f744adaf451d9524160a1c65df895ce517485d77c088e5572760e6467e` |
| `src/test/subgrids.rs` | `21570294b9e80812f3903547c74ec911256fff526dd6391f5203c5ceed66d7b4` | `69c89287f0938c81ad7e105a9426f84f81e126683c7890dc4f2e1c4b2e270c57` |

The constructor and fallible clone check the aligned reservation size before
charging the tracker and reserving the backing storage. An allocation
refusal drops the proposed charge. Tracker element-size arithmetic also
refuses overflow. The patch retains the 32-byte alignment and public
constructor and clone signatures. The published unsafe code remains
byte-identical and the existing source-policy audit identifies its 107
constructs across the three unchanged files.

A retained allocation handle can increase its shared reservation
without allocating another handle. A failed extension leaves the
previous debit unchanged and dropping the handle refunds its total.

Controlled JPEG reconstruction can claim one of eight static phase slots.
Each has a live phase balance shared by five separately capped components.
Every admitted allocation debits its component and the phase once, and a
refusal leaves both counters unchanged. Managed byte callbacks use the same
debit and refund. A refund updates both balances before the last owner
publishes the slot for reuse. The next claim acquires that release and
resets all six balances. Contention returns a typed busy result without
allocating. Ordinary callers keep their existing Arc-backed budgets.
