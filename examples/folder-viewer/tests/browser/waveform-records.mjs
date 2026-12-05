// Shared synthetic waveform record builders for the F-265 browser tests and
// the F-288 oracle ECG comparison driver. Side-effect free: importing this
// module starts no viewer, opens no browser and writes no file. It exists so
// the oracle driver builds the SAME record bytes the browser tests assert
// against, instead of a second copy that can drift.
//
// The builder bodies moved here unchanged from waveform.mjs (the trace and
// caliper records the plan names R1 and R2) and waveform-refusals.mjs (the
// parameterised builder behind R0 and R3 to R10, and the refusal case list).
import { Buffer } from 'node:buffer';
import { pathToFileURL, fileURLToPath } from 'node:url';

// Resolved the way the two test files resolve their other imports, through
// F265_REPO, so the records module and its importers always reach the same
// viewer_work.mjs.
const root = process.env.F265_REPO || fileURLToPath(new URL('../../../../', import.meta.url));
const { longEl, shortEl } = await import(pathToFileURL(root + '/tools/bench/src/viewer_work.mjs'));

function text(value, nul = false) {
  return Buffer.from(value.length % 2 ? value + (nul ? '\0' : ' ') : value, 'ascii');
}
export function u16(value) { const bytes = Buffer.alloc(2); bytes.writeUInt16LE(value); return bytes; }
export function u32(value) { const bytes = Buffer.alloc(4); bytes.writeUInt32LE(value); return bytes; }
export function el(group, element, vr, value) {
  return shortEl(group, element, vr, typeof value === 'string' ? text(value, vr === 'UI') : value);
}
export function sequence(group, element, items) {
  return longEl(group, element, 'SQ', Buffer.concat(items.map(value => {
    const header = Buffer.alloc(8);
    header.writeUInt16LE(0xfffe); header.writeUInt16LE(0xe000, 2); header.writeUInt32LE(value.length, 4);
    return Buffer.concat([header, value]);
  })));
}
export { longEl };

export function file(sop, uid, fields) {
  const meta = Buffer.concat([longEl(2, 1, 'OB', Buffer.from([0, 1])), el(2, 2, 'UI', sop), el(2, 3, 'UI', uid), el(2, 0x10, 'UI', '1.2.840.10008.1.2.1'), el(2, 0x12, 'UI', '2.25.265')]);
  return Buffer.concat([Buffer.alloc(128), Buffer.from('DICM'), el(2, 0, 'UL', u32(meta.length)), meta, el(8, 0x16, 'UI', sop), el(8, 0x18, 'UI', uid), el(0x20, 0xd, 'UI', '2.25.265001'), ...fields]);
}

// The R1 (caliper false) and R2 (caliper true) records of the F-288 plan.
export function traceWaveform(caliper = false) {
  const channels = ['I', 'II', 'III'].map(label => Buffer.concat([
    el(0x3a, 0x203, 'SH', label), el(0x3a, 0x21a, 'US', u16(16)),
    el(0x3a, 0x210, 'DS', caliper ? '0.002' : '0.001'), el(0x3a, 0x212, 'DS', '1'), el(0x3a, 0x213, 'DS', caliper ? '-1.5' : '0'),
    sequence(0x3a, 0x211, [el(8, 0x100, 'SH', 'mV')])
  ]));
  // Approved C.10.9 interpretation: stored * sensitivity * correction + baseline.
  // Stored0/500/1000 ->0/.5/1 mV, or0/500/1000 uV on the shared lane scale.
  // With lane height h, group range1000, baseline at lane bottom and
  // h/(1000*1.25) px/uV, the .5mV plateau is at laneTop + .6h.
  const data = Buffer.alloc(501 * 3 * 2);
  for (let i = 0; i < 501; i++) for (let c = 0; c < 3; c++) data.writeInt16LE(caliper ? (i === 0 ? 1000 : 0) : (i === 0 ? 0 : i === 500 ? 1000 : 500), (i * 3 + c) * 2);
  const group = Buffer.concat([el(0x3a, 5, 'US', u16(3)), el(0x3a, 0x10, 'UL', u32(501)), el(0x3a, 0x1a, 'DS', '500'), el(0x3a, 0x20, 'SH', 'synthetic'), sequence(0x3a, 0x200, channels), el(0x5400, 0x1004, 'US', u16(16)), el(0x5400, 0x1006, 'CS', 'SS'), longEl(0x5400, 0x1010, 'OW', data)]);
  return file('1.2.840.10008.5.1.4.1.1.9.1.2', caliper ? '2.25.265004' : '2.25.265003', [el(8, 0x60, 'CS', 'ECG'), el(8, 0x103e, 'LO', caliper ? 'Caliper synthetic' : 'Trace synthetic'), el(0x20, 0xe, 'UI', caliper ? '2.25.265005' : '2.25.265002'), sequence(0x5400, 0x100, [group])]);
}

// The R0 base record (index 0, no options) and, with the case options, R3 to
// R10 of the F-288 plan.
export function waveform(index, title, options = {}) {
  const sop = options.sop || '1.2.840.10008.5.1.4.1.1.9.1.2';
  const uid = '2.25.265600' + index;
  const meta = Buffer.concat([longEl(2, 1, 'OB', Buffer.from([0, 1])), el(2, 2, 'UI', sop),
    el(2, 3, 'UI', uid), el(2, 0x10, 'UI', '1.2.840.10008.1.2.1'), el(2, 0x12, 'UI', '2.25.265')]);
  const definitions = ['I', 'II', 'III'].map(label => Buffer.concat([
    el(0x3a, 0x203, 'SH', label), el(0x3a, 0x21a, 'US', u16(options.bits || 16)),
    el(0x3a, 0x210, 'DS', '0.001'), el(0x3a, 0x212, 'DS', '1'), el(0x3a, 0x213, 'DS', '0'),
    sequence(0x3a, 0x211, [Buffer.concat([el(8, 0x100, 'SH', 'mV'), el(8, 0x102, 'SH', 'UCUM'), el(8, 0x104, 'LO', 'millivolt')])]),
    ...(options.bothSkews ? [el(0x3a, 0x214, 'DS', '0'), el(0x3a, 0x215, 'DS', '0')] : [])
  ]));
  // PS3.3 C.10.9.1.7: 501 samples, 3 channels, one SS16 word each.
  // Required length = 501 * 3 * 2 = 3006 bytes. Keep malformed OW even.
  const data = Buffer.alloc(3006 + (options.extraBytes || 0));
  for (let sample = 0; sample < 501; sample++) for (let lane = 0; lane < 3; lane++) {
    const offset = 2 * (sample * 3 + lane);
    if (offset + 2 <= data.length) data.writeInt16LE(sample === 0 ? 0 : sample === 500 ? 1000 : 500, offset);
  }
  const group = Buffer.concat([el(0x3a, 5, 'US', u16(3)), el(0x3a, 0x10, 'UL', u32(501)),
    el(0x3a, 0x1a, 'DS', '500'), sequence(0x3a, 0x200, definitions),
    el(0x5400, 0x1004, 'US', u16(options.bits || 16)), el(0x5400, 0x1006, 'CS', 'SS'),
    longEl(0x5400, 0x1010, 'OW', data)]);
  return Buffer.concat([Buffer.alloc(128), Buffer.from('DICM'), el(2, 0, 'UL', u32(meta.length)), meta,
    el(8, 0x16, 'UI', sop), el(8, 0x18, 'UI', uid), el(8, 0x60, 'CS', 'ECG'), el(8, 0x103e, 'LO', title),
    el(0x20, 0xd, 'UI', '2.25.265600'), el(0x20, 0xe, 'UI', '2.25.265610' + index),
    sequence(0x5400, 0x100, Array.from({ length: options.groups ?? 1 }, () => group))]);
}

export const refusalCases = [
  { title: 'Truncated samples', code: 'waveform-truncated', options: { extraBytes: -2 } },
  { title: 'Extra samples', code: 'waveform-extra', options: { extraBytes: 2 } },
  { title: 'Zero groups', code: 'waveform-groups', options: { groups: 0 } },
  { title: 'Two groups', code: 'waveform-groups', options: { groups: 2 } },
  { title: 'Both skew forms', code: 'waveform-skew', options: { bothSkews: true } },
  { title: 'Respiratory class', code: 'waveform-class', options: { sop: '1.2.840.10008.5.1.4.1.1.9.6.1' } },
  { title: 'General thirty two bit class', code: 'waveform-class', options: { sop: '1.2.840.10008.5.1.4.1.1.9.1.4' } },
  { title: 'Unsupported sample width', code: 'waveform-interpretation', options: { bits: 32 } }
];
