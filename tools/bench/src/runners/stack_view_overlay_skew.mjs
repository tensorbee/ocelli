// The stack_view.overlay_skew runner, F-305 AC6.
//
// The driver is `node packages/core/browser/stack.mjs --overlay-skew`, which
// pans one 4 by 2 frame across 200 CSS pixels in 60 animation frames under a
// red bar moved only from onView, records the screencast, and measures the
// signed offset between the bar and the image edge in every captured frame
// and in a screenshot 100 ms after the last onView.
//
// The recorded value is the largest absolute offset during the drag in
// device pixels, the larger of the largest lead and the largest lag. The
// settled offset is the acceptance criterion and is usually 0, and a zero
// cannot be a baseline, so it is the detail and a gate on the observation
// rather than the value. A settled offset over one device pixel refuses the
// observation. The driver asserts the same bound and exits non-zero, so the
// fold's refusal is the second of two. The captured frame count, the frames
// over one device pixel and how many lead, and the settle time are the
// detail as well. The response to the lead is decided after it is measured.
//
// A figure exists only from the operator's equipped Mac batch. On any other
// host `run` refuses before a browser starts. Run it directly with
// --diagnostic for one headless development run that records nothing:
// node tools/bench/src/runners/stack_view_overlay_skew.mjs --diagnostic

import { diagnoseStackView, entryPoint, measureStackView } from "../stack_view_driver.mjs";

export const id = "stack_view.overlay_skew";
export const MODE = "--overlay-skew";
const SETTLE_MS = 100;
const FRAME_MS = 1000 / 60;

/** One driver record as a value and its detail, or a refusal. */
export function foldOverlaySkew(records) {
  if (records.length !== 1) throw new Error("the overlay skew subject takes one driver run");
  const [record] = records;
  if (!Number.isFinite(record.captureRequestMs) ||
      record.captureRequestMs < SETTLE_MS || record.captureRequestMs >= SETTLE_MS + FRAME_MS) {
    throw new Error(`REFUSED: capture requested at ${record.captureRequestMs} ms, outside the first 60 Hz frame after the ${SETTLE_MS} ms deadline`);
  }
  if (record.settled === null || !Number.isFinite(record.settled)) {
    throw new Error("the settled screenshot showed no image edge and bar, so no offset was measured");
  }
  if (record.settled > 1) {
    throw new Error(
      `REFUSED: the offset 100 ms after the last onView is ${record.settled} ` +
        "device px, over the one device pixel the acceptance criterion allows",
    );
  }
  if (!(record.captured > 0)) {
    throw new Error("the screencast captured no measurable frame during the drag");
  }
  for (const field of ["lead", "lag"]) {
    if (!Number.isFinite(record[field])) {
      throw new Error(`the overlay record's ${field} is ${JSON.stringify(record[field])}, not a number`);
    }
  }
  return {
    value: Math.max(Math.abs(record.lead), Math.abs(record.lag)),
    detail: {
      statistic: "the largest absolute offset during the drag, the larger of the largest lead and the largest lag",
      device_pixel_ratio: record.ratio,
      settled_device_px: record.settled,
      settled_signed_device_px: record.settledSigned,
      captured_frames: record.captured,
      frames_over_one_device_px: record.over,
      frames_over_one_ahead: record.ahead,
      largest_lead_device_px: record.lead,
      largest_lag_device_px: record.lag,
      last_set_display_to_last_on_view_ms: record.settleMs,
      capture_request_after_on_view_ms: record.captureRequestMs,
    },
  };
}

export async function run(options = {}) {
  return measureStackView(id, MODE, foldOverlaySkew, options);
}

export async function diagnose() {
  return diagnoseStackView(id, MODE, foldOverlaySkew);
}

entryPoint(import.meta.url, run, diagnose);
