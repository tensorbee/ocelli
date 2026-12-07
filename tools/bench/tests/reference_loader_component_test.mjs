import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { Buffer } from 'node:buffer';
import { dirname, join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { longEl, mono16Part10, shortEl } from '../src/viewer_work.mjs';

const require = createRequire(new URL('../../oracle/package.json', import.meta.url));
const parser = require('dicom-parser');

const u16 = (v) => new Uint8Array([v & 0xff, (v >> 8) & 0xff]);
const ascii = (s) => Uint8Array.from([...s].map((c) => c.charCodeAt(0)));
function makeFixture({ modality = 'CT', stored = 16, representation = 1, slope = '0.5 ' } = {}) {
  const parts = [
    ['x00080060', 'CS', ascii(modality)],
    ['x00280004', 'CS', ascii('MONOCHROME2 ')],
    ['x00280002', 'US', u16(1)],
    ['x00280010', 'US', u16(1)],
    ['x00280011', 'US', u16(3)],
    ['x00280100', 'US', u16(16)],
    ['x00280101', 'US', u16(stored)],
    ['x00280102', 'US', u16(stored - 1)],
    ['x00280103', 'US', u16(representation)],
    ['x00281053', 'DS', ascii(slope)],
    ['x00281052', 'DS', ascii('0 ')],
    ['x00281050', 'DS', ascii('1 ')],
    ['x00281051', 'DS', ascii('3 ')],
    ['x00281056', 'CS', ascii('LINEAR')]
  ];
  const elements = {};
  let cursor = 0;
  for (const [tag, vr, bytes] of parts) {
    elements[tag] = { vr, dataOffset: cursor, length: bytes.length };
    cursor += bytes.length;
  }
  const padded = new ArrayBuffer(cursor + 4);
  const payload = new Uint8Array(cursor);
  let o = 0;
  for (const [, , bytes] of parts) { payload.set(bytes, o); o += bytes.length; }
  new Uint8Array(padded, 4).set(payload);
  const byteView = new Uint8Array(padded, 4);
  const dataSet = new parser.DataSet(parser.littleEndianByteArrayParser, byteView, elements);
  return { dataSet, byteView };
}

function makeImage({ stored = 16, representation = 1, slope = 0.5 } = {}) {
  return {
    imageFrame: {
      samplesPerPixel: 1,
      photometricInterpretation: 'MONOCHROME2',
      rows: 1,
      columns: 3,
      bitsAllocated: 16,
      bitsStored: stored,
      pixelRepresentation: representation
    },
    rows: 1,
    columns: 3,
    color: false,
    rgba: false,
    invert: false,
    slope,
    intercept: 0,
    windowCenter: 1,
    windowWidth: 3,
    voiLUTFunction: 'LINEAR'
  };
}

function makeCore(useCPU, { modality = 'CT', stored = 16, representation = 1, slope = 0.5 } = {}) {
  return {
    Enums: {
      MetadataModules: {
        GENERAL_SERIES: 'GENERAL_SERIES',
        IMAGE_PIXEL: 'IMAGE_PIXEL',
        VOI_LUT: 'VOI_LUT'
      }
    },
    metaData: {
      get(type) {
        if (type === 'GENERAL_SERIES') return { modality };
        if (type === 'IMAGE_PIXEL') {
          return {
            samplesPerPixel: 1, rows: 1, columns: 3, bitsAllocated: 16,
            bitsStored: stored, highBit: stored - 1, pixelRepresentation: representation,
            photometricInterpretation: 'MONOCHROME2'
          };
        }
        return { windowCenter: [1], windowWidth: [3], voiLUTFunction: ['LINEAR'] };
      }
    },
    utilities: {
      getScalingParameters() {
        return { modality, rescaleSlope: slope, rescaleIntercept: 0 };
      }
    },
    getShouldUseCPURendering: () => useCPU
  };
}

function makeLoader(dataSet) {
  return {
    wadouri: {
      parseImageId() {
        return { scheme: 'dicomfile', url: '0', frame: undefined, pixelDataFrame: undefined };
      },
      dataSetCacheManager: {
        get() { return dataSet; }
      }
    }
  };
}


test('installReferenceLoader registration positive', async () => {
  const m = await import('../../oracle/page/reference_loader.mjs?registration-positive-v1');
  const testCore = makeCore(false);
  const testLoader = makeLoader(makeFixture().dataSet);
  let captured = null;
  testCore.imageLoader = { registerImageLoader: (scheme, handler) => { captured = { scheme, handler }; } };
  testLoader.wadouri.loadImageFromNaturalizedMetadata = () => ({ promise: Promise.resolve({}) });
  assert.equal(m.describeReferenceRuntime(), undefined);
  const installReturn = m.installReferenceLoader({ core: testCore, dicomImageLoader: testLoader });
  assert.equal(installReturn, undefined);
  assert.ok(captured);
  assert.equal(captured.scheme, 'dicomfile');
  assert.equal(typeof captured.handler, 'function');
  assert.deepEqual(m.describeReferenceRuntime(), {
    route_version: 'f273-reference-v1',
    installed: true,
    requested_target: 'Float32Array',
    requested_pre_scale: false
  });
  assert.equal(m.getSuccessfulFacts({}), undefined);
});

test('installReferenceLoader registration failure', async () => {
  const m = await import('../../oracle/page/reference_loader.mjs?registration-failure-v1');
  const testCore = makeCore(false);
  const testLoader = makeLoader(makeFixture().dataSet);
  let notInvoked = true;
  testLoader.wadouri.loadImageFromNaturalizedMetadata = () => { notInvoked = false; return { promise: Promise.resolve({}) }; };
  testCore.imageLoader = {
    registerImageLoader() {
      throw new Error('SYNTHETIC_FOREIGN_DETAIL');
    }
  };
  assert.throws(() => m.installReferenceLoader({ core: testCore, dicomImageLoader: testLoader }), (err) => {
    return err instanceof Error
      && err.message === 'Reference image refused'
      && err.cause === undefined;
  });
  assert.ok(notInvoked);
  assert.equal(m.describeReferenceRuntime(), undefined);
  assert.equal(m.getSuccessfulFacts({}), undefined);
});

test('reference loader positive flow with real scale and minmax utilities', async () => {
  const fs = await import('node:fs');
  const path = await import('node:path');
  const { default: actualScale } = await import(
    fs.realpathSync(path.join(path.dirname(require.resolve('@cornerstonejs/core/package.json')), 'dist/esm/utilities/scaleArray.js'))
  );
  const { default: actualMinMax } = await import(
    fs.realpathSync(path.join(path.dirname(require.resolve('@cornerstonejs/core/package.json')), 'dist/esm/utilities/getMinMax.js'))
  );
  const m = await import('../../oracle/page/reference_loader.mjs?request-positive-v1');
  const view = new Float32Array([0, 1, 2]);
  const testCore = makeCore(false);
  const testLoader = makeLoader(makeFixture().dataSet);
  const image = makeImage();
  let calls = 0;
  testCore.utilities.scaleArray = (a, p) => { calls++; return actualScale(a, p); };
  testCore.utilities.getMinMax = actualMinMax;
  Object.assign(image, {
    dataType: 'Float32Array',
    width: 3,
    height: 1,
    sizeInBytes: 12,
    numberOfComponents: 1,
    getPixelData: () => view,
    voxelManager: { getScalarData: () => view },
  });
  image.imageFrame.pixelData = view;
  image.imageFrame.pixelDataLength = 3;
  let handler;
  testCore.imageLoader = {
    registerImageLoader: (scheme, fn) => {
      assert.equal(scheme, 'dicomfile');
      handler = fn;
    },
  };
  const cancelFn = () => {};
  const decache = () => {};
  let seenOptions;
  testLoader.wadouri.loadImageFromNaturalizedMetadata = (id, options) => {
    assert.equal(id, 'dicomfile:0');
    seenOptions = options;
    return { promise: Promise.resolve(image), cancelFn, decache, custom: 42 };
  };
  m.installReferenceLoader({ core: testCore, dicomImageLoader: testLoader });
  m.describeReferenceRuntime();
  const callerOptions = { targetBuffer: { type: 'Uint16Array' }, preScale: { enabled: true }, priority: 5 };
  const beforeFacts = m.getSuccessfulFacts(image);
  assert.equal(beforeFacts, undefined);
  const immediate = handler('dicomfile:0', callerOptions);
  assert.equal(typeof immediate, 'object');
  assert.equal(immediate instanceof Promise, false);
  assert.equal(immediate.cancelFn, cancelFn);
  assert.equal(immediate.decache, decache);
  assert.equal(immediate.custom, 42);
  assert.equal(callerOptions.targetBuffer.type, 'Uint16Array');
  assert.equal(callerOptions.preScale.enabled, true);
  assert.equal(callerOptions.priority, 5);
  assert.equal(seenOptions.targetBuffer.type, 'Float32Array');
  assert.equal(seenOptions.preScale.enabled, false);
  assert.notEqual(seenOptions, callerOptions);
  assert.notEqual(seenOptions.targetBuffer, callerOptions.targetBuffer);
  assert.notEqual(seenOptions.preScale, callerOptions.preScale);
  const awaited = await immediate.promise;
  assert.equal(awaited, image);
  assert.equal(calls, 1);
  assert.equal(view[0], 0);
  assert.equal(view[1], 0.5);
  assert.equal(view[2], 1);
  assert.equal(image.getPixelData(), view);
  assert.equal(image.voxelManager.getScalarData(), view);
  assert.deepEqual([...view], [0, 0.5, 1]);
  assert.equal(image.minPixelValue, 0);
  assert.equal(image.maxPixelValue, 1);
  assert.equal(image.imageFrame.smallestPixelValue, 0);
  assert.equal(image.imageFrame.largestPixelValue, 1);
  assert.equal(image.preScale.enabled, true);
  assert.equal(image.preScale.scaled, true);
  assert.equal(image.imageFrame.preScale.enabled, true);
  assert.equal(image.imageFrame.preScale.scaled, true);
  assert.equal(image.slope, 0.5);
  assert.equal(image.intercept, 0);
  assert.equal(image.windowCenter, 1);
  assert.equal(image.windowWidth, 3);
  assert.equal(image.invert, false);
  assert.deepEqual(m.getSuccessfulFacts(image), {
    dtype: 'Float32Array',
    rows: 1,
    columns: 3,
    byte_size: 12,
    components: 1,
    applied_count: 1,
    success: true,
    image_flags: { enabled: true, scaled: true },
    frame_flags: { enabled: true, scaled: true },
    storage: 'unobserved',
  });
});

test('reference loader positive flow with real scale and minmax utilities', async () => {
  const fs = await import('node:fs');
  const path = await import('node:path');
  const { default: actualScale } = await import(
    fs.realpathSync(path.join(path.dirname(require.resolve('@cornerstonejs/core/package.json')), 'dist/esm/utilities/scaleArray.js'))
  );
  const { default: actualMinMax } = await import(
    fs.realpathSync(path.join(path.dirname(require.resolve('@cornerstonejs/core/package.json')), 'dist/esm/utilities/getMinMax.js'))
  );
  const m = await import('../../oracle/page/reference_loader.mjs?hidden-nul-v2');
  const view = new Float32Array([0, 1, 2]);
  const testCore = makeCore(false);
  const fixture = makeFixture();
  fixture.dataSet.byteArray.set([48, 46, 53, 0], fixture.dataSet.elements.x00281053.dataOffset);
  assert.equal(fixture.dataSet.string('x00281053'), '0.5');
  const testLoader = makeLoader(fixture.dataSet);
  const image = makeImage();
  let calls = 0;
  testCore.utilities.scaleArray = (a, p) => { calls++; return actualScale(a, p); };
  testCore.utilities.getMinMax = actualMinMax;
  Object.assign(image, {
    dataType: 'Float32Array',
    width: 3,
    height: 1,
    sizeInBytes: 12,
    numberOfComponents: 1,
    getPixelData: () => view,
    voxelManager: { getScalarData: () => view },
  });
  image.imageFrame.pixelData = view;
  image.imageFrame.pixelDataLength = 3;
  let handler;
  testCore.imageLoader = {
    registerImageLoader: (scheme, fn) => {
      assert.equal(scheme, 'dicomfile');
      handler = fn;
    },
  };
  const cancelFn = () => {};
  const decache = () => {};
  let seenOptions;
  testLoader.wadouri.loadImageFromNaturalizedMetadata = (id, options) => {
    assert.equal(id, 'dicomfile:0');
    seenOptions = options;
    return { promise: Promise.resolve(image), cancelFn, decache, custom: 42 };
  };
  m.installReferenceLoader({ core: testCore, dicomImageLoader: testLoader });
  m.describeReferenceRuntime();
  const callerOptions = { targetBuffer: { type: 'Uint16Array' }, preScale: { enabled: true }, priority: 5 };
  const beforeFacts = m.getSuccessfulFacts(image);
  assert.equal(beforeFacts, undefined);
  const immediate = handler('dicomfile:0', callerOptions);
  assert.equal(typeof immediate, 'object');
  assert.equal(immediate instanceof Promise, false);
  assert.equal(immediate.cancelFn, cancelFn);
  assert.equal(immediate.decache, decache);
  assert.equal(immediate.custom, 42);
  assert.equal(callerOptions.targetBuffer.type, 'Uint16Array');
  assert.equal(callerOptions.preScale.enabled, true);
  assert.equal(callerOptions.priority, 5);
  assert.equal(seenOptions.targetBuffer.type, 'Float32Array');
  assert.equal(seenOptions.preScale.enabled, false);
  assert.notEqual(seenOptions, callerOptions);
  assert.notEqual(seenOptions.targetBuffer, callerOptions.targetBuffer);
  assert.notEqual(seenOptions.preScale, callerOptions.preScale);
  await assert.rejects(immediate.promise, { message: 'Reference image refused' });
  assert.equal(calls, 0);
  assert.deepEqual([...view], [0, 1, 2]);
  assert.equal(m.getSuccessfulFacts(image), undefined);
});

test('reference loader validates the whole unsigned DX view before masking and scaling once', async () => {
  const m = await import('../../oracle/page/reference_loader.mjs?unsigned12-view');
  const descriptor = { modality: 'DX', stored: 12, representation: 0, slope: 1 };
  const testCore = makeCore(false, descriptor);
  const testLoader = makeLoader(makeFixture({ ...descriptor, slope: '1 ' }).dataSet);
  let handler;
  let image;
  let view;
  let calls = 0;
  testCore.imageLoader = { registerImageLoader: (_, registered) => { handler = registered; } };
  testLoader.wadouri.loadImageFromNaturalizedMetadata = () => ({ promise: Promise.resolve(image) });
  testCore.utilities.scaleArray = (pixels, parameters) => {
    calls++;
    assert.equal(pixels, view);
    assert.deepEqual([...pixels], [0, 1, 4095]);
    assert.deepEqual(parameters, { modality: 'DX', rescaleSlope: 1, rescaleIntercept: 0 });
    return pixels;
  };
  testCore.utilities.getMinMax = pixels => ({ min: Math.min(...pixels), max: Math.max(...pixels) });
  m.installReferenceLoader({ core: testCore, dicomImageLoader: testLoader });

  function load(words) {
    view = Float32Array.from(words);
    image = makeImage(descriptor);
    Object.assign(image, {
      dataType: 'Float32Array',
      width: 3,
      height: 1,
      sizeInBytes: view.byteLength,
      numberOfComponents: 1,
      getPixelData: () => view,
      voxelManager: { getScalarData: () => view },
    });
    image.imageFrame.pixelData = view;
    image.imageFrame.pixelDataLength = view.length;
    return handler('dicomfile:0').promise;
  }

  for (const invalid of [-1, 65536, 1.5, NaN]) {
    const words = [0xf000, 0xa001, invalid];
    await assert.rejects(load(words), /^Error: Reference image refused$/);
    assert.deepEqual([...view], words);
    assert.equal(m.getSuccessfulFacts(image), undefined);
    assert.equal(calls, 0);
  }
  assert.equal(await load([0xf000, 0xa001, 0xffff]), image);
  assert.deepEqual([...view], [0, 1, 4095]);
  assert.equal(calls, 1);
  assert.equal(image.minPixelValue, 0);
  assert.equal(image.maxPixelValue, 4095);
  assert.equal(m.getSuccessfulFacts(image).applied_count, 1);
});

test('reference loader refuses when CPU rendering is requested', async () => {
  const m = await import('../../oracle/page/reference_loader.mjs?cpu-refusal-v1');
  const testCore = makeCore(true);
  const testLoader = makeLoader(makeFixture().dataSet);
  const image = makeImage();
  let calls = 0;
  testCore.utilities.scaleArray = (a) => { calls++; return a; };
  Object.assign(image, {
    dataType: 'Float32Array',
    width: 3,
    height: 1,
    sizeInBytes: 12,
    numberOfComponents: 1,
    getPixelData: () => view,
    voxelManager: { getScalarData: () => view },
  });
  const view = new Float32Array([0, 1, 2]);
  image.imageFrame.pixelData = view;
  image.imageFrame.pixelDataLength = 3;
  let handler;
  testCore.imageLoader = {
    registerImageLoader: (scheme, fn) => {
      assert.equal(scheme, 'dicomfile');
      handler = fn;
    },
  };
  testLoader.wadouri.loadImageFromNaturalizedMetadata = () => ({ promise: Promise.resolve(image) });
  m.installReferenceLoader({ core: testCore, dicomImageLoader: testLoader });
  const immediate = handler('dicomfile:0', {});
  await assert.rejects(immediate.promise, { message: 'Reference image refused' });
  assert.equal(calls, 0);
  assert.deepEqual([...view], [0, 1, 2]);
  assert.equal(m.getSuccessfulFacts(image), undefined);
});

test('reference loader refuses when image window differs from first raw window value', async () => {
  const m = await import('../../oracle/page/reference_loader.mjs?window-equality-v1');
  const testCore = makeCore(false);
  const testLoader = makeLoader(makeFixture().dataSet);
  const image = makeImage();
  image.windowCenter = 2;
  let calls = 0;
  testCore.utilities.scaleArray = (a) => { calls++; return a; };
  const view = new Float32Array([0, 1, 2]);
  Object.assign(image, {
    dataType: 'Float32Array',
    width: 3,
    height: 1,
    sizeInBytes: 12,
    numberOfComponents: 1,
    getPixelData: () => view,
    voxelManager: { getScalarData: () => view },
  });
  image.imageFrame.pixelData = view;
  image.imageFrame.pixelDataLength = 3;
  let handler;
  testCore.imageLoader = {
    registerImageLoader: (scheme, fn) => {
      assert.equal(scheme, 'dicomfile');
      handler = fn;
    },
  };
  testLoader.wadouri.loadImageFromNaturalizedMetadata = () => ({ promise: Promise.resolve(image) });
  m.installReferenceLoader({ core: testCore, dicomImageLoader: testLoader });
  const immediate = handler('dicomfile:0', {});
  await assert.rejects(immediate.promise, { message: 'Reference image refused' });
  assert.equal(calls, 0);
  assert.deepEqual([...view], [0, 1, 2]);
  assert.equal(image.windowCenter, 2);
  assert.equal(m.getSuccessfulFacts(image), undefined);
});

test('reference loader refuses when scaleArray returns an unexpected reference', async () => {
  const fs = await import('node:fs');
  const path = await import('node:path');
  const { default: actualScale } = await import(
    fs.realpathSync(path.join(path.dirname(require.resolve('@cornerstonejs/core/package.json')), 'dist/esm/utilities/scaleArray.js'))
  );
  const { default: actualMinMax } = await import(
    fs.realpathSync(path.join(path.dirname(require.resolve('@cornerstonejs/core/package.json')), 'dist/esm/utilities/getMinMax.js'))
  );
  const m = await import('../../oracle/page/reference_loader.mjs?utility-reference-v2');
  const testCore = makeCore(false);
  const testLoader = makeLoader(makeFixture().dataSet);
  const image = makeImage();
  const view = new Float32Array([0, 1, 2]);
  let calls = 0;
  testCore.utilities.scaleArray = (a, p) => {
    calls++;
    const scaled = actualScale(a, p);
    if (scaled !== a) {
      throw new Error('real scaleArray did not scale in place');
    }
    return new Float32Array(a.length);
  };
  testCore.utilities.getMinMax = actualMinMax;
  Object.assign(image, {
    dataType: 'Float32Array',
    width: 3,
    height: 1,
    sizeInBytes: 12,
    numberOfComponents: 1,
    getPixelData: () => view,
    voxelManager: { getScalarData: () => view },
  });
  image.imageFrame.pixelData = view;
  image.imageFrame.pixelDataLength = 3;
  let handler;
  testCore.imageLoader = {
    registerImageLoader: (scheme, fn) => {
      assert.equal(scheme, 'dicomfile');
      handler = fn;
    },
  };
  testLoader.wadouri.loadImageFromNaturalizedMetadata = () => ({ promise: Promise.resolve(image) });
  m.installReferenceLoader({ core: testCore, dicomImageLoader: testLoader });
  const immediate = handler('dicomfile:0', {});
  await assert.rejects(immediate.promise, { message: 'Reference image refused' });
  assert.equal(calls, 1);
  assert.deepEqual([...view], [0, 0.5, 1]);
  assert.notEqual(image.getPixelData(), undefined);
  assert.equal(m.getSuccessfulFacts(image), undefined);
});

test('reference loader refuses on non-finite sample after real scaling overflow', async () => {
  // 32767 * 1e38 = 3.2767e42 which exceeds the IEEE 754 binary32 max
  // 3.4028234663852886e38, so the Float32Array element overflows to Infinity.
  const fs = await import('node:fs');
  const path = await import('node:path');
  const { default: actualScale } = await import(
    fs.realpathSync(path.join(path.dirname(require.resolve('@cornerstonejs/core/package.json')), 'dist/esm/utilities/scaleArray.js'))
  );
  const { default: actualMinMax } = await import(
    fs.realpathSync(path.join(path.dirname(require.resolve('@cornerstonejs/core/package.json')), 'dist/esm/utilities/getMinMax.js'))
  );
  const m = await import('../../oracle/page/reference_loader.mjs?post-scale-overflow-v1');
  const fixture = makeFixture();
  const slopeOffset = fixture.dataSet.elements.x00281053.dataOffset;
  fixture.dataSet.byteArray.set(ascii('1E38'), slopeOffset);
  fixture.dataSet.elements.x00281053.length = 4;
  assert.equal(fixture.dataSet.string('x00281053'), '1E38');
  const testCore = makeCore(false);
  const testLoader = makeLoader(fixture.dataSet);
  const image = makeImage();
  image.slope = 1e38;
  testCore.utilities.getScalingParameters = () => ({ modality: 'CT', rescaleSlope: 1e38, rescaleIntercept: 0 });
  const view = new Float32Array([32767, 0, 0]);
  let calls = 0;
  testCore.utilities.scaleArray = (a, p) => { calls++; return actualScale(a, p); };
  testCore.utilities.getMinMax = actualMinMax;
  Object.assign(image, {
    dataType: 'Float32Array',
    width: 3,
    height: 1,
    sizeInBytes: 12,
    numberOfComponents: 1,
    getPixelData: () => view,
    voxelManager: { getScalarData: () => view },
  });
  image.imageFrame.pixelData = view;
  image.imageFrame.pixelDataLength = 3;
  let handler;
  testCore.imageLoader = {
    registerImageLoader: (scheme, fn) => {
      assert.equal(scheme, 'dicomfile');
      handler = fn;
    },
  };
  testLoader.wadouri.loadImageFromNaturalizedMetadata = () => ({ promise: Promise.resolve(image) });
  m.installReferenceLoader({ core: testCore, dicomImageLoader: testLoader });
  const immediate = handler('dicomfile:0', {});
  await assert.rejects(immediate.promise, { message: 'Reference image refused' });
  assert.equal(calls, 1);
  assert.equal(m.getSuccessfulFacts(image), undefined);
});

test('reference loader refuses multi-valued raw Rescale Slope with backslash', async () => {
  const fs = await import('node:fs');
  const path = await import('node:path');
  const { default: actualScale } = await import(
    fs.realpathSync(path.join(path.dirname(require.resolve('@cornerstonejs/core/package.json')), 'dist/esm/utilities/scaleArray.js'))
  );
  const { default: actualMinMax } = await import(
    fs.realpathSync(path.join(path.dirname(require.resolve('@cornerstonejs/core/package.json')), 'dist/esm/utilities/getMinMax.js'))
  );
  const mTwin = await import('../../oracle/page/reference_loader.mjs?hidden-vm-twin-v3');
  const mBackslash = await import('../../oracle/page/reference_loader.mjs?hidden-vm-backslash-v3');
  const makeFixtureWithSlope = (text) => {
    const parts = [
      ['x00080060', 'CS', ascii('CT')],
      ['x00280004', 'CS', ascii('MONOCHROME2 ')],
      ['x00280002', 'US', u16(1)],
      ['x00280010', 'US', u16(1)],
      ['x00280011', 'US', u16(3)],
      ['x00280100', 'US', u16(16)],
      ['x00280101', 'US', u16(16)],
      ['x00280102', 'US', u16(15)],
      ['x00280103', 'US', u16(1)],
      ['x00281053', 'DS', ascii(text)],
      ['x00281052', 'DS', ascii('0 ')],
      ['x00281050', 'DS', ascii('1 ')],
      ['x00281051', 'DS', ascii('3 ')],
      ['x00281056', 'CS', ascii('LINEAR')]
    ];
    const elements = {};
    let cursor = 0;
    for (const [tag, vr, bytes] of parts) {
      elements[tag] = { vr, dataOffset: cursor, length: bytes.length };
      cursor += bytes.length;
    }
    const padded = new ArrayBuffer(cursor + 4);
    const payload = new Uint8Array(cursor);
    let o = 0;
    for (const [, , bytes] of parts) { payload.set(bytes, o); o += bytes.length; }
    new Uint8Array(padded, 4).set(payload);
    const byteView = new Uint8Array(padded, 4);
    const dataSet = new parser.DataSet(parser.littleEndianByteArrayParser, byteView, elements);
    return { dataSet, byteView };
  };
  const withSlope = (text) => {
    const fixture = makeFixtureWithSlope(text);
    const slopeElement = fixture.dataSet.elements.x00281053;
    const trimmed = text.replace(/ +$/, '');
    assert.equal(fixture.dataSet.string('x00281053'), trimmed);
    const raw = fixture.dataSet.byteArray.slice(
      slopeElement.dataOffset,
      slopeElement.dataOffset + slopeElement.length
    );
    assert.deepEqual([...raw], [...ascii(text)]);
    const interceptElement = fixture.dataSet.elements.x00281052;
    const interceptRaw = fixture.dataSet.byteArray.slice(
      interceptElement.dataOffset,
      interceptElement.dataOffset + interceptElement.length
    );
    assert.deepEqual([...interceptRaw], [...ascii('0 ')]);
    assert.equal(fixture.dataSet.string('x00281052'), '0');
    return fixture;
  };
  const build = (m, fixture, view, callsBox) => {
    const testCore = makeCore(false);
    const testLoader = makeLoader(fixture.dataSet);
    const image = makeImage();
    testCore.utilities.scaleArray = (a, p) => { callsBox.count++; return actualScale(a, p); };
    testCore.utilities.getMinMax = actualMinMax;
    Object.assign(image, {
      dataType: 'Float32Array',
      width: 3,
      height: 1,
      sizeInBytes: 12,
      numberOfComponents: 1,
      getPixelData: () => view,
      voxelManager: { getScalarData: () => view },
    });
    image.imageFrame.pixelData = view;
    image.imageFrame.pixelDataLength = 3;
    let handler;
    testCore.imageLoader = {
      registerImageLoader: (scheme, fn) => {
        assert.equal(scheme, 'dicomfile');
        handler = fn;
      },
    };
    testLoader.wadouri.loadImageFromNaturalizedMetadata = () => ({ promise: Promise.resolve(image) });
    m.installReferenceLoader({ core: testCore, dicomImageLoader: testLoader });
    return { load: () => handler('dicomfile:0', {}), image };
  };
  const twinView = new Float32Array([0, 1, 2]);
  const twinCalls = { count: 0 };
  const twinBuild = build(mTwin, withSlope('0.5 '), twinView, twinCalls);
  const twinImage = await twinBuild.load().promise;
  assert.equal(twinCalls.count, 1);
  assert.deepEqual([...twinView], [0, 0.5, 1]);
  assert.deepEqual(mTwin.getSuccessfulFacts(twinImage), {
    dtype: 'Float32Array',
    rows: 1,
    columns: 3,
    byte_size: 12,
    components: 1,
    applied_count: 1,
    success: true,
    image_flags: { enabled: true, scaled: true },
    frame_flags: { enabled: true, scaled: true },
    storage: 'unobserved',
  });
  const backslashView = new Float32Array([0, 1, 2]);
  const backslashCalls = { count: 0 };
  const backslashBuild = build(mBackslash, withSlope('0.5\\2 '), backslashView, backslashCalls);
  const immediate = backslashBuild.load();
  await assert.rejects(immediate.promise, { message: 'Reference image refused' });
  assert.equal(backslashCalls.count, 0);
  assert.deepEqual([...backslashView], [0, 1, 2]);
  assert.equal(mBackslash.getSuccessfulFacts(backslashBuild.image), undefined);
});


test('F273 AC7 raw LUT presence refuses before any public affine call', async t => {
  const root = dirname(require.resolve('@cornerstonejs/core/package.json'));
  const utility = name => import(pathToFileURL(join(root, 'dist/esm/utilities', name + '.js')).href);
  const { default: scale } = await utility('scaleArray');
  const { default: getMinMax } = await utility('getMinMax');
  const m = await import('../../oracle/page/reference_loader.mjs?ac7-raw-lut');
  const stored = [0, 1, 2];
  const slope = 3;
  const raw = Buffer.alloc(6);
  stored.forEach((value, i) => raw.writeUInt16LE(value, i * 2));
  const ordinary = mono16Part10({
    rows: 1, columns: 3, pixels: raw, signed: true, instanceNumber: '1',
    sopClass: '1.2.840.10008.5.1.4.1.1.2',
    sopUid: '2.25.273701', seriesUid: '2.25.273700', modality: 'CT',
    slope: String(slope), window: ['1', '3'],
  });
  const pixelStart = parser.parseDicom(ordinary).elements.x7fe00010.dataOffset - 12;
  const withSequence = (tag, payload) => parser.parseDicom(Buffer.concat([
    ordinary.subarray(0, pixelStart), longEl(0x0028, tag, 'SQ', payload), ordinary.subarray(pixelStart),
  ]));
  let currentDataSet;
  let image, view, handler;
  let delegateCalls = 0;
  let calls = 0;
  const core = makeCore(false, { slope });
  const dicomImageLoader = makeLoader(null);
  dicomImageLoader.wadouri.dataSetCacheManager.get = () => currentDataSet;
  dicomImageLoader.wadouri.loadImageFromNaturalizedMetadata = () => {
    delegateCalls += 1;
    return { promise: Promise.resolve(image) };
  };
  core.imageLoader = { registerImageLoader: (scheme, fn) => {
    assert.equal(scheme, 'dicomfile');
    handler = fn;
  } };
  core.utilities.scaleArray = (pixels, parameters) => {
    calls += 1;
    assert.equal(pixels, view);
    assert.deepEqual(parameters, { modality: 'CT', rescaleSlope: slope, rescaleIntercept: 0 });
    return scale(pixels, parameters);
  };
  core.utilities.getMinMax = getMinMax;
  m.installReferenceLoader({ core, dicomImageLoader });

  function submit(dataSet) {
    currentDataSet = dataSet;
    view = Float32Array.from(stored);
    image = makeImage({ slope });
    Object.assign(image, {
      dataType: 'Float32Array', width: 3, height: 1, sizeInBytes: view.byteLength,
      numberOfComponents: 1, getPixelData: () => view, voxelManager: { getScalarData: () => view },
    });
    image.imageFrame.pixelData = view;
    image.imageFrame.pixelDataLength = view.length;
    return handler('dicomfile:0', {}).promise;
  }

  await t.test('absent sequences admit the otherwise identical affine frame', async () => {
    const first = submit(parser.parseDicom(ordinary));
    assert.equal(await first, image);
    assert.equal(delegateCalls, 1);
    assert.equal(calls, 1);
    assert.deepEqual([...view], [0, 3, 6]);
    assert.equal(m.getSuccessfulFacts(image).applied_count, 1);
  });

  // PS3.3 C.11.1 Modality LUT for stored 0, 1, 2 returns 32, 64, 96,
  // distinct from the otherwise valid affine result 0, 3, 6.
  const lutItem = Buffer.concat([
    shortEl(0x0028, 0x3002, 'SS', Buffer.from([3, 0, 0, 0, 16, 0])),
    shortEl(0x0028, 0x3004, 'LO', Buffer.from('US')),
    longEl(0x0028, 0x3006, 'OW', Buffer.from([32, 0, 64, 0, 96, 0])),
  ]);
  const itemHeader = Buffer.from([0xfe, 0xff, 0x00, 0xe0, 0, 0, 0, 0]);
  itemHeader.writeUInt32LE(lutItem.length, 4);
  for (const [name, tag, bytes] of [
    ['empty Modality LUT', 0x3000, Buffer.alloc(0)],
    ['empty VOI LUT', 0x3010, Buffer.alloc(0)],
    ['conflicting Modality LUT plus valid affine', 0x3000, Buffer.concat([itemHeader, lutItem])],
  ]) {
    await t.test(name, async () => {
      const dataSet = withSequence(tag, bytes);
      const element = dataSet.elements[`x0028${tag.toString(16)}`];
      assert.equal(element.vr, 'SQ');
      assert.equal(element.length, bytes.length);
      assert.equal(element.items.length, bytes.length === 0 ? 0 : 1);
      assert.equal(dataSet.string('x00281053'), '3');
      assert.equal(dataSet.string('x00281052'), '0');
      if (bytes.length > 0) {
        const lut = element.items[0].dataSet.elements.x00283006;
        const samples = lut.dataOffset;
        assert.deepEqual([0, 2, 4].map(at => dataSet.byteArray.readUInt16LE(samples + at)), [32, 64, 96]);
      }
      const before = delegateCalls;
      const scaleBefore = calls;
      await assert.rejects(submit(dataSet), { message: 'Reference image refused' });
      assert.equal(delegateCalls, before + 1, 'the actual wrapper received a decoded object');
      assert.equal(calls, scaleBefore, 'the rejected object never invoked the public affine utility');
      assert.deepEqual([...view], stored);
      assert.equal(image.preScale, undefined);
      assert.equal(image.imageFrame.preScale, undefined);
      assert.equal(m.getSuccessfulFacts(image), undefined);
    });
  }
});
