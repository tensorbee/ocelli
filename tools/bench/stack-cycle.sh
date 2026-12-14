#!/usr/bin/env bash
# Run from the Ocelli root on the equipped workstation. One build per cycle.
set -euo pipefail
app=${1:?supply the trial checkout}
out=${2:?supply a fresh output directory}
mode=${3:-full}
: "${OCELLI_F262_CHROME_VERSION:?set the approved version}"
[[ ${OCELLI_F262_EQUIPPED:-} == 1 && ( $mode == full || $mode == single ) ]] || exit 2
if [[ $mode == full ]]; then
  [[ -d ${4:?original DPR 1 batch} && -d ${5:?original DPR 2 batch} ]] || exit 2
fi
mkdir "$out"
step() {
  local name=$1
  shift
  printf '%q ' "$@" >>"$out/commands"
  printf '\n' >>"$out/commands"
  echo "Running $name"
  local code=0
  "$@" >"$out/$name.log" 2>&1 || code=$?
  echo "$name $code" >>"$out/status"
  if (( code )); then tail -20 "$out/$name.log"; exit "$code"; fi
}
step unit node --test tools/bench/tests/stack_trial_test.mjs
step render bin/ocelli.sh test ocelli-render --test cpu
step session bin/ocelli.sh test ocelli-wasm --lib
step workers npx vitest run packages/core/src/stack-view.test.ts packages/core/src/stack-render.worker.test.ts
step build node tools/bench/src/build_stack_trial.mjs "$app" "$out/build"
trial=(node tools/bench/src/stack_trial.mjs --app "$app" --candidate "$out/build/app_dist")
step single1 "${trial[@]}" --single --matched --out "$out/single1"
if [[ $mode == full ]]; then
  step single2 "${trial[@]}" --single --out "$out/single2"
  step cine1 "${trial[@]}" --matched --out "$out/cine1" --baseline "$4"
  step cine2 "${trial[@]}" --out "$out/cine2" --baseline "$5"
  step packaged bin/ocelli.sh bench --compare stack_view.cine_rate stack_view.worker_memory stack_view.overlay_skew --out "$out/packaged"
fi
step summary node tools/bench/src/stack_summary.mjs "$out" "$mode" "${4:-}" "${5:-}"
mv "$out/summary.log" "$out/summary.csv"
cat "$out/summary.csv"
