import { runFusion } from "../viewer_fusion_work.mjs";

export const id = "viewer.fusion_opacity_step";

export async function run(options) {
  return runFusion("opacity", options);
}
