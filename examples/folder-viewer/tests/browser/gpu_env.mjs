// The browser suites' shared GPU realm values, review N1 of F-253 slice 5
// pass 1: the launch args and the worker-realm adapter counter lived as
// identical copies in mpr.mjs and slab.mjs and could drift. One module
// exports them, both suites import it, and each still runs on its own.

/** The GPU row launch args: a realm whose worker resolves an adapter. */
export const GPU_ARGS = ["--enable-unsafe-webgpu", "--enable-features=WebGPU", "--use-angle=metal", "--ignore-gpu-blocklist"];

/** The tier C row launch args: a realm whose worker realm has no WebGPU. */
export const TIER_C_ARGS = ["--disable-features=WebGPU"];

/**
 * The worker-realm GPU counter, mpr.mjs's own prefix: every
 * `GPU.requestAdapter` and `GPUAdapter.requestDevice` in the volume
 * worker reports one console line, `[gpucount] ...`, so the tier rows key
 * on the counted adapter results, never on the bind reply they test.
 */
export const GPU_COUNT_WRAP = `
(() => {
  const say = (line) => console.log("[gpucount] " + line);
  if (!self.navigator.gpu || !self.GPU) { say("absent"); return; }
  say("installed");
  let adapters = 0;
  const GA = self.GPU.prototype.requestAdapter;
  self.GPU.prototype.requestAdapter = async function (...args) {
    const adapter = await GA.apply(this, args);
    adapters += 1;
    say("adapter " + adapters + (adapter ? " resolved" : " null"));
    return adapter;
  };
  const RD = self.GPUAdapter.prototype.requestDevice;
  self.GPUAdapter.prototype.requestDevice = async function (descriptor) {
    try {
      const device = await RD.call(this, descriptor);
      say("device ok " + ((descriptor && descriptor.label) || ""));
      return device;
    } catch (error) {
      say("device FAILED " + String(error).slice(0, 80));
      throw error;
    }
  };
})();
`;
