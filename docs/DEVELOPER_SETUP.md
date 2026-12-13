# Developer setup

Everything runs natively. There is no container, because Ocelli needs a real
GPU for WebGPU and a real browser for the differential oracle, and a container
gives it neither.

## Prerequisites

| Tool | Version | Why |
|------|---------|-----|
| Rust | **1.97.1** | Pinned in `rust-toolchain.toml`. `rustup` picks it up |
| `wasm32-unknown-unknown` | | The wasm target, installed by the toolchain file |
| wasm-pack | 0.15+ | Builds `crates/ocelli-wasm` |
| Node | 24+ | The TypeScript workspaces |
| Python | 3.12+ | The guard scripts, and corpus and fixture work |
| uv | 0.11+ | Creates the locked repository-local Python environment |
| cargo-deny | 0.19.0 | The Rust half of the licence gate |
| A WebGPU-capable browser | | Chrome or Edge. Required for the oracle |

Install the native tools for your platform, then install the shared
toolchain and locked dependencies from the repository root.

```bash
# Ubuntu
sudo apt-get update
sudo apt-get install build-essential pkg-config git curl lsof procps ffmpeg dcmtk libopenjp2-tools

# macOS
brew install ffmpeg dcmtk openjpeg
```

```bash
rustup toolchain install 1.97.1
cargo install wasm-pack
cargo install cargo-deny --version 0.19.0 --locked
uv sync --locked
npm ci
```

`dcmtk` helps with corpus triage. See the `dicom-tooling` skill.

## First run

```bash
git config core.hooksPath .githooks    # once per clone. Not optional
bin/ocelli.sh gate --floor             # everything that needs no GPU
```

**Enable the hooks.** They are what refuse a staged DICOM and what write the
provenance trailer. A clone without them can commit patient data and can push
a head CI will reject.

## The specification and delivery plan

`docs/hld/`, `docs/sprints/BACKLOG.md`, `docs/sprints/SPRINT_PLAN.md` and
`docs/sprints/allocation.json` are the authoritative project sources. They were
sanitized and converted to tracked repository formats during bootstrap. A clone
does not need the original DOCX, XLSX or private redaction rules.

Changes to the HLD go through a reviewed design plan and a declared deviation
where implementation departs from the specification. Backlog, sprint plan and
allocation changes must keep `backlog` and `deviations` gates green.

## The corpus

The bytes live under ignored `corpus/data`. See `corpus/README.md`.

```bash
uv run scripts/populate_corpus.py
```

Until it exists, `/verify` records `corpus=absent` honestly. That is permitted
during early development and refused at `/release`.

## Shipped binary notices

`THIRD_PARTY_LICENSES` is generated from `Cargo.lock` and the pinned texts in
`ci/notices/`. After a lockfile change, or after the channel in
`rust-toolchain.toml` changes, install the matching docs and regenerate.

```bash
rustup component add rust-docs
python3 scripts/licence_check.py --write binaries
```

A crate whose package ships no licence file takes a pin. Copy the upstream
file into `ci/notices/crates/<name>-<version>/` and record its path, URL and
sha256 in `ci/notices/sources.toml`. The URL names the package's published
commit. An earlier notice is a separate row, and its `commit` field is the
commit the shipped sentence names. Gate time reads those files and checks
each sha256. It does not fetch. A crate pin's commit is checked offline
against `.cargo_vcs_info.json` in the registry cache.

When a pin is added, re-fetch it and compare the bytes before relying on
the copy.

```bash
python3 scripts/licence_check.py verify-upstream
```

That command reads every crate pin and every earlier pin from its recorded
URL at its recorded commit and compares the bytes with the pinned file. It
refuses a difference. It refuses a missing file, including an earlier row
pointed at a commit that has no `LICENSE.txt`. It is not part of
`gate licences` or any other floor gate.

## The gates

Set up [equipped viewer verification](../.claude/WORKFLOW.md#equipped-viewer-verification)
before running the sprint or release profile.

```bash
bin/ocelli.sh gate --list     # what each one covers, and which needs a GPU
bin/ocelli.sh gate --floor    # what CI runs
bin/ocelli.sh gate --all      # everything, including corpus and oracle
```

## Equipped verification on Linux or macOS

Install the local browser dependencies and the approved Chrome stable build.
On Ubuntu, use Playwright's `install-deps chromium` if browser system
libraries are missing. Run the equipped checks in a graphical desktop
session with a physical GPU, the approved corpus and the browser version
approved for the sprint. On Linux, `google-chrome --version` shows the
installed version.

```bash
npm ci --prefix tools/oracle
npm ci --prefix tools/bench
(cd tools/oracle && npx playwright install chromium)
uv run scripts/populate_corpus.py
bin/ocelli.sh corpus
```

In that session, export `OCELLI_F262_EQUIPPED=1` and set
`OCELLI_F262_CHROME_VERSION` to the approved four-part version. Follow
[/verify](../.claude/commands/verify.md) for staging and recording the
sprint or release profile, including the comparison report. Keep the
release module and approved Chrome settings for headed stack measurements.
The [workflow](../.claude/WORKFLOW.md#equipped-viewer-verification) defines
the evidence for native video on each platform.

## Running the example viewer

```bash
npm run dev                   # the folder viewer, the showcase, through bin/folder-viewer-dev.mjs
```

The launcher builds `@ocelli/core`, selects the native folder viewer binary
from cargo's compiler-artifact output and runs it. The backend prints its own
address and serves the page. The
earlier React Vite demo keeps its own entry:

```bash
bin/ocelli.sh wasm            # produces crates/ocelli-wasm/pkg
npm run dev:boundary-demo     # http://localhost:5173
```

A clean clone has no built core, so the boundary demo starts in its "core not
built"
state rather than failing. That is deliberate. The same holds for
`npm run build`, and its output depends on whether `crates/ocelli-wasm/pkg`
exists when it runs. With the pkg it bundles the wasm as its own files.
Without it the worker keeps a runtime import and reports the core as not
built. Run `bin/ocelli.sh wasm` before the build, not after, for the bundled
form. `docs/lld/typescript-packaging.md` has the detail. The boundary demo
also starts the loopback frame-open helper on `127.0.0.1`. The Frame open
section uses it.

## Why some things are the way they are

**Why no container.** WebGPU needs a real device. The oracle needs a real
browser. Containerising the Rust half alone would give two build trees, two
toolchain installs and a split mental model, for parity on the half that was
never the problem.

**Why the toolchain is pinned exactly.** `wgpu` is pinned exactly too, for the
reason in HLD section 15.2: agents reliably emit wgpu 0.19-era pipeline code,
and a caret range lets that compile against something subtly different from
what the shader expects. A floating toolchain reintroduces the same class of
surprise from below.

**Why `cargo check` and not `cargo build`.** The release profile is
`opt-level = "z"` with fat LTO and one codegen unit, which is slow on purpose
and only meaningful when measuring size. Iterate with `check`.

**Why the wasm module is not committed.** It is a build artefact, it is several
megabytes, and a stale one in the tree is worse than none: the boundary demo
would show a core that is not the one the source builds.

## Troubleshooting

**`cargo` wants the network and you have none.** The workspace pins real
dependencies now, and `grep -c '^\[\[package\]\]' Cargo.lock` counts what the
lockfile resolves to, so `--offline` only works from a warm cache. Run `cargo
fetch` once with a network, after which `cargo check --workspace --offline`
works.

**The oracle says it is not installed.** It is built by F-010. Nothing else in
the port should start before it works (`docs/hld/25-first-ten-files.md`).

**A gate fails and you did not touch that area.** Check whether it was red
before your change: run the same gate against the sprint base in a throwaway
worktree and compare failures by name. Do not assume.

**`git push` is refused.** The head carries no verification evidence. Run
`bin/ocelli.sh gate --all`, then commit again so the commit-msg hook can write
the trailer. See `docs/hld/DEVIATIONS.md` D-04 for why this exists.
