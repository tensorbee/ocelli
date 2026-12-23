// The browser suites' shared GPU realm values, review N1 of F-253 slice 5
// pass 1: the launch args and the worker-realm adapter counter lived as
// identical copies in mpr.mjs and slab.mjs and could drift. One module
// exports them, both suites import it, and each still runs on its own.

/** Select the native browser backend on macOS and Linux. */
const GPU_BACKEND = process.platform === "darwin"
  ? ["--enable-features=WebGPU", "--use-angle=metal"]
  : process.platform === "linux"
    ? ["--enable-features=Vulkan,WebGPU", "--use-angle=vulkan"]
    : ["--enable-features=WebGPU"];
export const GPU_ARGS = ["--enable-unsafe-webgpu", ...GPU_BACKEND, "--ignore-gpu-blocklist"];

/** Keep equipped macOS runs off the desktop. Linux needs a window for its physical adapter. */
export function browserWindowOptions(equipped) {
  return {
    ...(equipped && { channel: "chrome" }),
    headless: !equipped || process.platform !== "linux",
  };
}

/** Both GPU APIs are unavailable in the dedicated tier C rows. */
export const TIER_C_ARGS = ["--disable-features=WebGPU", "--disable-webgl"];

/**
 * The worker-realm GPU counter, mpr.mjs's own prefix: every
 * `GPU.requestAdapter` and `GPUAdapter.requestDevice` in the volume
 * worker reports one console line, `[gpucount] ...`, so the tier rows key
 * on the counted adapter results, never on the bind reply they test. The
 * prefix's first line names the realm, `installed` when `navigator.gpu`
 * and `GPU` exist and `absent` when they do not. A realm the prefix never
 * instrumented prints no line at all, so the rows demand the marker and
 * an uninstrumented realm is red, rather than reading as a null adapter,
 * the D1 pass 5 and N1 pass 6 rulings.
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
