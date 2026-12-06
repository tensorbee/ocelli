# jxl-image 0.13.0 qualification patch provenance

Status is F-259 candidate. JPEG XL JPEG Recompression qualification is open.

- Package `jxl-image` 0.13.0 under MIT OR Apache-2.0.
- Archive https://crates.io/api/v1/crates/jxl-image/0.13.0/download
- Repository https://github.com/tirr-c/jxl-oxide
- VCS revision `1d4e4289737cfbc5b616835e559fd3f453f81a89`.
- Published archive SHA-256 `c5f752d62577c702a94dbbce4045caf08cb58639e8a4d56464b40ecf33ffe565`.
- Verified the cached archive against the original lock before extracting
  its nine files. Original inventory SHA-256
  `9d4d5a24336d8d7a6834c8f45bde80fcc292f26bee19b3ff3a4d687acbd6700a`.
- Original MIT notice SHA-256
  `23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3`.
- Original Apache notice SHA-256
  `62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a`.

| File | Published SHA-256 | Candidate SHA-256 |
|------|-------------------|------------------|
| `src/lib.rs` | `462fe73528b76cf621faa00ae973b224cbb4c3c58390cb2297c99140d583a237` | `a4764708a5abc5c66cdff340bc4a293e62654cfefb1bab90b2ac9c6fea3f3c9d` |

The extension reader consumes length fields in the published order and
skips the consecutive payloads as one checked length. Its temporary heap
list is replaced by one integer. Existing callers retain the same
public interface and accepted valid extension semantics.

The reconstruction header validates declared dimensions before image
metadata. It uses the same metadata grammar and refuses any extra channel
before allocating its descriptor or reading its name. The ordinary entry
keeps valid channel metadata and uses a fallible reservation within the
published channel count limit. The published generic parse and default
trait interfaces remain available. There is no unsafe code in the package.
The remaining frame and entropy ownership is still open under F-259.
