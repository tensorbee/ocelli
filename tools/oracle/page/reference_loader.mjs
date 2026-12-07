const claimed = new WeakSet();
const successful = new WeakMap();

let installed = false;
const ROUTE = Object.freeze({
    route_version: 'f273-reference-v1',
    installed: true,
    requested_target: 'Float32Array',
    requested_pre_scale: false,
});

function installReferenceLoader({core,dicomImageLoader}){
  if(installed) throw new Error('Reference image refused');
  const refused=()=>new Error('Reference image refused');
  let wrapped;
  try{
    const delegate=dicomImageLoader.wadouri.loadImageFromNaturalizedMetadata;
    wrapped=(imageId,options={})=>{
      try{
        const mergedOptions={...options,targetBuffer:{...options.targetBuffer},preScale:{...options.preScale}};
        mergedOptions.targetBuffer.type='Float32Array';
        mergedOptions.preScale.enabled=false;
        const loadObject=delegate(imageId,mergedOptions);
        if(!loadObject||!loadObject.promise||typeof loadObject.promise.then!=='function'){
          return {promise:Promise.reject(refused())};
        }
        const chained=loadObject.promise.then((image)=>scaleValidatedImage(image,imageId));
        return {...loadObject,promise:chained.catch(()=>{throw refused();})};
      }catch{
        return {promise:Promise.reject(refused())};
      }
    };
    core.imageLoader.registerImageLoader('dicomfile',wrapped);
  }catch{
    installed=false;
    throw new Error('Reference image refused');
  }
  installed=true;
  function admitReferenceImage(imageId, image) {
  function refuse() { throw new Error("Reference image refused"); }
  if (core.getShouldUseCPURendering()) refuse();

  var parsed = dicomImageLoader.wadouri.parseImageId(imageId);
  if (!parsed || !parsed.url) refuse();
  var dataSet = dicomImageLoader.wadouri.dataSetCacheManager.get(parsed.url);
  if (!dataSet || !dataSet.byteArray || !dataSet.elements) refuse();

  var elements = dataSet.elements;
  var bytes = dataSet.byteArray;
  function present(tag) { return Object.prototype.hasOwnProperty.call(elements, tag); }

  function rawView(el, allowedVR, minLen, maxLen) {
    if (!el || typeof el !== "object") return null;
    if (el.vr !== undefined && allowedVR.indexOf(el.vr) === -1) return null;
    if (typeof el.dataOffset !== "number" || !Number.isSafeInteger(el.dataOffset) || el.dataOffset < 0) return null;
    if (typeof el.length !== "number" || !Number.isSafeInteger(el.length) || el.length < minLen || el.length > maxLen) return null;
    if (el.dataOffset + el.length > bytes.length) return null;
    return el;
  }
  function textOf(el, allowedVR, minLen, maxLen) {
    var e = rawView(el, allowedVR, minLen, maxLen);
    if (!e) return null;
    var s = "";
    for (var i = 0; i < e.length; i++) {
      var b = bytes[e.dataOffset + i];
      if (b < 0x20 || b > 0x7e) return null;
      s += String.fromCharCode(b);
    }
    return s;
  }
  function readCS(tag, maxLen) {
    var s = textOf(elements[tag], ["CS"], 1, maxLen);
    if (s === null) return null;
    var t = s.replace(/ +$/g, "").replace(/^ +/g, "");
    if (!/^[A-Z0-9_ ]+$/.test(t)) return null;
    return t;
  }
  function readIS(tag, maxLen) {
    var s = textOf(elements[tag], ["IS", undefined], 1, maxLen);
    if (s === null) return null;
    var t = s.replace(/^ +/, "").replace(/ +$/, "");
    if (!/^\+?[0-9]+$/.test(t)) return null;
    var v = Number(t);
    if (!Number.isSafeInteger(v) || v < 1) return null;
    return v;
  }
  function readMultiDS(tag) {
    var s = textOf(elements[tag], ["DS", undefined], 1, 0x7fffffff);
    if (s === null) return null;
    var parts = s.split("\\");
    var values = [];
    var re = /^[+-]?((\d+(\.\d*)?)|(\.\d+))([eE][+-]?\d+)?$/;
    for (var i = 0; i < parts.length; i++) {
      var raw = parts[i];
      if (raw.length < 1 || raw.length > 16) return null;
      var t = raw.replace(/^ +/, "").replace(/ +$/, "");
      if (t.length < 1 || t.length > 16) return null;
      if (!re.test(t)) return null;
      var v = Number(t);
      if (!Number.isFinite(v)) return null;
      values.push(v);
    }
    return values;
  }
  function us(tag) {
    var e = rawView(elements[tag], ["US"], 2, 2);
    if (!e) return undefined;
    var v = dataSet.uint16(tag);
    if (typeof v !== "number" || !Number.isSafeInteger(v)) return undefined;
    return v;
  }

  if (present("x00283000") || present("x00283010")) refuse();
  if (present("x52009229") || present("x52009230")) refuse();

  var series = core.metaData.get(core.Enums.MetadataModules.GENERAL_SERIES, imageId);
  if (!series || typeof series.modality !== "string") refuse();
  var modality = series.modality;
  if (modality !== "CT" && modality !== "MR" && modality !== "CR" && modality !== "DX" && modality !== "MG") refuse();

  var rawModality = readCS("x00080060", 16);
  if (rawModality !== modality) refuse();

  var frameInfo = image.imageFrame;
  if (!frameInfo) refuse();
  if (image.color === true || image.rgba === true) refuse();

  var rawSamples = us("x00280002");
  var rawRows = us("x00280010");
  var rawCols = us("x00280011");
  var rawAlloc = us("x00280100");
  var rawStored = us("x00280101");
  var rawHighBit = us("x00280102");
  var rawPixRep = us("x00280103");
  if (rawSamples === undefined || rawRows === undefined || rawCols === undefined ||
      rawAlloc === undefined || rawStored === undefined || rawHighBit === undefined || rawPixRep === undefined) refuse();
  if (rawSamples !== 1 || rawAlloc !== 16) refuse();
  if (rawHighBit !== rawStored - 1) refuse();
  var unsigned12Dx = modality === "DX" && rawPixRep === 0 && rawStored === 12;
  if (rawPixRep === 1) { if (rawStored !== 12 && rawStored !== 16) refuse(); }
  else if (rawPixRep === 0) { if (rawStored !== 16 && !unsigned12Dx) refuse(); }
  else refuse();

  var rawPI = readCS("x00280004", 16);
  var photometric = frameInfo.photometricInterpretation;
  if (rawPI !== photometric) refuse();
  if (photometric !== "MONOCHROME1" && photometric !== "MONOCHROME2") refuse();
  if (image.invert !== (photometric === "MONOCHROME1")) refuse();

  var pixelModule = core.metaData.get(core.Enums.MetadataModules.IMAGE_PIXEL, imageId);
  if (!pixelModule || typeof pixelModule !== "object") refuse();
  if (pixelModule.samplesPerPixel !== rawSamples || pixelModule.rows !== rawRows ||
      pixelModule.columns !== rawCols || pixelModule.bitsAllocated !== rawAlloc ||
      pixelModule.bitsStored !== rawStored || pixelModule.highBit !== rawHighBit ||
      pixelModule.pixelRepresentation !== rawPixRep) refuse();
  if (pixelModule.photometricInterpretation !== photometric) refuse();

  if (frameInfo.samplesPerPixel !== rawSamples || frameInfo.rows !== rawRows ||
      frameInfo.columns !== rawCols || frameInfo.bitsAllocated !== rawAlloc ||
      frameInfo.bitsStored !== rawStored || frameInfo.pixelRepresentation !== rawPixRep) refuse();
  if (image.rows !== rawRows || image.columns !== rawCols) refuse();

  var selected;
  var hasFrame = typeof parsed.frame === "number";
  var hasPdf = typeof parsed.pixelDataFrame === "number";
  if (hasFrame && hasPdf) { if (parsed.frame - 1 !== parsed.pixelDataFrame) refuse(); }
  if (hasFrame) {
    if (!Number.isSafeInteger(parsed.frame) || parsed.frame < 1) refuse();
    selected = parsed.frame - 1;
  } else if (hasPdf) {
    if (!Number.isSafeInteger(parsed.pixelDataFrame) || parsed.pixelDataFrame < 0) refuse();
    selected = parsed.pixelDataFrame;
  } else {
    selected = 0;
  }
  var numFrames = 1;
  if (present("x00280008")) {
    numFrames = readIS("x00280008", 12);
    if (numFrames === null) refuse();
  }
  if (selected < 0 || selected >= numFrames) refuse();

  var imageVoiOk = image.voiLUTFunction === undefined || image.voiLUTFunction === "LINEAR";
  if (!imageVoiOk) refuse();
  if (present("x00281056")) {
    if (readCS("x00281056", 16) !== "LINEAR") refuse();
  }

  if (image.windowCenter === undefined || image.windowWidth === undefined) refuse();
  var centers = readMultiDS("x00281050");
  var widths = readMultiDS("x00281051");
  if (centers === null || widths === null) refuse();
  if (centers.length < 1 || widths.length < 1) refuse();
  if (!Number.isFinite(centers[0]) || !Number.isFinite(widths[0])) refuse();
  if (!(widths[0] >= 1)) refuse();
  if (centers[0] !== image.windowCenter || widths[0] !== image.windowWidth) refuse();

  var resolved = core.utilities.getScalingParameters(imageId);
  if (!resolved || typeof resolved !== "object") refuse();
  if (resolved.modality !== modality) refuse();
  var pair = readRescalePair(dataSet, resolved);
  if (!pair || typeof pair !== "object") refuse();
  if (!Number.isFinite(pair.rescaleSlope) || pair.rescaleSlope === 0) refuse();
  if (!Number.isFinite(pair.rescaleIntercept)) refuse();

  return { modality: modality, rescaleSlope: pair.rescaleSlope,
    rescaleIntercept: pair.rescaleIntercept, unsigned12Dx: unsigned12Dx };
}

function readRescalePair(dataSet, resolved) {
    const TAG_SLOPE = 'x00281053';
    const TAG_INTERCEPT = 'x00281052';
    const DS_MAX_BYTES = 16;
    const has = (tag) =>
        Object.prototype.hasOwnProperty.call(dataSet.elements, tag);
    const hasSlope = has(TAG_SLOPE);
    const hasIntercept = has(TAG_INTERCEPT);
    if (!hasSlope && !hasIntercept) {
        if (resolved.rescaleSlope === 1 && resolved.rescaleIntercept === 0) {
            return { rescaleSlope: 1, rescaleIntercept: 0 };
        }
        throw new Error('readRescalePair: identity disagreement');
    }
    if (!hasSlope || !hasIntercept) {
        throw new Error('readRescalePair: partial rescale presence');
    }
    const readDs = (tag) => {
        const element = dataSet.elements[tag];
        if (element === null || typeof element !== 'object') {
            throw new Error('readRescalePair: missing element object');
        }
        if (element.vr !== undefined && element.vr !== 'DS') {
            throw new Error('readRescalePair: wrong VR');
        }
        const view = dataSet.byteArray;
        const dataOffset = element.dataOffset;
        const length = element.length;
        if (!Number.isSafeInteger(dataOffset) || !Number.isSafeInteger(length)) {
            throw new Error('readRescalePair: offsets not safe integers');
        }
        if (length <= 0 || length > DS_MAX_BYTES || dataOffset < 0 ||
            dataOffset + length > view.length) {
            throw new Error('readRescalePair: out of bounds DS field');
        }
        let text = '';
        for (let i = 0; i < length; i++) {
            const byte = view[dataOffset + i];
            if (byte === 92 || (byte < 33 && byte !== 32) || byte > 126) {
                throw new Error('readRescalePair: invalid DS byte');
            }
            text += String.fromCharCode(byte);
        }
        const trimmed = text.replace(/^ +/, '').replace(/ +$/, '');
        if (!/^[-+]?((\d+(\.\d*)?)|(\.\d+))([eE][-+]?\d+)?$/.test(trimmed)) {
            throw new Error('readRescalePair: malformed DS value');
        }
        const value = Number(trimmed);
        if (!Number.isFinite(value)) {
            throw new Error('readRescalePair: non-finite DS value');
        }
        return value;
    };
    const slope = readDs(TAG_SLOPE);
    const intercept = readDs(TAG_INTERCEPT);
    if (slope === 0) {
        throw new Error('readRescalePair: zero rescale slope');
    }
    if (slope !== resolved.rescaleSlope || intercept !== resolved.rescaleIntercept) {
        throw new Error('readRescalePair: resolved value disagreement');
    }
    return { rescaleSlope: slope, rescaleIntercept: intercept };
}

function scaleValidatedImage(image, imageId) {
    if (!image || typeof image !== 'object') {
        throw new Error('Invalid image object');
    }
    if (claimed.has(image)) {
        throw new Error('Image already claimed');
    }
    claimed.add(image);
    if (!image.imageFrame || !image.voxelManager) {
        throw new Error('Missing image frame or voxel manager');
    }
    const frame = image.imageFrame;
    if (image.preScale?.scaled || frame.preScale?.scaled) {
        throw new Error('Image already scaled');
    }
    const params = admitReferenceImage(imageId, image);
    const pixelData = image.getPixelData();
    if (frame.pixelData !== pixelData || image.voxelManager.getScalarData() !== pixelData) {
        throw new Error('Shared pixel view identity mismatch');
    }
    const rows = image.rows;
    const columns = image.columns;
    const isPosInt = (v) => Number.isInteger(v) && v > 0;
    if (!isPosInt(rows) || !isPosInt(columns) ||
        frame.rows !== rows || frame.columns !== columns ||
        image.height !== rows || image.width !== columns) {
        throw new Error('Inconsistent dimensions');
    }
    if (!isPosInt(image.sizeInBytes) || pixelData.byteLength !== image.sizeInBytes ||
        pixelData.length !== rows * columns ||
        frame.pixelDataLength !== pixelData.length ||
        pixelData.byteLength !== pixelData.length * Float32Array.BYTES_PER_ELEMENT) {
        throw new Error('Pixel data length mismatch');
    }
    if (image.dataType !== 'Float32Array' || !(pixelData instanceof Float32Array)) {
        throw new Error('Unexpected pixel data type');
    }
    if (image.numberOfComponents !== 1 || frame.samplesPerPixel !== 1) {
        throw new Error('Components must be exactly 1');
    }
    const slope = params.rescaleSlope;
    const intercept = params.rescaleIntercept;
    if (typeof slope !== 'number' || !Number.isFinite(slope) || slope === 0 ||
        typeof intercept !== 'number' || !Number.isFinite(intercept)) {
        throw new Error('Invalid scaling parameters');
    }
    if (image.slope !== slope || image.intercept !== intercept) {
        throw new Error('Image slope/intercept mismatch');
    }
    if (params.unsigned12Dx) {
        // The pinned unsigned delegate preserves unused high bits in its Float32 view.
        // Validate the whole owned view before changing it.
        let hasUnusedBits = false;
        for (let i = 0; i < pixelData.length; i++) {
            const sample = pixelData[i];
            if (!Number.isInteger(sample) || sample < 0 || sample > 0xffff) {
                throw new Error('Invalid unsigned 12-bit DX sample before scaling');
            }
            hasUnusedBits ||= sample > 0x0fff;
        }
        if (hasUnusedBits) {
            for (let i = 0; i < pixelData.length; i++) {
                pixelData[i] &= 0x0fff;
            }
        }
    } else {
        for (let i = 0; i < pixelData.length; i++) {
            if (!Number.isFinite(pixelData[i])) {
                throw new Error('Non-finite sample before scaling');
            }
        }
    }
    const applied = core.utilities.scaleArray(pixelData, {
        modality: params.modality,
        rescaleSlope: slope,
        rescaleIntercept: intercept,
    });
    if (applied !== pixelData) {
        throw new Error('Utility returned unexpected reference');
    }
    const postPixelData = image.getPixelData();
    if (postPixelData !== pixelData ||
        image.voxelManager.getScalarData() !== pixelData || frame.pixelData !== pixelData) {
        throw new Error('View aliases not preserved');
    }
    if (postPixelData.length !== rows * columns ||
        postPixelData.byteLength !== postPixelData.length * Float32Array.BYTES_PER_ELEMENT ||
        frame.pixelDataLength !== postPixelData.length) {
        throw new Error('Post-scaling pixel data length mismatch');
    }
    for (let i = 0; i < pixelData.length; i++) {
        if (!Number.isFinite(pixelData[i])) {
            throw new Error('Non-finite sample after scaling');
        }
    }
    const { min, max } = core.utilities.getMinMax(pixelData);
    image.minPixelValue = min;
    image.maxPixelValue = max;
    frame.smallestPixelValue = min;
    frame.largestPixelValue = max;
    const scalingParameters = {
        modality: params.modality,
        rescaleSlope: slope,
        rescaleIntercept: intercept,
    };
    image.preScale = {
        enabled: true,
        scaled: true,
        scalingParameters,
    };
    frame.preScale = {
        enabled: true,
        scaled: true,
        scalingParameters,
    };
    successful.set(image, {
        dtype: postPixelData.constructor.name,
        rows,
        columns,
        byte_size: postPixelData.byteLength,
        components: image.numberOfComponents,
        applied_count: 1,
        success: true,
        image_flags: { enabled: image.preScale.enabled, scaled: image.preScale.scaled },
        frame_flags: { enabled: frame.preScale.enabled, scaled: frame.preScale.scaled },
        storage: 'unobserved',
    });
    return image;
}

  return undefined;
}
function describeReferenceRuntime() {
    if (!installed) {
        return undefined;
    }
    return { ...ROUTE };
}

function getSuccessfulFacts(image) {
    if (!image || typeof image !== 'object') {
        return undefined;
    }
    const record = successful.get(image);
    if (!record) {
        return undefined;
    }
    return { ...record };
}

export { installReferenceLoader, describeReferenceRuntime, getSuccessfulFacts };
