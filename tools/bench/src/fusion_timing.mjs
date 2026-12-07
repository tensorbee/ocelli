import { median } from "./viewer_work.mjs";

export const pages = 5;
export const opacitySequence = Array.from({ length: 12 }, (_, index) => index % 2 === 0 ? 0.5 : 0.25);

export function recordOf(sample, requestedTier, expected) {
  const { request, reply } = sample;
  let reason = sample.reason ?? null;
  if (!reason && sample.tier !== requestedTier) reason = "wrong-tier";
  if (!reason && (!request || !reply || request.kind !== "fusion" || reply.kind !== "fusionFacts" ||
      !sample.applied || reply.ok !== true || reply.ready !== true || request.id !== reply.id)) reason = "unapplied";
  if (!reason && (request.viewport !== expected.viewport || request.generation !== expected.generation ||
      request.back.residencyId !== expected.back || request.front.residencyId !== expected.front ||
      request.mode !== 0 || request.index !== 1 || request.extent !== undefined ||
      request.serial !== reply.serial || request.generation !== reply.generation ||
      request.viewport !== reply.viewport || request.mode !== reply.mode || request.index !== reply.index ||
      !["back", "front"].every((side) => request[side].series === reply[side]?.series &&
        request[side].residencyId === reply[side]?.residencyId))) reason = "wrong-draw";
  if (!reason && (sample.extent?.[0] !== expected.extent[0] || sample.extent?.[1] !== expected.extent[1] ||
      reply.rect?.[2] !== 2 * reply.rect?.[3])) reason = "wrong-extent";
  if (!reason && expected.opacity !== undefined &&
      (request.front.opacity !== expected.opacity || sample.opacity !== expected.opacity ||
       reply.sampleUploads !== expected.uploads)) reason = "wrong-opacity-step";
  if (!reason && (!Number.isFinite(sample.durationMs) || sample.durationMs < 0)) reason = "missing-span";
  return { ...sample, valid: reason === null, reason };
}

export function summarize(tier, groups, mode) {
  const attempts = groups.flat();
  const expected = pages * (mode === "first" ? 1 : opacitySequence.length);
  const serialPages = groups.length === pages && groups.every((group) =>
    group.length === (mode === "first" ? 1 : opacitySequence.length) &&
    group.every((sample, index) => index === 0 || sample.request?.id > group[index - 1].request?.id));
  const extentsMatch = attempts.length > 0 && attempts.every(({ extent }) =>
    extent?.[0] === attempts[0].extent?.[0] && extent?.[1] === attempts[0].extent?.[1]);
  const valid = attempts.filter((sample) => sample.valid);
  const qualified = serialPages && extentsMatch && valid.length === expected;
  return {
    tier, mode, pages: groups.length, expected, invalid: attempts.length - valid.length,
    missing: Math.max(0, expected - attempts.length),
    attempts, qualified, value: qualified ? median(valid.map((sample) => sample.durationMs)) : null,
  };
}
