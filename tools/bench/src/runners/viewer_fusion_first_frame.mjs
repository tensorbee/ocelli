import { runFusion } from "../viewer_fusion_work.mjs";

export const id = "viewer.fusion_first_frame";

export async function run(options) {
  return runFusion("first", options);
}
