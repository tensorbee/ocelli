#!/usr/bin/env bash
set -euo pipefail

hosted=0
if [ "$#" -eq 1 ] && [ "$1" = --hosted-cpu ]; then
  hosted=1
elif [ "$#" -ne 0 ]; then
  echo "usage: workflow-gate.sh [--hosted-cpu]" >&2
  exit 2
fi
if [ "$hosted" -eq 1 ]; then
  export OCELLI_F262_EQUIPPED=0 OCELLI_F254_TIER=C OCELLI_F258_TIER=C
  export OCELLI_F262_MPEG2_FIXTURE_MODE=portable-generated
else
  export OCELLI_F254_TIER="${OCELLI_F254_TIER:-A}"
fi

repo=$(cd -- "$(dirname -- "$0")/../../../.." && pwd)
cd "$repo"
harness=examples/folder-viewer/tests/browser
python=${OCELLI_PYTHON:-$repo/.venv/bin/python}
tree=$(git write-tree)

# F-310. Equipped mode observes native video from the release viewer itself
# and checks it against native-video-hosts.json, so the profile is derived
# from the product and no environment variable can add a backend.
profile=portable
if [ "${OCELLI_F262_EQUIPPED:-0}" = 1 ]; then
  capability_viewer=$(node --input-type=module -e '
    import { ensureViewerBinary } from "./tools/bench/src/viewer_work.mjs";
    process.stdout.write(await ensureViewerBinary("release", true));
  ')
  capability=$(node "$harness/native-video-capability.mjs" --viewer "$capability_viewer")
  profile=$(printf '%s' "$capability" | node -e '
    let text = ""; process.stdin.on("data", piece => { text += piece; });
    process.stdin.on("end", () => process.stdout.write(JSON.parse(text).profile));
  ')
fi
export OCELLI_F262_PROFILE="$profile"
node "$harness/workflow-coverage.mjs" --profile "$profile" --preflight

# Build what the gate consumes before its first consumer. The receipt tests
# below import the folder viewer's document writer, which loads the built
# @ocelli/core, and a fresh checkout has no build until this step makes one.
# The case chain uses these same standing build commands and checks the
# resulting bytes.
bin/ocelli.sh viewer-browser-prepare
if [ "$profile" = equipped-native ]; then
  bin/ocelli.sh wasm-video
fi

# Check the fixture and receipt rejection paths before starting the browser.
node --test "$harness"/*.test.mjs
"$python" -B "$harness/workflow-commands-test.py"

# F-301. The packaged stack workers and the stack view on real glue in
# Chromium, on the render and decode modules and @ocelli/core the prepare
# step built. Both scopes run every row. The --cine driver is the
# operator's measurement and is not a gate row.
node packages/core/browser/stack.mjs
for mode in --dpr --dpr-change --session-clear --memory; do
  node packages/core/browser/stack.mjs "$mode"
done

# F-304. The packed tarballs in an app outside the workspace, synthetic frames hosted, the real CT locally.
node packages/core/browser/stack-consumer.mjs "$(if [ "$hosted" -eq 1 ]; then echo --floor; else echo --corpus; fi)"

evidence=$(mktemp -d "${TMPDIR:-/tmp}/ocelli-viewer-workflows.XXXXXXXX")
printf 'Viewer workflow evidence is in %s\n' "$evidence"

# Hash the built product before the first observed command.
viewer=$(node --input-type=module -e '
  import { ensureViewerBinary } from "./tools/bench/src/viewer_work.mjs";
  process.stdout.write(await ensureViewerBinary("release", true));
')
sha256() {
  "$python" -c 'import hashlib,sys; f=open(sys.argv[1],"rb"); print(hashlib.file_digest(f,"sha256").hexdigest())' "$1"
}
node "$harness/workflow-product.mjs" "$tree" "$viewer" "$profile" > "$evidence/product-before.json"
capture_args=(--all-named --profile "$profile")
inventory_flag=--inventory
if [ "$hosted" -eq 1 ]; then
  capture_args+=(--hosted-cpu)
  inventory_flag=--inventory-hosted
fi
if [ "$profile" != portable ]; then
  fixture_mode=${OCELLI_F262_MPEG2_FIXTURE_MODE:-approved-corpus}
  test "$fixture_mode" = approved-corpus
else
  fixture_mode=${OCELLI_F262_MPEG2_FIXTURE_MODE:-portable-generated}
fi
case "$fixture_mode" in
  approved-corpus)
    capture_args+=(--mpeg2-fixtures "$repo/corpus/data/synthetic")
    ;;
  portable-generated)
    "$python" -B scripts/mpeg2_scrubber_fixtures.py --out "$evidence/synthetic-inputs"
    capture_args+=(--mpeg2-fixtures "$evidence/synthetic-inputs"
      --mpeg2-fixture-manifest "$evidence/synthetic-inputs/fixture-manifest.json")
    ;;
  *)
    echo "Unknown MPEG-2 fixture authority: $fixture_mode" >&2
    exit 2
    ;;
esac
if [ "$profile" != portable ]; then
  printf '%s\n' "$capability" > "$evidence/native-video-record.json"
  capture_args+=(--native-video-record "$evidence/native-video-record.json"
    --native-video-record-sha256 "$(sha256 "$evidence/native-video-record.json")"
    --chrome-version "${OCELLI_F262_CHROME_VERSION:?required for equipped profile}")
fi
if [ "$profile" = equipped-native ]; then
  launcher="$harness/launch-native-preflight.mjs"
  capture_args+=(--video-corpus "$repo/corpus/data" --native-preflight "$launcher"
    --native-preflight-sha256 "$(sha256 "$launcher")")
fi

capture_result=0
"$python" -B "$harness/standing-capture.py" capture --repo "$repo" --tree "$tree" \
  --viewer "$viewer" --out "$evidence/standing" \
  --before-proof "$evidence/product-before.json" --before-sha256 "$(sha256 "$evidence/product-before.json")" \
  "${capture_args[@]}" || capture_result=$?

if [ -f "$evidence/standing/gate.direct.json" ]; then
  node "$harness/workflow-product.mjs" "$tree" "$viewer" "$profile" > "$evidence/product-after.json"
  seal_result=0
  "$python" -B "$harness/standing-capture.py" seal --out "$evidence/standing" \
    --after-proof "$evidence/product-after.json" --after-sha256 "$(sha256 "$evidence/product-after.json")" || seal_result=$?
else
  seal_result=1
fi
if [ "$capture_result" -ne 0 ]; then
  if [ -f "$evidence/standing/gate.log" ]; then
    tail -30 "$evidence/standing/gate.log" >&2
  fi
  exit "$capture_result"
fi
test "$seal_result" -eq 0

node "$harness/assemble-workflow-proof.mjs" "$evidence/standing" "$evidence/proof.json"
node "$harness/workflow-coverage.mjs" --profile "$profile" "$inventory_flag" "$evidence/proof.json" "$(sha256 "$evidence/proof.json")" "$viewer"

# F-310. Only after the inventory passes, the sealed capability record for
# this tree, which the gate summary and verify_ledger.py record read.
if [ "$profile" != portable ]; then
  mkdir -p target/viewer-browser
  record_temporary=$(mktemp target/viewer-browser/.capability.XXXXXXXX)
  "$python" -B -c '
import json, sys
receipt = json.load(open(sys.argv[1]))
body = {"schema": "ocelli-viewer-capability-tree-v1", "tree": sys.argv[2],
        "nativeVideo": receipt["equippedHost"]["record"]}
json.dump(body, sys.stdout, indent=2)
print()
' "$evidence/standing/standing-receipt.json" "$tree" > "$record_temporary"
  mv -f "$record_temporary" "target/viewer-browser/capability-$tree.json"
fi
