// Synthetic F-251 acquired stack fixture, PS3.3 C.7.6.2.1.1 and C.8.20.
// The source's pixel spacing is (row 0.8, column 1.6), origin (0,0,0).
// The SEG's is (row 1.6, column 0.8), origin (0.8,0.4,0). Its middle
// column covers displayed column 1 in both rows, including index -0.25.
/* global segEditJob, segEditSessions, remoteStagedMeta, mprCell, SEG_STALE_WAIT_MS */
import { viewerAction } from "./viewer-tool.mjs";
import assert from "node:assert/strict";
import { Buffer } from "node:buffer";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { ensureViewerBinary, longEl, shortEl, startViewer } from "../../../../tools/bench/src/viewer_work.mjs";
import { loadPlaywright, stopByPid } from "./aspect.mjs";
import { GPU_ARGS, GPU_COUNT_WRAP, TIER_C_ARGS } from "./gpu_env.mjs";
import { choosePicker } from "./select-picker.mjs";

const CT = "1.2.840.10008.5.1.4.1.1.2";
const SEG = "1.2.840.10008.5.1.4.1.1.66.4";
const LABELMAP = "1.2.840.10008.5.1.4.1.1.66.7";
const RT = "1.2.840.10008.5.1.4.1.1.481.3";
const SURFACE = "1.2.840.10008.5.1.4.1.1.66.5";
const SOURCE = "2.25.251111";
const STUDY = "2.25.251100";
const SEG_SERIES = "2.25.251140";
const REMOTE = "http://127.0.0.1:8402/dicom-web";
const SOURCE_SERIES = "2.25.251110";
const FOR = "2.25.251109";
const IOP = "1\\0\\0\\0\\1\\0";

function u16(values) {
  const out = Buffer.alloc(2 * values.length);
  values.forEach((value, index) => out.writeUInt16LE(value, 2 * index));
  return out;
}
function u32(value) {
  const out = Buffer.alloc(4);
  out.writeUInt32LE(value);
  return out;
}
function txt(group, element, vr, value) {
  const bytes = Buffer.from(String(value), "ascii");
  return shortEl(group, element, vr,
    bytes.length % 2 ? Buffer.concat([bytes, Buffer.from([vr === "UI" ? 0 : 32])]) : bytes);
}
function word(group, element, ...values) {
  return shortEl(group, element, "US", u16(values));
}
function sq(group, element, ...items) {
  const packed = items.map(elements => {
    const bytes = Buffer.concat(elements);
    return Buffer.concat([u16([0xfffe, 0xe000]), u32(bytes.length), bytes]);
  });
  return longEl(group, element, "SQ", Buffer.concat(packed));
}
function part10(sop, instance, attributes) {
  const meta = Buffer.concat([
    longEl(2, 1, "OB", Buffer.from([0, 1])), txt(2, 2, "UI", sop), txt(2, 3, "UI", instance),
    txt(2, 0x10, "UI", "1.2.840.10008.1.2.1"), txt(2, 0x12, "UI", "2.25.251"),
  ]);
  const data = [
    txt(8, 0x16, "UI", sop), txt(8, 0x18, "UI", instance), ...attributes,
  ].sort((a, b) => a.readUInt16LE(0) - b.readUInt16LE(0) || a.readUInt16LE(2) - b.readUInt16LE(2));
  return Buffer.concat([Buffer.alloc(128), Buffer.from("DICM"), shortEl(2, 0, "UL", u32(meta.length)), meta, ...data]);
}
function imageAttributes(columns, allocated, rows = 2) {
  return [
    word(0x28, 2, 1), txt(0x28, 4, "CS", "MONOCHROME2"), word(0x28, 0x10, rows),
    word(0x28, 0x11, columns), word(0x28, 0x100, allocated), word(0x28, 0x101, allocated),
    word(0x28, 0x102, allocated - 1), word(0x28, 0x103, 0),
  ];
}
function sourceFile(instance, series, name, order, z, pixels = Buffer.alloc(8)) {
  return part10(CT, instance, [
    txt(8, 0x60, "CS", "CT"), txt(8, 0x103e, "LO", name),
    txt(0x20, 0xe, "UI", series), txt(0x20, 0x11, "IS", series === SOURCE_SERIES ? 1 : 2),
    txt(0x20, 0x13, "IS", order), txt(0x20, 0x32, "DS", "0\\0\\" + z),
    txt(0x20, 0x37, "DS", IOP), txt(0x20, 0x52, "UI", FOR),
    ...imageAttributes(4, 8),
    txt(0x28, 0x30, "DS", "0.8\\1.6"), txt(0x28, 0x1050, "DS", 1), txt(0x28, 0x1051, "DS", 2),
    txt(0x18, 0x1600, "CS", "RECTANGULAR"),
    txt(0x18, 0x1602, "IS", 3), txt(0x18, 0x1604, "IS", 4),
    txt(0x18, 0x1606, "IS", 1), txt(0x18, 0x1608, "IS", 2), word(0x18, 0x1622, 25700),
    longEl(0x7fe0, 0x10, "OB", pixels),
  ]);
}
function segFile(instance, label, z, referenced = SOURCE, type = "BINARY", square = false) {
  return part10(type === "LABELMAP" ? LABELMAP : SEG, instance, [
    txt(8, 0x60, "CS", "SEG"), txt(8, 0x103e, "LO", label),
    txt(0x20, 0xd, "UI", STUDY), txt(0x20, 0xe, "UI", SEG_SERIES), txt(0x20, 0x52, "UI", FOR),
    ...imageAttributes(3, type === "BINARY" ? 1 : 8, square ? 3 : 2),
    txt(0x28, 8, "IS", 1), txt(0x62, 1, "CS", type),
    ...(type === "FRACTIONAL" ? [word(0x62, 0xe, 255), txt(0x62, 0x10, "CS", "PROBABILITY")] : []),
    sq(0x62, 2, [word(0x62, 4, 1), txt(0x62, 5, "LO", label), word(0x62, 0xd, 65535, 32896, 32896)]),
    sq(0x5200, 0x9229, [
      sq(0x20, 0x9116, [txt(0x20, 0x37, "DS", IOP)]),
      sq(0x28, 0x9110, [txt(0x28, 0x30, "DS", square ? "1\\1" : "1.6\\0.8")]),
    ]),
    sq(0x5200, 0x9230, [
      sq(0x20, 0x9113, [txt(0x20, 0x32, "DS", (square ? "1\\1\\" : "0.8\\0.4\\") + z)]),
      sq(0x62, 0xa, [word(0x62, 0xb, 1)]),
      sq(8, 0x9124, [sq(8, 0x2112, [txt(8, 0x1150, "UI", CT), txt(8, 0x1155, "UI", referenced), txt(8, 0x1160, "IS", 1)])]),
    ]),
    // Native LSb-first bits 0–8 for the square, or 1 and 4 for the stripe.
    longEl(0x7fe0, 0x10, "OB", Buffer.from(type === "BINARY" ? (square ? [0xff, 1] : [0x12, 0]) :
      [0, type === "FRACTIONAL" ? 255 : 1, 0, 0, type === "FRACTIONAL" ? 255 : 1, 0])),
  ]);
}
function rtSource(instance, order, z) {
  return part10(CT, instance, [
    txt(8, 0x60, "CS", "CT"), txt(8, 0x103e, "LO", "RT Source"),
    txt(0x20, 0xe, "UI", SOURCE_SERIES), txt(0x20, 0x11, "IS", 1),
    txt(0x20, 0x13, "IS", order), txt(0x20, 0x32, "DS", "0\\0\\" + z),
    txt(0x20, 0x37, "DS", IOP), txt(0x20, 0x52, "UI", FOR),
    ...imageAttributes(4, 8, 3),
    txt(0x28, 0x30, "DS", "0.8\\1.6"), txt(0x28, 0x1050, "DS", 1), txt(0x28, 0x1051, "DS", 2),
    longEl(0x7fe0, 0x10, "OB", Buffer.alloc(12)),
  ]);
}

function rtFile(instance, name, points) {
  return part10(RT, instance, [
    txt(8, 0x60, "CS", "RTSTRUCT"), txt(8, 0x103e, "LO", name),
    txt(0x20, 0xe, "UI", "2.25.251150"),
    sq(0x3006, 0x20, [txt(0x3006, 0x22, "IS", 1), txt(0x3006, 0x24, "UI", FOR), txt(0x3006, 0x26, "LO", name)]),
    sq(0x3006, 0x39, [
      txt(0x3006, 0x2a, "IS", "255\\0\\0"),
      sq(0x3006, 0x40, [
        txt(0x3006, 0x42, "CS", "CLOSED_PLANAR"), txt(0x3006, 0x46, "IS", points.split("\\").length / 3),
        txt(0x3006, 0x50, "DS", points),
      ]),
      txt(0x3006, 0x84, "IS", 1),
    ]),
  ]);
}

function makeRtFixtures(root) {
  const directory = join(root, "rt");
  mkdirSync(directory);
  writeFileSync(join(directory, "000-base.dcm"), rtSource(SOURCE, 1, 0));
  writeFileSync(join(directory, "001-miss.dcm"), rtSource("2.25.251112", 2, 5));
  writeFileSync(join(directory, "002-rt.dcm"), rtFile(
    "2.25.251151", "RT Ring", "0\\0\\0\\3.2\\0\\0\\3.2\\1.6\\0\\0\\1.6\\0"
  ));
  writeFileSync(join(directory, "003-crossed.dcm"), rtFile(
    "2.25.251152", "Crossed RT Ring", "0\\0\\0\\3.2\\1.6\\0\\0\\1.6\\0\\3.2\\0\\0"
  ));
  writeFileSync(join(directory, "004-seg.dcm"), segFile("2.25.251141", "BINARY Style Control", 0));
  return directory;
}

function solidGrid(side) {
  const count = side * side;
  const points = Buffer.alloc(count * 12);
  const triangles = Buffer.alloc((side - 1) ** 2 * 24);
  let at = 0;
  for (let row = 0; row < side; row += 1) {
    for (let column = 0; column < side; column += 1) {
      const index = row * side + column;
      points.writeFloatLE(column / 128 - 2, index * 12);
      points.writeFloatLE(row / 128 - 2, index * 12 + 4);
      points.writeFloatLE(1, index * 12 + 8);
      if (row + 1 < side && column + 1 < side) {
        const first = index + 1;
        for (const vertex of [first, first + 1, first + side, first + 1, first + side + 1, first + side]) {
          triangles.writeUInt32LE(vertex, at);
          at += 4;
        }
      }
    }
  }
  assert.equal(at, triangles.length);
  return { count, points, triangles };
}

function solidFile(instance, name, frame, grid, presentation = "SURFACE") {
  const surface = (number, lab, { count, points, triangles }) => {
    return [
      word(0x62, 0xc, lab[0]),
      word(0x62, 0xd, ...lab),
      shortEl(0x66, 3, "UL", u32(number)),
      shortEl(0x66, 0xc, "FL", grid?.opacity ?? Buffer.from([0, 0, 128, 63])),
      txt(0x66, 0xd, "CS", presentation),
      sq(0x66, 0x11, [
        shortEl(0x66, 0x15, "UL", u32(count)),
        longEl(0x66, 0x16, "OF", points),
      ]),
      sq(0x66, 0x13, [longEl(0x66, 0x41, "OL", triangles)]),
    ];
  };
  const triangle = z => {
    const points = Buffer.alloc(36);
    [-2, -2, z, 2, -2, z, 0, 2, z].forEach((value, index) => points.writeFloatLE(value, index * 4));
    return { count: 3, points, triangles: Buffer.concat([u32(1), u32(2), u32(3)]) };
  };
  const red = [35580, 53666, 50858];
  // The small pair's overlapping triangles change depth order after a
  // half turn. The farther green triangle is always submitted last.
  const meshes = grid ? [surface(1, grid.lab ?? red, grid)] :
    [surface(1, red, triangle(1)), surface(2, [57562, 12512, 53710], triangle(3))];
  const references = meshes.map((_, index) => [shortEl(0x66, 0x2c, "UL", u32(index + 1))]);
  return part10(SURFACE, instance, [
    txt(8, 0x60, "CS", "SEG"), txt(8, 0x103e, "LO", name),
    txt(0x20, 0xe, "UI", "2.25.2516609"), txt(0x20, 0x52, "UI", frame),
    sq(0x62, 2, [
      word(0x62, 4, 1), txt(0x62, 5, "LO", name),
      shortEl(0x66, 0x2a, "UL", u32(meshes.length)),
      sq(0x66, 0x2b, ...references),
    ]),
    shortEl(0x66, 1, "UL", u32(meshes.length)),
    sq(0x66, 2, ...meshes),
  ]);
}

function makePlanarFixtures(root, testBinaryAndContour = false, testColourOrder = false) {
  const acquired = join(root, "planar");
  mkdirSync(acquired);
  for (const [series, number, name, value] of [
    [SOURCE_SERIES, 1, "Planar Source", testColourOrder ? 100 : 40],
    ["2.25.2517002", 2, "Replacement Source", 80],
  ]) {
    for (let z = 0; z < 5; z += 1) {
      const instance = `2.25.25171${number}${z}`;
      const pixels = Buffer.concat([Buffer.alloc(25, value), Buffer.alloc(1)]);
      writeFileSync(join(acquired, `${number}${z}.dcm`), part10(CT, instance, [
        txt(8, 0x60, "CS", "CT"), txt(8, 0x103e, "LO", name),
        txt(0x20, 0xe, "UI", series), txt(0x20, 0x11, "IS", number),
        txt(0x20, 0x13, "IS", z + 1), txt(0x20, 0x32, "DS", `0\\0\\${z}`),
        txt(0x20, 0x37, "DS", IOP), txt(0x20, 0x52, "UI", FOR),
        ...imageAttributes(5, 8, 5),
        txt(0x28, 0x30, "DS", "1\\1"), txt(0x28, 0x1050, "DS", 128), txt(0x28, 0x1051, "DS", 256),
        longEl(0x7fe0, 0x10, "OB", pixels),
      ]));
    }
  }
  const corners = [[1, 1, 2], [3, 1, 2], [3, 3, 2], [1, 3, 2]];
  writeFileSync(join(acquired, "30-rt.dcm"), rtFile("2.25.2517003", "Planar RT Ring", corners.flat().join("\\")));
  const points = Buffer.alloc(48);
  corners.flat().forEach((value, at) => points.writeFloatLE(value, 4 * at));
  // Both triangles lie in axial z=2. A shared diagonal does not draw.
  // The colour-order case uses the same CIELab red as the solid pair.
  // Other planar cases use neutral white. Surface opacity 0.5 gives alpha 128.
  writeFileSync(join(acquired, "40-surface.dcm"), solidFile("2.25.2517004", "Planar Surface", FOR, {
    count: 4, points, triangles: Buffer.concat([1, 2, 3, 1, 3, 4].map(u32)),
    lab: testColourOrder ? undefined : [65535, 32896, 32896],
    opacity: Buffer.from([0, 0, 0, 63]),
  }));
  if (testBinaryAndContour) {
    writeFileSync(join(acquired, "50-square-seg.dcm"), segFile(
      "2.25.2517005", "Filled BINARY Square", 2, "2.25.2517112", "BINARY", true,
    ));
    // This simple U-shaped ring is valid on axial z=2. Cutting it at
    // coronal y=2 makes distinct x=0..1 and x=3..4 intervals.
    const concave = [[0, 0, 2], [4, 0, 2], [4, 4, 2], [3, 4, 2],
      [3, 1, 2], [1, 1, 2], [1, 4, 2], [0, 4, 2]];
    writeFileSync(join(acquired, "60-concave-rt.dcm"), rtFile(
      "2.25.2517006", "Disjoint Cut Ring", concave.flat().join("\\"),
    ));
  }
  return { acquired, planar: true, testBinaryAndContour, testColourOrder };
}

function makeObliqueSurfaceFixtures(root) {
  const acquired = join(root, "oblique-surface");
  mkdirSync(acquired);
  const pixels = Buffer.concat([Buffer.alloc(25, 40), Buffer.alloc(1)]);
  for (let z = 0; z < 5; z += 1) {
    writeFileSync(join(acquired, `slice-${z}.dcm`), part10(CT, `2.25.251730${z}`, [
      txt(8, 0x60, "CS", "CT"), txt(8, 0x103e, "LO", "Planar Source"),
      txt(0x20, 0xe, "UI", SOURCE_SERIES), txt(0x20, 0x11, "IS", 1),
      txt(0x20, 0x13, "IS", z + 1), txt(0x20, 0x32, "DS", `-2\\0\\${z}`),
      txt(0x20, 0x37, "DS", IOP), txt(0x20, 0x52, "UI", FOR),
      ...imageAttributes(5, 8, 5),
      txt(0x28, 0x30, "DS", "1\\2"), txt(0x28, 0x1050, "DS", 128),
      txt(0x28, 0x1051, "DS", 256), longEl(0x7fe0, 0x10, "OB", pixels),
    ]));
  }
  const points = Buffer.alloc(36);
  [0, 0, 0, 4, 0, 0, 0, 4, 4].forEach((coordinate, index) => {
    points.writeFloatLE(coordinate, 4 * index);
  });
  writeFileSync(join(acquired, "triangle.dcm"), solidFile("2.25.2517310", "Crossing Surface", FOR, {
    count: 3, points, triangles: Buffer.concat([1, 2, 3].map(u32)),
    lab: [65535, 32896, 32896], opacity: Buffer.from([0, 0, 0, 63]),
  }));
  return { acquired, planar: true, obliqueSurface: true };
}

export function makeSolidFixtures(root, testPeer = false, testBudget = false, testUnsupported = false) {
  const acquired = join(root, "solid");
  mkdirSync(acquired);
  [0, 5, 10].forEach((z, index) => {
    const uid = Number(SOURCE.slice(5)) + index;
    writeFileSync(join(acquired, `00${index}-base.dcm`), sourceFile(
      "2.25." + uid, SOURCE_SERIES, "Surface Source", index + 1, z,
    ));
  });
  writeFileSync(join(acquired, "003-surface.dcm"), solidFile("2.25.2516611", "Opaque Pair", FOR));
  writeFileSync(join(acquired, "004-other-for.dcm"), solidFile("2.25.2516612", "Other Frame Pair", "2.25.2516699"));
  if (testUnsupported) {
    writeFileSync(join(acquired, "010-wireframe.dcm"), solidFile("2.25.2516620", "Recommended Wireframe", FOR,
      undefined, "WIREFRAME"));
  }
  if (testPeer) {
    const stripe = Buffer.from([1, 0, 1, 0, 1, 0, 1, 0]);
    [0, 5, 10].forEach((z, index) => writeFileSync(join(acquired, `00${index + 5}-peer.dcm`), sourceFile(
      "2.25." + (2516680 + index), "2.25.2516679", "Surface Peer", index + 1, z, stripe,
    )));
  }
  let budgetBytes = 0;
  if (testBudget) {
    const grid = solidGrid(640);
    const candidate = solidFile("2.25.2516613", "Oversized Mesh", FOR, grid);
    budgetBytes = candidate.length;
    // The reader admits valid finite geometry and normalizes the grid.
    // The simultaneous upload preflight prices a larger footprint.
    const cap = 64 * 1024 * 1024;
    const retained = grid.count * 24 + grid.triangles.length;
    const payload = grid.points.length + grid.triangles.length + 64;
    assert.ok(2 * budgetBytes + retained < cap);
    assert.ok(budgetBytes + retained + 2 * payload + grid.points.length + grid.triangles.length > cap);
    writeFileSync(join(acquired, "008-budget.dcm"), candidate);
    writeFileSync(join(acquired, "009-retry.dcm"), solidFile("2.25.2516614", "Opaque Retry Pair", FOR));
  }
  return { acquired, solid: true, testPeer, budgetBytes, testUnsupported };
}

export function makeSegFixtures(root) {
  const plain = join(root, "plain");
  const acquired = join(root, "acquired");
  mkdirSync(plain);
  mkdirSync(acquired);
  const initial = sourceFile(SOURCE, SOURCE_SERIES, "Acquired CT", 1, 0);
  writeFileSync(join(plain, "000-base.dcm"), initial);
  writeFileSync(join(acquired, "000-base.dcm"), initial);
  writeFileSync(join(acquired, "001-sparse.dcm"), sourceFile("2.25.251112", SOURCE_SERIES, "Acquired CT", 2, 5));
  writeFileSync(join(acquired, "002-other.dcm"), sourceFile("2.25.251131", "2.25.251130", "Other CT", 1, 10));
  writeFileSync(join(acquired, "003-compatible.dcm"), segFile("2.25.251141", "Compatible SEG", 0));
  writeFileSync(join(acquired, "004-conflict.dcm"), segFile("2.25.251142", "Conflicting SEG", 5));
  writeFileSync(join(acquired, "005-sparse.dcm"), sourceFile("2.25.251113", SOURCE_SERIES, "Acquired CT", 3, 10));
  writeFileSync(join(acquired, "006-centre.dcm"), segFile("2.25.251143", "Central SEG", 5, "2.25.251112"));
  writeFileSync(join(acquired, "007-fractional.dcm"), segFile("2.25.251145", "Fractional SEG", 0, SOURCE, "FRACTIONAL"));
  writeFileSync(join(acquired, "008-labelmap.dcm"), segFile("2.25.251146", "Label Map SEG", 0, SOURCE, "LABELMAP"));
  return { plain, acquired };
}

const source = [100, 100, 0, 0];
const fill = [100, 178, 0, 0];
const outline = [100, 255, 0, 0];
const hidden = [0, 128, 0, 0];

async function canvasEquals(page, row, capture = false) {
  const expected = [...row, ...row].flatMap(value => [value, value, value, 255]);
  const observed = await page.waitForFunction(({ values, capture }) => {
    const canvas = document.querySelector(".cell.active canvas.view");
    if (canvas?.width !== 4 || canvas?.height !== 2) return false;
    const data = canvas.getContext("2d").getImageData(0, 0, 4, 2).data;
    if (!data.every((byte, index) => byte === values[index])) return false;
    if (!capture) return true;
    const view = viewports[activeCell];
    return {
      rgba: Array.from(data),
      localStack: !view.remoteDisplayed && !view.mprShownSnap && view.paintedImage === currentImage(view) &&
        view.paintedImage?.file instanceof window.File,
      visible: canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) &&
        canvas.getClientRects().length > 0,
    };
  }, { values: expected, capture });
  try { return capture ? await observed.jsonValue() : undefined; } finally { await observed.dispose(); }
}

export async function acquiredOverlay(url, chromium, fixtures, receipts) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const errors = [];
    const actions = [];
    const previews = [];
    page.on("pageerror", error => errors.push(error.message));
    page.on("request", request => {
      const path = new URL(request.url()).pathname;
      if (path === "/overlay/acquired") actions.push(request.postData());
      if (path === "/preview") previews.push(request.headers()["x-ocelli-acquired-seg"]);
    });
    await page.goto(url);
    await page.locator("#folder").setInputFiles(fixtures.plain);
    await canvasEquals(page, source);
    assert.equal(await page.locator("#acquired-seg").count(), 0);
    assert.deepEqual(actions, []);
    assert.ok(previews.length > 0 && previews.every(revision => revision === undefined));

    await page.locator("#folder").setInputFiles(fixtures.acquired);
    await page.locator("#sidebar-tab-segmentation").click();
    await page.locator("#acquired-seg-apply").waitFor({ state: "visible" });
    await canvasEquals(page, source);
    assert.equal(await page.locator("#series-list button").count(), 2);
    assert.deepEqual(actions, []);
    await viewerAction(page.locator("#acquired-seg-file"), "selectOption", { label: "Compatible SEG" });
    await receipts?.reach(page);
    await viewerAction(page.locator("#acquired-seg-apply"), "click");
    const filled = await canvasEquals(page, fill, Boolean(receipts));
    const acceptedRevision = previews.find(revision => revision !== undefined);
    assert.ok(acceptedRevision);
    assert.match(actions.at(-1), /^select 0 /);

    await viewerAction(page.locator("#acquired-seg-file"), "selectOption", { label: "Conflicting SEG" });
    await viewerAction(page.locator("#acquired-seg-apply"), "click");
    await page.waitForFunction(() => document.getElementById("acquired-seg-status").textContent.includes("no coincident face-on"));
    await canvasEquals(page, fill);
    assert.ok(actions.at(-1).startsWith("select " + acceptedRevision + " "));
    await viewerAction(page.locator("#toggle-overlays"), "click");
    await canvasEquals(page, hidden);
    assert.equal(previews.filter(Boolean).at(-1), acceptedRevision);
    await viewerAction(page.locator("#toggle-overlays"), "click");
    await canvasEquals(page, fill);

    await page.keyboard.press("ArrowRight");
    await canvasEquals(page, source);
    await page.keyboard.press("ArrowLeft");
    await canvasEquals(page, fill);
    await viewerAction(page.locator("#acquired-seg-file"), "selectOption", { label: "Compatible SEG" });
    await viewerAction(page.locator("#acquired-seg-style"), "selectOption", "outline");
    await viewerAction(page.locator("#acquired-seg-apply"), "click");
    await canvasEquals(page, outline);
    await viewerAction(page.locator("#acquired-seg-clear"), "click");
    const cleared = await canvasEquals(page, source, Boolean(receipts));
    assert.match(actions.at(-1), /^clear /);
    receipts?.settle({ route: "native-acquired-canvas-2d", filled, cleared, acceptedRevision });
    await viewerAction(page.locator("#acquired-seg-style"), "selectOption", "fill");
    await viewerAction(page.locator("#acquired-seg-apply"), "click");
    await canvasEquals(page, fill);
    const beforeSwitch = previews.length;
    await page.getByRole("button", { name: /Other CT/ }).click();
    await canvasEquals(page, source);
    assert.match(actions.at(-1), /^clear /);
    assert.ok(previews.slice(beforeSwitch).every(revision => revision === undefined));
    assert.deepEqual(errors, []);
    return { acquiredOverlay: true, actions: actions.length };
  } finally {
    await browser.close();
  }
}

async function acquiredRtOverlay(url, chromium, fixture, receipts) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const requests = [];
    page.on("request", request => {
      const path = new URL(request.url()).pathname;
      if (path === "/overlay/acquired") requests.push(request.postData());
    });
    const errors = [];
    if (receipts) page.on("pageerror", error => errors.push(error.message));
    const pixels = async (ring = false, index = 0) => {
      const outline = new Set([0, 1, 2, 4, 6, 8, 9, 10]);
      const expected = Array.from({ length: 12 }, (_, index) =>
        [ring && outline.has(index) ? 255 : 0, 0, 0, 255]).flat();
      const bitmap = await page.waitForFunction(({ expected, index, observe }) => {
        const canvas = document.querySelector(".cell.active canvas.view");
        if (canvas?.width !== 4 || canvas.height !== 3) return false;
        const rgba = canvas.getContext("2d").getImageData(0, 0, 4, 3).data;
        if (!rgba.every((value, offset) => value === expected[offset])) return false;
        if (!observe) return true;
        const view = activeViewport();
        const image = view && currentImage(view);
        const sop = ["2.25.251111", "2.25.251112"][index];
        if (!image || view.mprMode || remoteOwns(view) || view.tileMode ||
            view.paintedImage !== image || view.viewIndex !== index || image.frame !== 0 ||
            image.info?.sopInstanceUid !== sop || !canvas.checkVisibility()) return false;
        return { rgba: Array.from(rgba), viewport: view.cell, load: view.loadToken,
          serial: view.paintedRevision, index: view.viewIndex, sop, frame: image.frame };
      }, { expected, index, observe: Boolean(receipts) });
      try { return receipts ? await bitmap.jsonValue() : undefined; } finally { await bitmap.dispose(); }
    };
    const route = (response, path) => new URL(response.url()).pathname === path && response.ok();
    const assertOutline = async (style) => {
      assert.equal(await style.inputValue(), "outline");
      assert.equal(await style.isDisabled(), true);
    };
    await page.goto(url);
    await page.locator("#folder").setInputFiles(fixture);
    const base = await pixels();
    const picker = page.locator("#acquired-seg-file");
    const style = page.locator("#acquired-seg-style");
    const apply = page.locator("#acquired-seg-apply");
    const clear = page.locator("#acquired-seg-clear");
    assert.equal(await page.locator("#series-list button").count(), 1);
    assert.deepEqual(requests, []);
    await viewerAction(picker, "selectOption", { label: "BINARY Style Control" });
    await viewerAction(style, "selectOption", "fill");
    await viewerAction(picker, "selectOption", { label: "RT Ring" });
    await assertOutline(style);
    await receipts?.reach(page);
    const accepted = receipts && page.waitForResponse(response => route(response, "/overlay/acquired"));
    const preview = receipts && page.waitForResponse(response => route(response, "/preview") &&
      Boolean(response.request().headers()["x-ocelli-acquired-seg"]) &&
      response.headers()["x-ocelli-channels"] === "3");
    await apply.click();
    const ring = await pixels(true);
    const selection = requests.at(-1);
    assert.match(selection, /^select 0 \S+ outline\n/u);
    let native;
    if (receipts) {
      const { revision } = await (await accepted).json();
      const reply = await preview;
      const request = reply.request().headers();
      native = { revision, selection, previewRevision: request["x-ocelli-acquired-seg"],
        source: request["x-ocelli-file"] + " " + request["x-ocelli-frame"],
        status: reply.status(), rgb: Array.from(await reply.body()),
        extent: [reply.headers()["x-ocelli-width"], reply.headers()["x-ocelli-height"]],
        channels: reply.headers()["x-ocelli-channels"] };
    }

    await viewerAction(picker, "selectOption", { label: "Crossed RT Ring" });
    await assertOutline(style);
    const refusal = page.waitForResponse(response =>
      new URL(response.url()).pathname === "/overlay/acquired" && !response.ok());
    await apply.click();
    const refusalReply = await refusal;
    const refusalName = await refusalReply.headerValue("x-ocelli-error");
    assert.equal(refusalName, "seg-contour");
    await page.getByText("the RT contour cannot be drawn on the acquired plane").waitFor();
    const retained = await pixels(true);
    await page.locator("#scrub").evaluate(input => {
      input.value = "1";
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    const offPlane = await pixels(false, 1);
    await page.locator("#scrub").evaluate(input => {
      input.value = "0";
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    const restored = await pixels(true);
    const released = receipts && page.waitForResponse(response => route(response, "/overlay/acquired"));
    await clear.click();
    const cleared = await pixels();
    assert.match(requests.at(-1), /^clear /u);
    if (receipts) native.clearAction = (await released).request().postData();
    await viewerAction(picker, "selectOption", { label: "BINARY Style Control" });
    assert.equal(await style.isDisabled(), false);
    assert.equal(await style.inputValue(), "fill");
    if (receipts) {
      assert.deepEqual(errors, []);
      receipts.settle({ route: "native-acquired-canvas-2d", native, base, ring, retained,
        refusalName, refusalAction: refusalReply.request().postData(), offPlane, restored, cleared });
    }
    return { acquiredRtRing: true, requests: requests.length };
  } finally {
    await browser.close();
  }
}

async function acquiredSurfaceOverlay(url, chromium, fixture, receipts) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.goto(url);
    await page.locator("#folder").setInputFiles(fixture);
    await page.getByRole("button", { name: /Planar Source/u }).click();

    // PS3.3 C.7.6.2.1.1 and C.27. Two triangles in patient z=2 span
    // x,y=1..3 on the 1 mm acquired grid. Their shared diagonal is interior.
    // Neutral 255 at alpha 128 over the source byte 40 rounds to 148.
    const edge = [6, 7, 8, 11, 13, 16, 17, 18];
    const pixels = async (slice, outlined = false) => {
      const expected = Array.from({ length: 25 }, (_, index) => {
        const value = outlined && edge.includes(index) ? 148 : 40;
        return [value, value, value, 255];
      }).flat();
      const bitmap = await page.waitForFunction(({ expected, slice }) => {
        const view = activeViewport();
        if (!view || view.mprMode || remoteOwns(view) || view.viewIndex !== slice ||
            view.paintedImage !== currentImage(view) || view.paintedImage?.file.name !== `1${slice}.dcm`) return null;
        const canvas = document.querySelector(".cell.active canvas.view");
        if (canvas?.width !== 5 || canvas.height !== 5 || !canvas.checkVisibility()) return null;
        const rgba = Array.from(canvas.getContext("2d").getImageData(0, 0, 5, 5).data);
        return rgba.every((byte, index) => byte === expected[index]) ? rgba : null;
      }, { expected, slice });
      try { return await bitmap.jsonValue(); } finally { await bitmap.dispose(); }
    };
    const route = (response, path) => new URL(response.url()).pathname === path && response.ok();
    const scrub = page.locator("#scrub");
    await pixels(0);
    await scrub.evaluate(input => {
      input.value = "2";
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    const base = await pixels(2);
    const picker = page.locator("#acquired-seg-file");
    const style = page.locator("#acquired-seg-style");
    const apply = page.locator("#acquired-seg-apply");
    const clear = page.locator("#acquired-seg-clear");
    await viewerAction(picker, "selectOption", { label: "Planar Surface" });
    assert.equal(await style.inputValue(), "outline");
    assert.equal(await style.isDisabled(), true);
    assert.equal(await apply.isVisible(), true);
    assert.equal(await apply.isEnabled(), true);

    await receipts?.reach(page);
    const selected = page.waitForResponse(response => route(response, "/overlay/acquired"));
    const preview = page.waitForResponse(response => route(response, "/preview") &&
      Boolean(response.request().headers()["x-ocelli-acquired-seg"]) &&
      response.headers()["x-ocelli-channels"] === "3");
    await apply.click();
    const accepted = await selected;
    const [action, ...sources] = accepted.request().postData().split("\n");
    assert.match(action, /^select 0 \S+ outline$/u);
    assert.equal(new Set(sources).size, 5);
    assert.equal(sources.length, 5);
    assert.ok(sources.every(source => /^\S+ 0$/u.test(source)));
    const { revision } = await accepted.json();
    assert.match(revision, /^[1-9][0-9]*$/u);
    const painted = (await preview).request().headers();
    assert.equal(painted["x-ocelli-acquired-seg"], revision);
    assert.equal(painted["x-ocelli-file"] + " " + painted["x-ocelli-frame"], sources[2]);
    await page.getByText("Segmentation overlay shown.", { exact: true }).waitFor();
    const outlined = await pixels(2, true);

    await page.evaluate(() => document.activeElement?.blur());
    await page.keyboard.press("ArrowRight");
    const offPlane = await pixels(3);
    await page.keyboard.press("ArrowLeft");
    const returned = await pixels(2, true);
    const released = page.waitForResponse(response => route(response, "/overlay/acquired"));
    await clear.click();
    const clearAction = (await released).request().postData();
    assert.equal(clearAction, "clear " + revision);
    await page.getByText("Overlay cleared.", { exact: true }).waitFor();
    const cleared = await pixels(2);
    assert.deepEqual(returned, outlined);
    assert.deepEqual(offPlane, base);
    assert.deepEqual(cleared, base);
    assert.deepEqual(errors, []);
    const result = { acquiredSurface: true, route: "native-acquired-canvas-2d", source: "Planar Source",
      revision, base, outlined, offPlane, returned, cleared };
    receipts?.settle({ ...result, action, sources, previewRevision: painted["x-ocelli-acquired-seg"],
      previewFrame: painted["x-ocelli-file"] + " " + painted["x-ocelli-frame"], clearAction });
    return result;
  } finally {
    await browser.close();
  }
}

async function mprCanvasRow(page, expected, columns = expected.length, atColumns = null, peer = null) {
  const canvas = peer || page.locator(".cell.active canvas.mpr-plane");
  await canvas.waitFor({ state: "visible" });
  let observed;
  for (let attempt = 0; attempt < 20; attempt += 1) {
    const screenshot = (await canvas.screenshot()).toString("base64");
    observed = await page.evaluate(async ({ png, columns, atColumns }) => {
      const bytes = Uint8Array.from(window.atob(png), byte => byte.charCodeAt(0));
      const bitmap = await window.createImageBitmap(new window.Blob([bytes], { type: "image/png" }));
      const readback = new window.OffscreenCanvas(bitmap.width, bitmap.height);
      const ctx = readback.getContext("2d");
      ctx.drawImage(bitmap, 0, 0);
      bitmap.close();
      const indices = atColumns ?? Array.from({ length: columns }, (_, column) => column);
      return indices.map(column => Array.from(ctx.getImageData(
        Math.floor(readback.width * (column + 0.5) / columns),
        Math.floor(readback.height * (atColumns ? 0.5 : 0.25)), 1, 1
      ).data));
    }, { png: screenshot, columns, atColumns });
    if (expected.every((value, index) =>
      observed[index].every((byte, lane) => byte === (lane === 3 ? 255 : value)))) return observed;
  }
  assert.deepEqual(observed, expected.map(value => [value, value, value, 255]));
  return observed;
}

const SOLID_WEBGL_WRAP = `
(() => {
  const get = self.OffscreenCanvas.prototype.getContext;
  self.OffscreenCanvas.prototype.getContext = function (kind, ...args) {
    const context = get.call(this, kind, ...args);
    if (kind === "webgl2" && context) {
      const info = context.getExtension("WEBGL_debug_renderer_info");
      const renderer = context.getParameter(info ? info.UNMASKED_RENDERER_WEBGL : context.RENDERER);
      console.log("[gpucount] WebGL2 " + renderer);
    }
    return context;
  };
})();
`;

async function planarPixels(page, background, marked = [], colour = [255, 0, 0, 255], centre = null) {
  // The fixture is a 5-by-5 patient plane with one-millimetre voxels.
  // Probe all pixel centres of the actual worker-owned canvas.
  const base = [background, background, background, 255];
  const expected = Array.from({ length: 25 }, (_, index) => marked.includes(index) ? colour : base);
  if (centre !== null) expected[12] = centre;
  const bitmap = await page.waitForFunction(values => {
    const view = viewports[activeCell];
    const canvas = view?.mprCanvas;
    if (!canvas || !canvas.width || canvas.width !== canvas.height ||
        view.mprShownSnap?.seq !== view.mprSendSeq || view.mprResizeDirty || view.mprPlaneDirty) return null;
    const onePixel = new window.OffscreenCanvas(1, 1).getContext("2d", { willReadFrequently: true });
    const actual = [];
    for (let index = 0; index < 25; index += 1) {
      const column = index % 5;
      const row = Math.floor(index / 5);
      onePixel.drawImage(canvas, Math.floor(canvas.width * (column + 0.5) / 5),
        Math.floor(canvas.height * (row + 0.5) / 5), 1, 1, 0, 0, 1, 1);
      actual.push(Array.from(onePixel.getImageData(0, 0, 1, 1).data));
    }
    window.planarActualPixels = actual;
    return actual.every((pixel, index) => pixel.every((value, lane) => value === values[index][lane])) ? actual : null;
  }, expected).catch(async error => {
    const state = await page.evaluate(() => {
      const view = viewports[activeCell];
      return { mode: view?.mprShownSnap?.mode, index: view?.mprShownSnap?.index,
        dimensions: [view?.mprCanvas?.width, view?.mprCanvas?.height], pixels: window.planarActualPixels };
    });
    throw new Error("The drawn planar bitmap did not match " + JSON.stringify({ expected, state }), { cause: error });
  });
  try { return await bitmap.jsonValue(); } finally { await bitmap.dispose(); }
}

async function exercisePlanarColourOrder(page) {
  await page.waitForFunction(() => viewports[activeCell]?.mprShownSnap?.mode === "axial" &&
    viewports[activeCell].mprShownSnap.index === 2);
  const base = await planarPixels(page, 100);
  await viewerAction(page.locator("#acquired-seg-file"), "selectOption", { label: "Planar Surface" });
  await viewerAction(page.locator("#acquired-seg-style"), "selectOption", "outline");
  await viewerAction(page.locator("#acquired-seg-apply"), "click");
  await page.waitForFunction(() => viewports[activeCell]?.mprSeg?.revision === 1);
  // Straight alpha over the already windowed byte 100. At alpha 128,
  // (255 * 128 + 100 * 127) / 255 rounds to 178 and 100 * 127 / 255 to 50.
  const boundary = [6, 7, 8, 11, 13, 16, 17, 18];
  const blended = await planarPixels(page, 100, boundary, [178, 50, 50, 255]);
  await viewerAction(page.locator("#acquired-seg-clear"), "click");
  await page.waitForFunction(() => viewports[activeCell]?.mprSeg?.revision === 2);
  const cleared = await planarPixels(page, 100);
  assert.deepEqual(cleared, base);
  return { mprColourOrder: true, base, blended, cleared };
}

async function exerciseBinaryAndContour(page, plane) {
  const picker = page.locator("#acquired-seg-file");
  const style = page.locator("#acquired-seg-style");
  const apply = page.locator("#acquired-seg-apply");
  const revision = (value) => page.waitForFunction(expected => viewports[activeCell]?.mprSeg?.revision === expected, value);
  const ring = [6, 7, 8, 11, 13, 16, 17, 18];
  const white = [255, 255, 255, 255];
  await page.waitForFunction(() => viewports[activeCell]?.mprShownSnap?.mode === "axial" &&
    viewports[activeCell].mprShownSnap.index === 2);
  await planarPixels(page, 40);

  await viewerAction(picker, "selectOption", { label: "Filled BINARY Square" });
  await viewerAction(style, "selectOption", "both");
  await apply.click();
  await revision(1);
  // The nine source bits cover x=1..3 and y=1..3. Only the centre
  // has four same-label neighbours. Its alpha-128 white blends to 148.
  const fillAndOutline = await planarPixels(page, 40, ring, white, [148, 148, 148, 255]);
  await viewerAction(style, "selectOption", "outline");
  await apply.click();
  await revision(2);
  const outline = await planarPixels(page, 40, ring, white);

  await choosePicker(page, plane, "coronal");
  await page.waitForFunction(() => viewports[activeCell]?.mprShownSnap?.mode === "coronal" &&
    viewports[activeCell].mprShownSnap.index === 2);
  await viewerAction(picker, "selectOption", { label: "Planar RT Ring" });
  await apply.click();
  await revision(3);
  const chord = [11, 12, 13];
  const held = await planarPixels(page, 40, chord);
  await viewerAction(picker, "selectOption", { label: "Disjoint Cut Ring" });
  await apply.click();
  await page.waitForFunction(() => document.getElementById("acquired-seg-status").textContent.includes("seg-contour"));
  const refusal = await page.evaluate(() => window.segVolumeReplies.find(reply => reply.name === "seg-contour"));
  assert.match(await page.locator("#acquired-seg-status").textContent(), /seg-contour/u);
  assert.equal(refusal?.code, 94);
  assert.equal(refusal.ok, false);
  await revision(3);
  assert.deepEqual(await planarPixels(page, 40, chord), held);

  await viewerAction(page.locator("#acquired-seg-clear"), "click");
  await revision(4);
  await planarPixels(page, 40);
  return { fillAndOutline, outline, held, contourRefused: refusal.name, cleared: true };
}

function installPlanarReplyHold() {
  const NativeWorker = window.Worker;
  const state = window.planarReplyTrace = { holdNext: false, pending: null, held: null, releases: [] };
  window.Worker = class extends NativeWorker {
    constructor(url, options) {
      super(url, options);
      this.isPlanarVolume = new URL(url, location.href).pathname === "/volume-worker.js";
      if (!this.isPlanarVolume) return;
      this.addEventListener("message", event => {
        const message = event.data;
        if (!state.pending || message?.kind !== "status" || state.pending.id !== message.id) return;
        state.pending = null;
        state.held = message;
        // Delay only delivery to the page's real onmessage handler. The
        // worker has already drawn and remains free to release and rebind.
        event.stopImmediatePropagation();
        window.deliverPlanarReply = () => {
          window.deliverPlanarReply = null;
          this.dispatchEvent(new window.MessageEvent("message", { data: message }));
        };
      });
    }

    postMessage(message, ...options) {
      if (this.isPlanarVolume && state.holdNext && message.kind === "seg-selection") {
        state.holdNext = false;
        const { id, series, viewport, generation, residencyId } = message;
        state.pending = { id, series, viewport, generation, residencyId };
      }
      if (this.isPlanarVolume && message.kind === "release") state.releases.push(message);
      return super.postMessage(message, ...options);
    }
  };
}

async function paintedPlanarOwner(page) {
  return page.evaluate(() => {
    const view = viewports[activeCell];
    const canvas = view.mprCanvas;
    const bound = window.segVolumeReplies.find(reply => reply.ok && reply.viewport === view.cell &&
      reply.generation === view.mprGeneration && typeof reply.gpu === "number");
    return {
      viewport: view.cell, generation: view.mprGeneration, residency: view.mprResidency,
      boundViewport: bound?.viewport, boundGeneration: bound?.generation, gpu: bound?.gpu,
      local: !view.mprRemote && currentImage(view)?.file instanceof window.File,
      visible: canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) &&
        canvas.getClientRects().length > 0,
      mode: view.mprShownSnap?.mode, index: view.mprShownSnap?.index,
      revision: view.mprSeg?.revision, thickness: view.mprThicknessMm,
    };
  });
}

async function exercisePlanarOverlay(page, plane, receipts) {
  const picker = page.locator("#acquired-seg-file");
  const apply = page.locator("#acquired-seg-apply");
  const clear = page.locator("#acquired-seg-clear");
  const selectorState = () => page.evaluate(() => {
    const view = viewports[activeCell];
    return { generation: view.mprGeneration, residency: view.mprResidency, revision: view.mprSeg?.revision ?? 0 };
  });
  const mode = async (name) => {
    if (await plane.inputValue() !== name) await choosePicker(page, plane, name);
    await page.waitForFunction(value => {
      const { mprShownSnap, mprSendSeq } = viewports[activeCell];
      return mprShownSnap?.mode === value && mprShownSnap.index === 2 && mprShownSnap.seq === mprSendSeq;
    }, name);
  };
  const step = async (key, index) => {
    await page.evaluate(() => document.activeElement?.blur());
    await page.keyboard.press(key);
    await page.waitForFunction(value => {
      const view = viewports[activeCell];
      return view.mprShownSnap?.index === value && view.mprShownSnap.seq === view.mprSendSeq;
    }, index);
  };
  const ring = [6, 7, 8, 11, 13, 16, 17, 18];
  const chord = [11, 12, 13];
  await mode("axial");
  await planarPixels(page, 40);
  await viewerAction(picker, "selectOption", { label: "Planar RT Ring" });
  assert.equal(await page.locator("#acquired-seg-style").inputValue(), "outline");
  await receipts?.reach(page);
  await apply.click();
  await page.waitForFunction(() => viewports[activeCell].mprSeg?.revision === 1);
  const rtRing = await planarPixels(page, 40, ring);
  const axial = receipts && await paintedPlanarOwner(page);
  // Coronal y=2 intersects the axial ring at z=2 from x=1 to x=3.
  await mode("coronal");
  const rtChord = await planarPixels(page, 40, chord);
  const coronal = receipts && await paintedPlanarOwner(page);
  await step("ArrowRight", 3);
  await step("ArrowRight", 4);
  await planarPixels(page, 40);
  await mode("axial");
  await planarPixels(page, 40, ring);
  await clear.click();
  await page.waitForFunction(() => viewports[activeCell].mprSeg?.revision === 2);
  const cleared = await planarPixels(page, 40);
  if (receipts) {
    receipts.settle({ route: "worker-local-mpr-2d", ring: rtRing, chord: rtChord, cleared,
      axial, coronal, clearOwner: await paintedPlanarOwner(page) });
  }

  await viewerAction(picker, "selectOption", { label: "Planar Surface" });
  await viewerAction(page.locator("#acquired-seg-style"), "selectOption", "outline");
  await apply.click();
  await page.waitForFunction(() => viewports[activeCell].mprSeg?.revision === 3);
  // Source byte 40 and white 255 at 128/255 opacity round to 148.
  const surface = await planarPixels(page, 40, ring, [148, 148, 148, 255]);
  await step("ArrowRight", 3);
  await planarPixels(page, 40);
  await step("ArrowLeft", 2);
  await planarPixels(page, 40, ring, [148, 148, 148, 255]);

  const old = await selectorState();
  await viewerAction(picker, "selectOption", { label: "Planar RT Ring" });
  await page.evaluate(() => { window.planarReplyTrace.holdNext = true; });
  await apply.click();
  const heldHandle = await page.waitForFunction(() => window.planarReplyTrace.held);
  const held = await heldHandle.jsonValue();
  await heldHandle.dispose();
  assert.equal(held.kind, "status");
  assert.equal(held.ok, true);
  assert.equal(held.generation, old.generation);
  assert.equal(held.residencyId, old.residency);
  assert.equal(held.segRevision, old.revision + 1);
  assert.deepEqual(await selectorState(), old);
  await planarPixels(page, 40, ring);
  await page.getByRole("button", { name: /Replacement Source/u }).click();
  await page.waitForFunction(({ generation, residency }) => {
    const view = viewports[activeCell];
    return view.mprGeneration > generation && view.mprResidency && view.mprResidency !== residency &&
      view.mprShownSnap?.mode === "axial" && view.mprShownSnap.index === 2 && view.mprShownSnap.seq === view.mprSendSeq;
  }, old);
  await planarPixels(page, 80);
  const beforeRelease = await selectorState();
  const releaseHandle = await page.waitForFunction(({ generation, series, viewport }) => {
    const request = window.planarReplyTrace.releases.find(item =>
      item.generation === generation && item.series === series && item.viewport === viewport);
    return request && window.segVolumeReplies.find(reply => reply.id === request.id && reply.ok && reply.released);
  }, held);
  const release = await releaseHandle.jsonValue();
  await releaseHandle.dispose();
  await page.evaluate(() => window.deliverPlanarReply());
  await page.waitForFunction(() => !document.getElementById("acquired-seg-apply").disabled);
  assert.deepEqual(await selectorState(), beforeRelease);
  assert.equal(beforeRelease.revision, 0);
  await planarPixels(page, 80);
  await apply.click();
  await page.waitForFunction(() => viewports[activeCell].mprSeg?.revision === 1);
  await planarPixels(page, 80, ring);
  return { rtRing, rtChord, surface, released: release.id, stale: held.id, replacementRevision: 1 };
}

async function surfaceGridPixels(page, fields, expected) {
  const handle = await page.waitForFunction(({ fields, expected }) => {
    const view = viewports[activeCell];
    const canvas = view?.mprCanvas;
    const shown = view?.mprShownSnap;
    const { mode, vertical, columns, rows } = fields;
    if (!canvas?.width || !canvas.height || !canvas.getClientRects().length ||
        shown?.mode !== mode || shown.vertical !== vertical || shown.horizontal !== 0 ||
        shown.facts?.width !== columns || shown.facts?.height !== rows ||
        shown.seq !== view.mprSendSeq || view.mprResizeDirty || view.mprPlaneDirty) return null;
    const context = new window.OffscreenCanvas(1, 1).getContext("2d", { willReadFrequently: true });
    const pixels = [];
    for (let row = 0; row < rows; row += 1) {
      for (let column = 0; column < columns; column += 1) {
        context.drawImage(canvas, Math.floor(canvas.width * (column + 0.5) / columns),
          Math.floor(canvas.height * (row + 0.5) / rows), 1, 1, 0, 0, 1, 1);
        pixels.push(Array.from(context.getImageData(0, 0, 1, 1).data));
      }
    }
    window.surfaceGridObservation = { stamp: shown, pixels };
    if (pixels.some((pixel, index) => pixel.some((value, lane) =>
      value !== expected[index][lane]))) return null;
    return { columns, rows, index: shown.index, pixels };
  }, { fields, expected }).catch(async error => {
    const prior = await page.evaluate(() => window.surfaceGridObservation ?? null);
    throw new Error("Surface bitmap mismatch " + JSON.stringify({ fields, expected, prior }), { cause: error });
  });
  try { return await handle.jsonValue(); } finally { await handle.dispose(); }
}

async function exerciseObliqueSurface(page, plane) {
  const picker = page.locator("#acquired-seg-file");
  const apply = page.locator("#acquired-seg-apply");
  const clear = page.locator("#acquired-seg-clear");
  const revision = (expected) => page.waitForFunction(value =>
    viewports[activeCell]?.mprSeg?.revision === value, expected);
  const base = [40, 40, 40, 255];
  const cut = [148, 148, 148, 255];
  const withCut = (prior, marked) => prior.map((pixel, index) => {
    if (!marked.includes(index)) return pixel;
    assert.deepEqual(pixel, base, "the expected stroke lies within the acquired volume");
    return cut;
  });

  const axial = { mode: "axial", vertical: 0, columns: 5, rows: 5 };
  const cleanAxial = await surfaceGridPixels(page, axial, Array.from({ length: 25 }, () => base));
  assert.equal(cleanAxial.index, 2);
  await viewerAction(picker, "selectOption", { label: "Crossing Surface" });
  await viewerAction(page.locator("#acquired-seg-style"), "selectOption", "outline");
  await apply.click();
  await revision(1);
  // z=2 intersects S between (0,2,2) and (2,2,2). At 2 mm
  // column spacing and x=-2 origin those are columns 1 and 2.
  const axialCut = await surfaceGridPixels(page, axial, withCut(cleanAxial.pixels, [11, 12]));
  await clear.click();
  await revision(2);
  await surfaceGridPixels(page, axial, cleanAxial.pixels);

  await choosePicker(page, plane, "oblique");
  const angle = page.locator(".cell.active .mpr-angle-y");
  await angle.fill("40");
  await angle.press("Enter");
  const tilted = { mode: "oblique", vertical: 40, columns: 11, rows: 5 };
  // z = 2 + sin(40°) * (column - 5). The sampling extent is [-0.5, 4.5),
  // so columns 0, 1, 9 and 10 must already be black on the visible canvas.
  const outside = [0, 0, 0, 255];
  const cleanTilted = await surfaceGridPixels(page, tilted, Array.from({ length: 55 }, (_, index) => {
    const column = index % 11;
    return column >= 2 && column <= 8 ? base : outside;
  }));
  await viewerAction(picker, "selectOption", { label: "Crossing Surface" });
  await apply.click();
  await revision(3);
  // The turned plane obeys z-2=tan(40°)(x-2). S lies in z=y.
  // Endpoints project to (2.389...,0.3218...) and (5,2). The snapped
  // centres and two intervening cells form rows [0,1,1,2].
  const obliqueCut = await surfaceGridPixels(page, tilted,
    withCut(cleanTilted.pixels, [2, 14, 15, 27]));
  await clear.click();
  await revision(4);
  await surfaceGridPixels(page, tilted, cleanTilted.pixels);
  return { axialCut, obliqueCut, cleared: true };
}

// The device reports a recoverable loss while the old physical device is
// destroyed. A subsequent camera action needs a new device and mesh.
const SOLID_RECOVERY_WRAP = `
(() => {
  if (!self.GPUAdapter) return;
  const requestDevice = self.GPUAdapter.prototype.requestDevice;
  const channel = new BroadcastChannel("ocelli-f251-solid-device");
  let active = null;
  channel.onmessage = ({ data }) => {
    if (data !== "retire" || !active) return;
    const { device, notify } = active;
    active = null;
    notify({ reason: "unknown", message: "Synthetic F-251 recovery notification" });
    device.destroy();
    channel.postMessage("retired");
  };
  self.GPUAdapter.prototype.requestDevice = async function (descriptor) {
    const device = await requestDevice.call(this, descriptor);
    if (descriptor?.label !== "ocelli device") return device;
    let notify;
    const notice = new Promise((resolve) => { notify = resolve; });
    Object.defineProperty(device, "lost", { value: Promise.race([notice, device.lost]) });
    active = { device, notify };
    return device;
  };
})();
`;

async function retireSolidDevice(page) {
  await page.evaluate(() => new Promise((resolve, reject) => {
    const channel = new window.BroadcastChannel("ocelli-f251-solid-device");
    const timer = setTimeout(() => {
      channel.close();
      reject(new Error("No solid device retirement acknowledgment."));
    }, 5000);
    channel.onmessage = ({ data }) => {
      if (data !== "retired") return;
      clearTimeout(timer);
      channel.close();
      resolve();
    };
    channel.postMessage("retire");
  }));
}

async function solidOnCanvas(page, channel) {
  const canvas = page.locator(".cell.active canvas.mpr-plane");
  let result;
  for (let attempt = 0; attempt < 20; attempt += 1) {
    const png = (await canvas.screenshot()).toString("base64");
    result = await page.evaluate(async ({ png, channel }) => {
      const bytes = Uint8Array.from(window.atob(png), value => value.charCodeAt(0));
      const bitmap = await window.createImageBitmap(new window.Blob([bytes], { type: "image/png" }));
      const readback = new window.OffscreenCanvas(bitmap.width, bitmap.height);
      const ctx = readback.getContext("2d");
      ctx.drawImage(bitmap, 0, 0);
      bitmap.close();
      const { width, height } = readback;
      const centre = Array.from(ctx.getImageData(Math.floor(width / 2), Math.floor(height / 2), 1, 1).data);
      const { data } = ctx.getImageData(0, 0, width, height);
      let covered = 0;
      let sumX = 0;
      for (let offset = 0; offset < data.length; offset += 4) {
        if (data[offset + channel] > 185 && data[offset + 1 - channel] < 65 && data[offset + 2] < 65) {
          covered += 1;
          sumX += offset / 4 % width;
        }
      }
      return { centre, covered, width, height, horizontalCentroid: covered ? sumX / covered : null };
    }, { png, channel });
    if (result.centre[channel] > 185 && result.centre[1 - channel] < 65 && result.centre[2] < 65 &&
        result.centre[3] === 255) return result;
  }
  assert.fail("expected an opaque surface centre in channel " + channel + ": " + JSON.stringify(result));
}

async function openSolidPeer(page) {
  const first = page.locator('.cell[data-cell="0"]');
  const second = page.locator('.cell[data-cell="1"]');
  await viewerAction(page.locator("#layout"), "click");
  await page.locator('#layout-picker [aria-label="2 by 1"]').click();
  await second.click();
  await page.locator("#series-list button", { hasText: "Surface Peer" }).click();
  await page.waitForFunction(() => Boolean(viewports[1]?.paintedImage));
  await choosePicker(page, second.locator(".mpr-select"), "acquired");
  await page.waitForFunction(() => viewports[1]?.mprShownSnap?.mode === "acquired");
  const canvas = second.locator("canvas.mpr-plane");
  await mprCanvasRow(page, [255, 0, 255, 0], 4, null, canvas);
  await first.click();
  return canvas;
}

async function exerciseSolidBudget(page, tier, first, canvas, peer, bytes) {
  const picker = page.locator("#acquired-seg-file");
  const apply = page.locator("#acquired-seg-apply");
  const notice = page.locator("#acquired-seg-status");
  const state = () => page.evaluate(() => {
    const vp = viewports[activeCell];
    const { generation, residencyId, revision } = vp.mprSeg;
    return { cell: vp.cell, generation, residencyId, revision, mode: vp.mprShownSnap.mode };
  });
  const held = await state();
  const prior = await canvas.screenshot();
  const other = await peer.screenshot();
  await viewerAction(picker, "selectOption", { label: "Oversized Mesh" });
  await apply.click();
  await page.waitForFunction(() => document.getElementById("acquired-seg-status").textContent.includes("seg-budget"));
  const pair = await page.evaluate(length => {
    const request = window.segBudgetRequests.find(entry => entry.bytes === length);
    return { request, reply: window.segVolumeReplies.find(entry => entry.id === request?.id) };
  }, bytes);
  const { id, ...request } = pair.request;
  assert.deepEqual(request, {
    viewport: held.cell, generation: held.generation, residencyId: held.residencyId,
    revision: held.revision, bytes,
  });
  assert.deepEqual(pair.reply, {
    kind: "status", id, ok: false, viewport: held.cell, generation: held.generation,
    residencyId: held.residencyId, code: 88, name: "seg-budget",
  });
  assert.match(await notice.textContent(), /seg-budget/u);
  assert.deepEqual(await state(), held);
  assert.deepEqual(await canvas.screenshot(), prior);
  assert.deepEqual(await peer.screenshot(), other);

  await page.setViewportSize({ width: 1240, height: 780 });
  await page.waitForFunction(({ width, height }) => {
    const box = viewports[activeCell]?.mprSeg?.box;
    return box && box[0] !== width && box[1] !== height;
  }, first);
  const resized = await solidOnCanvas(page, 0);
  assert.ok(resized.width < first.width && resized.height < first.height);
  assert.deepEqual(await state(), held);

  await viewerAction(picker, "selectOption", { label: "Opaque Retry Pair" });
  await apply.click();
  await page.waitForFunction(revision => viewports[activeCell]?.mprSeg?.revision === revision, held.revision + 1);
  assert.deepEqual(await solidOnCanvas(page, 0), resized);
  await mprCanvasRow(page, [255, 0, 255, 0], 4, null, peer);

  await viewerAction(page.locator("#acquired-seg-clear"), "click");
  await page.waitForFunction(revision => viewports[activeCell]?.mprShownSnap?.mode === "acquired" &&
    viewports[activeCell]?.mprSeg?.revision === revision, held.revision + 2);
  await mprCanvasRow(page, [0, 0, 0, 0]);
  return { tier, bytes, requestId: id, held, resized, budgetRefused: true, samePeer: true, cleared: true };
}

function solidReceiptState(page) {
  return page.evaluate(() => {
    const vp = viewports[activeCell];
    const image = currentImage(vp);
    const overlay = vp.mprSeg;
    const snapshot = vp.mprShownSnap;
    return {
      cell: vp.cell, remote: Boolean(vp.mprRemote || vp.remoteDisplayed || overlay?.remote),
      series: image?.info.seriesUid, instance: image?.info.sopInstanceUid,
      owner: [overlay?.generation, overlay?.residencyId], mode: snapshot?.mode,
      overlay: [overlay?.revision, overlay?.selected, overlay?.solid],
      azimuth: snapshot?.controls?.azimuthDeg,
    };
  });
}

async function exerciseSolidSurface(page, tier, bound, devices, testRecovery, peer, budgetBytes, testUnsupported, receipts) {
  const canvas = page.locator(".cell.active canvas.mpr-plane");
  const picker = page.locator("#acquired-seg-file");
  const style = page.locator("#acquired-seg-style");
  const apply = page.locator("#acquired-seg-apply");
  const notice = page.locator("#acquired-seg-status");
  await viewerAction(picker, "selectOption", { label: "Opaque Pair" });
  await viewerAction(style, "selectOption", "solid");
  const selection = receipts && {
    file: await picker.locator("option:checked").textContent(), style: await style.inputValue(),
  };
  await receipts?.reach(page);
  await apply.click();
  if (tier === "C") {
    await page.waitForFunction(() =>
      document.getElementById("acquired-seg-status").textContent.includes("tier-c-unavailable"));
    assert.equal(await page.evaluate(() => viewports[activeCell]?.mprShownSnap?.mode), "acquired");
    await mprCanvasRow(page, [0, 0, 0, 0]);
    return { tier, gpu: bound.gpu, solidRefused: true };
  }
  await page.waitForFunction(() => viewports[activeCell]?.mprShownSnap?.mode === "solid");
  assert.match(await notice.textContent(), /Opaque 3D surface/u);
  assert.equal(await page.locator(".cell.active .mpr-ray-depth-field").isVisible(), false);
  await page.waitForFunction((minWidth) => {
    const box = viewports[activeCell]?.mprSeg?.box;
    return box?.[0] > minWidth && box[1] > 500;
  }, peer ? 400 : 630);
  const first = await solidOnCanvas(page, 0);
  const frontState = receipts && await solidReceiptState(page);
  if (budgetBytes) return exerciseSolidBudget(page, tier, first, canvas, peer, budgetBytes);
  if (testUnsupported) {
    const held = await canvas.screenshot();
    await viewerAction(picker, "selectOption", { label: "Recommended Wireframe" });
    await apply.click();
    await page.waitForFunction(() => document.getElementById("acquired-seg-status").textContent.includes("seg-surface"));
    const refusal = await page.evaluate(() => window.segVolumeReplies.find(reply => reply.name === "seg-surface"));
    assert.equal(refusal?.code, 95);
    assert.equal(refusal.ok, false);
    assert.equal(await page.evaluate(() => viewports[activeCell].mprSeg.revision), 1);
    assert.deepEqual(await canvas.screenshot(), held);

    await viewerAction(picker, "selectOption", { label: "Opaque Pair" });
    await apply.click();
    await page.waitForFunction(() => viewports[activeCell]?.mprSeg?.revision === 2);
    assert.deepEqual(await solidOnCanvas(page, 0), first);
    return { tier, solidBeforeRefusal: first, unsupportedPresentation: "WIREFRAME", refused: refusal.name, acceptedRevision: 2 };
  }
  const box = await canvas.boundingBox();
  const peerBefore = peer && await peer.screenshot();
  assert.ok(box && box.width > (peer ? 405 : 630));
  const x = Math.round(box.x + box.width / 5);
  const y = Math.round(box.y + box.height / 2);
  await page.mouse.move(x, y);
  await page.mouse.down();
  // 300 CSS pixels in one event gives the exact 180 degree camera input.
  await page.mouse.move(x + 300, y);
  await page.mouse.up();
  await page.waitForFunction(() => viewports[activeCell]?.mprShownSnap?.controls?.azimuthDeg === 180).catch(async (error) => {
    const state = await page.evaluate(() => ({
      cell: activeCell,
      mode: viewports[activeCell]?.mprMode,
      requested: viewports[activeCell]?.mprRayControls,
      shown: viewports[activeCell]?.mprShownSnap?.controls,
    }));
    throw new Error("The rendered surface did not report the exact half turn. " + JSON.stringify(state), { cause: error });
  });
  const turned = await solidOnCanvas(page, 1);
  const turnedState = receipts && await solidReceiptState(page);

  if (testRecovery) {
    const before = devices.filter((line) => line.startsWith("[gpucount] device ok")).length;
    await retireSolidDevice(page);
    const priorCamera = await page.evaluate(() => viewports[activeCell]?.mprShownSnap?.ray.id);
    await page.mouse.move(x, y);
    await page.mouse.wheel(0, -80);
    await page.waitForFunction(id => viewports[activeCell]?.mprShownSnap?.ray.id > id, priorCamera);
    assert.equal(devices.filter((line) => line.startsWith("[gpucount] device ok")).length, before + 1);
    assert.equal(await page.evaluate(() => viewports[activeCell]?.mprSeg?.revision), 1);
    assert.deepEqual((await solidOnCanvas(page, 1)).centre, turned.centre);
    await page.mouse.wheel(0, 80);
    await page.waitForFunction(() => Math.abs(viewports[activeCell]?.mprShownSnap?.controls?.zoom - 1) < 0.0001);
  }

  await viewerAction(picker, "selectOption", { label: "Other Frame Pair" });
  await apply.click();
  await page.waitForFunction(() =>
    document.getElementById("acquired-seg-status").textContent.includes("seg-source"));
  assert.equal(await page.evaluate(() => viewports[activeCell]?.mprSeg?.revision), 1);
  const refused = await solidOnCanvas(page, 1);
  assert.deepEqual(refused.centre, turned.centre);
  const refusedState = receipts && await solidReceiptState(page);
  const refusal = receipts && await notice.textContent();

  await page.mouse.move(x, y);
  await page.mouse.wheel(0, -170);
  await page.waitForFunction(() => viewports[activeCell]?.mprShownSnap?.controls?.zoom > 1);
  const zoomed = await solidOnCanvas(page, 1);
  assert.ok(zoomed.covered > turned.covered);
  await page.mouse.down({ button: "right" });
  await page.mouse.move(x + 18, y + 9, { steps: 3 });
  await page.mouse.up({ button: "right" });
  await page.waitForFunction(() => viewports[activeCell]?.mprShownSnap?.controls?.panXmm < 0);
  const panned = await solidOnCanvas(page, 1);
  assert.ok(panned.horizontalCentroid > zoomed.horizontalCentroid);
  await page.locator(".cell.active .mpr-ray-reset").click();
  await page.waitForFunction(() => viewports[activeCell]?.mprShownSnap?.controls?.azimuthDeg === 0);
  const reset = await solidOnCanvas(page, 0);
  if (peer) {
    await mprCanvasRow(page, [255, 0, 255, 0], 4, null, peer);
    assert.deepEqual(await peer.screenshot(), peerBefore);
  }
  await page.setViewportSize({ width: 1240, height: 780 });
  await page.waitForFunction(({ width, height }) => {
    const box = viewports[activeCell]?.mprSeg?.box;
    return box && box[0] !== width && box[1] !== height;
  }, { width: reset.width, height: reset.height });
  const resized = await solidOnCanvas(page, 0);
  assert.ok(resized.width < reset.width && resized.height < reset.height);
  await viewerAction(page.locator("#acquired-seg-clear"), "click");
  await page.waitForFunction(() => viewports[activeCell]?.mprShownSnap?.mode === "acquired" &&
    viewports[activeCell]?.mprSeg?.revision === 2);
  const cleared = await mprCanvasRow(page, [0, 0, 0, 0]);
  if (receipts) receipts.settle({
    observedTier: tier, gpu: bound.gpu, devices: [...devices], selection,
    frontState, turnedState, refusedState, clearState: await solidReceiptState(page),
    first, turned, refused, reset, cleared, refusal,
  });
  return { tier, gpu: bound.gpu, first, turned, zoomed, panned, reset, resized, recovery: testRecovery, peer: Boolean(peer) };
}

function segmentationTierArgs(tier) {
  if (tier === "A") return GPU_ARGS;
  if (tier === "C") return TIER_C_ARGS;
  return ["--use-gl=angle", process.platform === "darwin" ? "--use-angle=metal" : "--use-angle=vulkan",
    "--ignore-gpu-blocklist"];
}

export async function mprOverlay(url, chromium, fixtures, tier, receipts) {
  const browser = await chromium.launch({ headless: true, args: segmentationTierArgs(tier) });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const errors = [];
    const devices = [];
    page.on("pageerror", error => errors.push(error.message));
    const observeDevice = fixtures.solid || fixtures.planar;
    if (observeDevice) {
      page.on("console", (message) => {
        if (message.text().startsWith("[gpucount] ")) devices.push(message.text());
      });
    }
    if (fixtures.planar) await page.addInitScript(installPlanarReplyHold);
    await page.addInitScript(captureBudget => {
      window.segVolumeReplies = [];
      window.segBudgetRequests = [];
      const NativeWorker = window.Worker;
      window.Worker = class extends NativeWorker {
        constructor(url, options) {
          super(url, options);
          if (String(url).endsWith("/volume-worker.js")) {
            this.addEventListener("message", event => {
              if (event.data.kind === "status") window.segVolumeReplies.push(event.data);
            });
          }
        }
        postMessage(message, ...options) {
          if (captureBudget && message.kind === "seg-selection") {
            const { id, viewport, generation, residencyId, expectedRevision, buffer } = message;
            window.segBudgetRequests.push({
              id, viewport, generation, residencyId, revision: expectedRevision, bytes: buffer?.byteLength ?? 0,
            });
          }
          return super.postMessage(message, ...options);
        }
      };
    }, Boolean(fixtures.budgetBytes));
    if (tier === "B" || observeDevice) {
      await page.route("**/volume-worker.js", async route => {
        const response = await route.fetch();
        const worker = await response.text();
        const forceWebGl = 'Object.defineProperty(self.navigator, "gpu", { value: undefined });';
        const webGlOnly = tier === "B" ? forceWebGl + "\n" : "";
        const counters = observeDevice ? GPU_COUNT_WRAP + SOLID_WEBGL_WRAP : "";
        const recover = fixtures.testRecovery ? SOLID_RECOVERY_WRAP : "";
        await route.fulfill({ response, body: webGlOnly + counters + recover + worker });
      });
    }
    await page.goto(url);
    await page.locator("#folder").setInputFiles(fixtures.acquired);
    if (fixtures.planar) {
      await page.getByRole("button", { name: /Planar Source/u }).click();
      await page.waitForFunction(() => {
        const view = viewports[activeCell];
        return Boolean(view?.paintedImage && view.paintedImage === currentImage(view));
      });
    } else await canvasEquals(page, source);
    const peer = fixtures.testPeer && await openSolidPeer(page);
    const plane = page.locator(".cell.active .mpr-select");
    await choosePicker(page, plane, fixtures.planar ? "axial" : "acquired");
    await page.waitForFunction(() => Boolean(viewports[activeCell]?.mprShownSnap));
    const bound = await page.evaluate(() => window.segVolumeReplies.find(reply => "gpu" in reply));
    assert.equal(bound?.gpu, tier === "C" ? 0 : 1);
    if (observeDevice) {
      const webgpu = devices.some((line) => line.startsWith("[gpucount] device ok"));
      const webgl = devices.some((line) =>
        line.startsWith("[gpucount] WebGL2") && !/swiftshader|llvmpipe|software/i.test(line));
      const observedTier = webgpu ? "A" : webgl ? "B" : "C";
      assert.ok(devices.length > 0, "the worker must report its backend");
      assert.equal(observedTier, tier, JSON.stringify(devices));
      const planarCase = fixtures.obliqueSurface ? exerciseObliqueSurface
        : fixtures.testColourOrder ? exercisePlanarColourOrder
          : fixtures.testBinaryAndContour ? exerciseBinaryAndContour : exercisePlanarOverlay;
      const observed = fixtures.planar
        ? await planarCase(page, plane, receipts)
        : await exerciseSolidSurface(page, tier, bound, devices, Boolean(fixtures.testRecovery), peer,
          fixtures.budgetBytes, fixtures.testUnsupported, receipts);
      assert.deepEqual(errors, []);
      return { ...observed, observedTier, devices };
    }
    await mprCanvasRow(page, [0, 0, 0, 0]);

    const picker = page.locator("#acquired-seg-file");
    const apply = page.locator("#acquired-seg-apply");
    const clear = page.locator("#acquired-seg-clear");
    await viewerAction(picker, "selectOption", { label: "Compatible SEG" });
    await apply.click();
    await page.waitForFunction(() => viewports[activeCell]?.mprSeg?.revision === 1);
    const shown = await mprCanvasRow(page, [0, 128, 0, 0]);

    await viewerAction(picker, "selectOption", { label: "Conflicting SEG" });
    await apply.click();
    await page.waitForFunction(() => document.getElementById("acquired-seg-status").textContent.includes("seg-source"));
    await mprCanvasRow(page, [0, 128, 0, 0]);

    for (const [label, refusal] of [["Fractional SEG", "seg-fractional"], ["Label Map SEG", "seg-labelmap"]]) {
      await viewerAction(picker, "selectOption", { label });
      await apply.click();
      await page.waitForFunction(name => document.getElementById("acquired-seg-status").textContent.includes(name), refusal);
      assert.equal(await page.evaluate(() => viewports[activeCell].mprSeg.revision), 1);
      await mprCanvasRow(page, [0, 128, 0, 0]);
    }

    await page.locator(".cell.active canvas.mpr-plane").click();
    await page.keyboard.press("ArrowRight");
    await page.waitForFunction(() => viewports[activeCell]?.mprShownSnap?.index === 1);
    await mprCanvasRow(page, [0, 0, 0, 0]);
    await page.keyboard.press("ArrowLeft");
    await page.waitForFunction(() => viewports[activeCell]?.mprShownSnap?.index === 0);
    await mprCanvasRow(page, [0, 128, 0, 0]);

    await clear.click();
    await page.waitForFunction(() => viewports[activeCell]?.mprSeg?.revision === 2);
    await mprCanvasRow(page, [0, 0, 0, 0]);
    await choosePicker(page, plane, "oblique");
    await page.waitForFunction(() => viewports[activeCell]?.mprShownSnap?.mode === "oblique");
    await mprCanvasRow(page, [0, 0, 0, 0]);
    await viewerAction(picker, "selectOption", { label: "Central SEG" });
    await apply.click();
    await page.waitForFunction(() => viewports[activeCell]?.mprSeg?.revision === 3);
    // The seven-column grid re-samples at 0.8 mm. The four probes fall
    // on acquired column centres, away from categorical cell boundaries.
    const oblique = await mprCanvasRow(page, [0, 128, 0, 0], 7, [0, 2, 4, 6]);
    await viewerAction(page.locator("#acquired-seg-style"), "selectOption", "outline");
    await apply.click();
    await page.waitForFunction(() => viewports[activeCell]?.mprSeg?.revision === 4);
    await mprCanvasRow(page, [0, 255, 0, 0], 7, [0, 2, 4, 6]);
    const angle = page.locator(".cell.active .mpr-angle-x");
    await angle.fill("1");
    await angle.press("Enter");
    await page.waitForFunction(() => viewports[activeCell]?.mprShownSnap?.horizontal === 1);
    // The tilt preserves the x-axis and the central row's patient position.
    const tilted = await mprCanvasRow(page, [0, 255, 0, 0], 7, [0, 2, 4, 6]);
    assert.deepEqual(errors, []);
    return { mprOverlay: true, tier, gpu: bound.gpu, shown, oblique, tilted };
  } finally {
    await browser.close();
  }
}

async function localRemoteOutlinePlane(page) {
  return page.evaluate(() => {
    const vp = viewports[activeCell];
    const snap = vp.mprShownSnap;
    const owner = window.volumeFusionSource(vp);
    return {
      baseSource: !vp.mprRemote && currentImage(vp)?.file instanceof window.File ? "local" : "other",
      viewport: vp.cell, generation: vp.mprGeneration, residency: vp.mprResidency,
      series: owner?.localRecord ? owner.series : null,
      visible: vp.mprCanvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }),
      axial: snap?.mode === "axial" && vp.mprMode === "axial",
      index: snap?.index, singlePlane: !vp.mprDrawnSlab && snap?.slab === false && snap.thickness === 0,
      revision: vp.mprSeg?.revision ?? 0,
      remoteSelected: Boolean(vp.mprSeg?.remote && vp.mprSeg?.selected),
      window: [vp.mprWindow?.center, vp.mprWindow?.width, vp.mprWindow?.fn],
    };
  });
}

async function remoteOutlineCompositeProbe(page, phase) {
  const composition = await page.evaluate(() => {
    const canvas = document.querySelector(".cell.active canvas.mpr-plane");
    const panel = document.getElementById("remote");
    const box = canvas.getBoundingClientRect();
    const rect = element => {
      const { left, top, width, height } = element.getBoundingClientRect();
      return { left, top, width, height };
    };
    const samples = Array.from({ length: 4 }, (_, column) => {
      const x = box.left + box.width * (column + 0.5) / 4;
      const y = box.top + box.height * 0.25;
      const top = document.elementsFromPoint(x, y)[0];
      return {
        x, y, element: top?.localName, id: top?.id, isCanvas: top === canvas,
        inRemotePanel: Boolean(top && panel.contains(top)),
        background: top && window.getComputedStyle(top).backgroundColor,
      };
    });
    return { canvas: rect(canvas), panel: rect(panel), panelBackground: window.getComputedStyle(panel).backgroundColor, samples };
  });
  console.log("F262 remote SEG composite " + JSON.stringify({ phase, ...composition }));
}

async function toggleRemoteOutlinePanel(page, open) {
  const source = page.locator("#source-dicomweb");
  const panel = page.locator("#remote");
  const before = await localRemoteOutlinePlane(page);
  await source.click();
  await panel.waitFor({ state: open ? "visible" : "hidden" });
  assert.equal(await source.getAttribute("aria-expanded"), String(open));
  assert.deepEqual(await localRemoteOutlinePlane(page), before,
    "toggling the DICOMweb panel changed the accepted local plane, revision or window");
  return panel.isVisible();
}

async function remoteOutlineWorkerProvider(page, name, plane) {
  return page.evaluate(({ name, plane }) => {
    const vp = viewports[activeCell];
    const { viewport, generation, residency, revision, series } = plane;
    const current = window.volumeFusionSource(vp);
    if (vp.cell !== viewport || vp.mprGeneration !== generation || vp.mprResidency !== residency ||
        vp.mprSeg?.revision !== revision || !current?.localRecord || current.series !== series) return null;
    const owner = { viewport, generation, residency, series };
    return new Promise(resolve => {
      const channel = new window.BroadcastChannel(name);
      const finish = value => {
        clearTimeout(timeout);
        channel.close();
        resolve(value);
      };
      const timeout = setTimeout(() => finish(null), 1800);
      channel.onmessage = ({ data }) => finish(data);
      channel.postMessage({ kind: "inspect", revision, owner });
    });
  }, { name, plane });
}

async function remoteSegmentation(url, chromium, scratch, receipts) {
  const folder = join(scratch, "remote-overlay-base");
  mkdirSync(folder);
  for (let order = 1; order <= 5; order += 1) {
    writeFileSync(join(folder, `slice-${order}.dcm`),
      sourceFile(`2.25.25111${order}`, SOURCE_SERIES, "Acquired CT", order, 5 * (order - 1)));
  }
  const selected = "2.25.251144";
  const part = segFile(selected, "Remote SEG", 10, "2.25.251113");
  const studies = REMOTE + "/studies";
  const series = studies + "/" + STUDY + "/series";
  const instances = series + "/" + SEG_SERIES + "/instances";
  const retrieve = instances + "/" + selected;
  const boundary = "ocelli-remote-seg";
  const body = Buffer.concat([
    Buffer.from(`--${boundary}\r\nContent-Type: application/dicom\r\nContent-Location: ${retrieve}\r\nContent-Length: ${part.length}\r\n\r\n`),
    part, Buffer.from(`\r\n--${boundary}--\r\n`),
  ]);
  const browser = await chromium.launch({ args: GPU_ARGS });
  try {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    await receipts?.attachProviderProbe(page);
    const errors = [];
    let fetched = 0;
    let releaseConfig;
    const configReady = new Promise(resolve => { releaseConfig = resolve; });
    await page.route(new URL("dicweb/config", url).href, async route => {
      await configReady;
      await route.continue();
    });
    page.on("pageerror", error => errors.push(error.message));
    await page.route(REMOTE + "/**", async route => {
      const request = new URL(route.request().url());
      const path = request.origin + request.pathname;
      const headers = { "access-control-allow-origin": new URL(url).origin };
      const json = rows => route.fulfill({ headers, contentType: "application/dicom+json", json: rows });
      const ui = value => ({ vr: "UI", Value: [value] });
      if (path === studies) return json([{ "0020000D": ui(STUDY) }]);
      if (path === series) return json([{ "0020000D": ui(STUDY), "0020000E": ui(SEG_SERIES) }]);
      if (path === instances) {
        return json([{ "0020000D": ui(STUDY), "0020000E": ui(SEG_SERIES), "00080018": ui(selected) }]);
      }
      if (path !== retrieve) return route.fulfill({ headers, status: 404 });
      fetched += 1;
      return route.fulfill({ headers, body, contentType: `multipart/related; type="application/dicom"; boundary=${boundary}` });
    });
    await page.goto(url);
    await page.locator("#folder").setInputFiles(folder);
    await canvasEquals(page, source);
    assert.equal(await page.locator("#acquired-seg").count(), 0);
    await choosePicker(page, page.locator(".cell.active .mpr-select"), "axial");
    await page.waitForFunction(() => viewports[activeCell]?.mprShownSnap?.mode === "axial" &&
      viewports[activeCell].mprShownSnap.index === 2 &&
      Boolean(viewports[activeCell].mprFacts), null, { timeout: 45000 });
    const before = await mprCanvasRow(page, [0, 0, 0, 0]);
    const baselinePlane = receipts && await localRemoteOutlinePlane(page);
    const thickness = page.locator(".cell.active .mpr-thickness");
    await thickness.fill("10");
    await thickness.press("Tab");
    await page.waitForFunction(() => viewports[activeCell].mprDrawnSlab);
    assert.equal(await page.locator("#source-dicomweb").isVisible(), false);
    releaseConfig();
    await page.locator("#source-dicomweb").click();
    for (const value of [STUDY, SEG_SERIES, selected]) {
      await page.locator("#remote-list button", { hasText: value }).click();
    }
    await page.waitForFunction(() => document.getElementById("remote-state").textContent.includes("fetched and validated"));
    const stagedIdentity = receipts && await page.evaluate(expected => {
      const identity = remoteStagedMeta?.identity;
      return identity && [identity.studyUid, identity.seriesUid, identity.instanceUid]
        .every((uid, index) => uid === expected[index]);
    }, [STUDY, SEG_SERIES, selected]);
    const apply = page.locator("#remote-segmentation");
    const applyHiddenOnSlab = !(await apply.isVisible());
    assert.equal(applyHiddenOnSlab, true);
    await thickness.fill("0");
    await thickness.press("Tab");
    await page.waitForFunction(() => !viewports[activeCell].mprDrawnSlab);
    if (receipts) {
      await apply.waitFor({ state: "visible" });
      await page.waitForFunction(() => {
        const vp = viewports[activeCell];
        const snap = vp.mprShownSnap;
        return snap?.slab === false && snap.thickness === 0 && !vp.mprPlaneDirty && snap.seq === vp.mprSendSeq;
      });
      await receipts.reach(page, "#remote-segmentation");
    }
    const readyPlane = receipts && await localRemoteOutlinePlane(page);
    if (receipts) await remoteOutlineCompositeProbe(page, "before-apply");
    await apply.click();
    await page.waitForFunction(() => viewports[activeCell]?.mprSeg?.revision === 1);
    if (receipts) await remoteOutlineCompositeProbe(page, "prior-outline-screenshot");
    // Playwright's element screenshot includes page layers above the canvas.
    // Close the DICOMweb panel as a reader would before inspecting its image.
    const outlinePanelVisible = await toggleRemoteOutlinePanel(page, false);
    const outlined = await mprCanvasRow(page, [0, 255, 0, 0]);
    const applied = receipts && await localRemoteOutlinePlane(page);
    const appliedProvider = receipts && await remoteOutlineWorkerProvider(page, receipts.providerChannel, applied);
    const clearPanelVisible = await toggleRemoteOutlinePanel(page, true);
    const clear = page.locator("#remote-segmentation-clear");
    if (receipts) await clear.waitFor({ state: "visible" });
    const clearVisible = receipts && await clear.isVisible();
    const clearEnabled = receipts && await clear.isEnabled();
    await clear.click();
    await page.waitForFunction(() => viewports[activeCell]?.mprSeg?.revision === 2);
    const clearedPanelVisible = await toggleRemoteOutlinePanel(page, false);
    const cleared = await mprCanvasRow(page, [0, 0, 0, 0]);
    assert.equal(fetched, 1);
    assert.deepEqual(errors, []);
    if (receipts) {
      const clearedPlane = await localRemoteOutlinePlane(page);
      const clearedProvider = await remoteOutlineWorkerProvider(page, receipts.providerChannel, clearedPlane);
      receipts.settle({
        route: "volume-worker-local-mpr",
        overlay: { source: "dicomweb", fetched, stagedIdentity },
        controls: { applyHiddenOnSlab, clearVisible, clearEnabled },
        panelVisibility: [outlinePanelVisible, clearPanelVisible, clearedPanelVisible],
        planes: { baseline: baselinePlane, ready: readyPlane, applied, cleared: clearedPlane },
        providerDraws: [appliedProvider, clearedProvider],
        before, outlined, cleared,
      }, "#remote-segmentation");
    }
    return { remoteSegmentation: true, fetched, outlined, cleared };
  } finally {
    await browser.close();
  }
}

function writeEditingFixtures(folder, uid = 264, islands = false) {
  // PS3.3 C.7.6.2.1.1. Five source samples each way, row 0.7 mm
  // and column 0.5 mm. Modality samples are stored 20 times slope 2.
  // Whole-volume interpolation uses consecutive one-millimetre IPPs.
  for (const [index, z] of [0, 1, 2].entries()) {
    const instance = "2.25." + uid + "10" + index;
    const pixels = Buffer.concat([Buffer.alloc(25, 20), Buffer.alloc(1)]);
    // PS3.3 C.11.1. A 60 HU column separates two 40 HU islands.
    if (islands) for (let i = 2; i < 25; i += 5) pixels[i] = 30;
    writeFileSync(join(folder, "ct-" + index + ".dcm"), part10(CT, instance, [
      txt(8, 0x60, "CS", "CT"), txt(8, 0x103e, "LO", "Editing series"),
      txt(0x20, 0xd, "UI", "2.25." + uid + "001"), txt(0x20, 0xe, "UI", "2.25." + uid + "002"),
      txt(0x20, 0x11, "IS", 1), txt(0x20, 0x13, "IS", index + 1),
      txt(0x20, 0x32, "DS", "0\\0\\" + z), txt(0x20, 0x37, "DS", IOP),
      txt(0x20, 0x52, "UI", "2.25." + uid + "003"), txt(0x18, 0x50, "DS", 2),
      ...imageAttributes(5, 8, 5),
      txt(0x28, 0x30, "DS", "0.7\\0.5"), txt(0x28, 0x1050, "DS", 128), txt(0x28, 0x1051, "DS", 256),
      txt(0x28, 0x1052, "DS", 0), txt(0x28, 0x1053, "DS", 2), txt(0x28, 0x1054, "LO", "HU"),
      longEl(0x7fe0, 0x10, "OB", pixels),
    ]));
  }
}

async function editingPixels(page, marked = [], readback = null, islands = false) {
  const expected = Array.from({ length: 25 }, (_, i) =>
    marked.includes(i) ? 148 : (islands && i % 5 === 2 ? 60 : 40));
  const painted = await page.waitForFunction(({ want, capture }) => {
    const canvas = document.querySelector(".cell.active canvas.view");
    if (!canvas || canvas.width !== 5 || canvas.height !== 5) return false;
    const bytes = canvas.getContext("2d").getImageData(0, 0, 5, 5).data;
    const matches = want.every((value, index) => bytes[index * 4] === value && bytes[index * 4 + 1] === value
      && bytes[index * 4 + 2] === value && bytes[index * 4 + 3] === 255);
    if (!matches || capture === null) return matches;
    const vp = viewports[activeCell], image = currentImage(vp);
    const local = Boolean(image && vp.paintedImage === image && !remoteOwns(vp) && !mprCell(vp) &&
      vp.seriesKey === capture.series && image.seriesKey === capture.series && !vp.tileMode);
    const visible = canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true });
    if (!local || !visible) return false;
    return { route: "native-acquired-canvas-2d", viewport: vp.cell, frame: vp.viewIndex,
      local, visible, rgba: Array.from(bytes) };
  }, { want: expected, capture: readback });
  if (readback) {
    const canvas = await painted.jsonValue();
    await painted.dispose();
    return canvas;
  }
}

async function watchEditingBackend(page, tier) {
  const devices = [];
  page.on("console", (message) => {
    if (message.text().startsWith("[gpucount] ")) devices.push(message.text());
  });
  await page.route("**/volume-worker.js", async route => {
    const response = await route.fetch();
    const worker = await response.text();
    const webGlOnly = tier === "B" ? 'Object.defineProperty(self.navigator, "gpu", { value: undefined });' : "";
    await route.fulfill({ response, body: webGlOnly + GPU_COUNT_WRAP + SOLID_WEBGL_WRAP + worker });
  });
  return devices;
}

async function proveEditingMprLimit(page, fixture, tier, devices) {
  await page.locator("#folder").setInputFiles(fixture);
  await canvasEquals(page, source);
  const plane = page.locator(".cell.active .mpr-select");
  await choosePicker(page, plane, "axial");
  await page.waitForFunction(() => viewports[activeCell]?.mprShownSnap?.mode === "axial");
  await mprCanvasRow(page, [0, 0, 0, 0]);
  const webgpu = devices.some(line => line.startsWith("[gpucount] device ok"));
  const webgl = devices.some(line =>
    line.startsWith("[gpucount] WebGL2") && !/swiftshader|llvmpipe|software/i.test(line));
  assert.ok(devices.length > 0, "the worker must report its backend");
  assert.equal(webgpu ? "A" : webgl ? "B" : "C", tier, JSON.stringify(devices));
  const editor = page.locator("#seg-editor");
  await viewerAction(editor.locator("summary"), "click");
  assert.equal(await editor.locator("#seg-edit-tool").isEnabled(), false);
  assert.equal(await editor.locator("#seg-editor-limit").textContent(),
    "Segmentation editing is unavailable on MPR and 3D views.");
  await viewerAction(editor.locator("summary"), "click");
  await choosePicker(page, plane, "stack");
  await canvasEquals(page, source);
}

// F-313 AC7 to AC9. The seg-stale wait's bound, reached through the armed
// test flag that shortens it to one second, so no run holds for 30 seconds.
// An edit's reply is held after the native commit while the slice changes.
// AC8 changes the view state through the page's own field without aborting
// the main signal, the way a path that only re-enters the pump does, and the
// lapsed bound then asks again under the new key instead of naming a
// refusal for the old one. AC7 lets the second bound lapse and observes the
// named refusal with no wait standing. AC9 releases the reply and the
// repaint at the edit's revision clears that refusal.
async function editingStaleBound(url, binary, chromium, scratch) {
  const folder = join(scratch, "stale-bound");
  mkdirSync(folder);
  writeEditingFixtures(folder, 267);
  const browser = await chromium.launch({ headless: true, args: TIER_C_ARGS });
  const armed = await startViewer(binary, { OCELLI_TEST_ARMING: "1" });
  try {
    const unarmed = await browser.newPage();
    await unarmed.goto(url + "?ocelli-test-seg-stale-wait");
    assert.equal(await unarmed.evaluate(() => SEG_STALE_WAIT_MS), 30000, "an unarmed page keeps the product bound");
    await unarmed.close();
    const page = await browser.newPage({ viewport: { width: 1550, height: 1000 } });
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.goto(armed.url + "?ocelli-test-seg-stale-wait");
    assert.equal(await page.evaluate(() => SEG_STALE_WAIT_MS), 1000);
    await page.locator("#folder").setInputFiles(folder);
    await editingPixels(page);
    await viewerAction(page.locator("#seg-editor summary"), "click");
    await viewerAction(page.locator("#seg-edit-tool"), "selectOption", "brush");
    const brushAt = async ([x, y]) => {
      const at = await page.evaluate(([column, row]) => imageToClient(viewports[activeCell], { x: column, y: row }), [x, y]);
      await page.mouse.move(at.x, at.y);
      await page.mouse.down();
      await page.mouse.up();
    };
    const editReply = () => page.waitForResponse(response => new URL(response.url()).pathname === "/seg-edit");
    const first = editReply();
    await brushAt([2.5, 2.5]);
    assert.ok((await first).ok());
    await editingPixels(page, [7, 11, 12, 13, 17]);

    let release, reportHeld;
    const gate = new Promise(resolve => { release = resolve; });
    const held = new Promise(resolve => { reportHeld = resolve; });
    await page.route(new URL("seg-edit", armed.url).href, async route => {
      const response = await route.fetch();
      reportHeld(response.ok());
      await gate;
      await route.fulfill({ response });
    }, { times: 1 });
    try {
      const landed = editReply();
      await brushAt([0.5, 0.5]);
      assert.equal(await held, true);
      const refusal = (invert) => page.waitForResponse(response => new URL(response.url()).pathname === "/preview"
        && response.headers()["x-ocelli-error"] === "seg-stale"
        && (response.request().headers()["x-ocelli-invert"] === "1") === invert);
      const plain = refusal(false);
      await page.evaluate(() => document.activeElement?.blur());
      await page.keyboard.press("ArrowRight");
      await (await plain).finished();
      await page.waitForFunction(() => viewports[activeCell].segStaleWait?.index === 1);
      const inverted = refusal(true);
      await page.evaluate(() => { viewports[activeCell].invert = true; });
      await (await inverted).finished();
      await page.waitForFunction(() => !viewports[activeCell].segStaleWait
        && /seg-stale/u.test(document.getElementById("seg-edit-status").textContent));
      assert.equal(await page.evaluate(() => viewports[activeCell].viewIndex), 1);
      release();
      assert.ok((await landed).ok());
      await page.waitForFunction(() => {
        const vp = viewports[activeCell];
        return vp.paintedImage === currentImage(vp) && vp.paintedKey === cacheKey(currentImage(vp), vp);
      });
      assert.doesNotMatch(await page.locator("#seg-edit-status").textContent(), /seg-stale/u);
    } finally {
      release();
    }
    assert.deepEqual(errors, []);
    return { bound: 1000, unarmedBound: 30000, namedRefusal: true, cleared: true };
  } finally {
    await browser.close();
    await stopByPid(armed.pid);
  }
}

async function editingWorkflow(url, chromium, scratch, tier = "C", mprFixture = null, receipts = null) {
  const folder = join(scratch, "editing");
  mkdirSync(folder);
  writeEditingFixtures(folder);
  const sourceReadback = receipts ? { series: "uid:2.25.264002" } : null;
  const replacementReadback = receipts ? { series: "uid:2.25.265002" } : null;
  const browser = await chromium.launch({ headless: true, args: segmentationTierArgs(tier) });
  try {
    const page = await browser.newPage({ viewport: { width: 1550, height: 1000 }, acceptDownloads: true });
    const requests = [];
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    page.on("request", request => {
      const path = new URL(request.url()).pathname;
      if (path === "/seg-edit") requests.push(request.postDataJSON());
    });
    const devices = mprFixture ? await watchEditingBackend(page, tier) : [];
    await page.goto(url);
    if (mprFixture) await proveEditingMprLimit(page, mprFixture, tier, devices);
    await page.locator("#folder").setInputFiles(folder);
    await editingPixels(page);
    await viewerAction(page.locator("#seg-editor summary"), "click");
    const tool = page.locator("#seg-edit-tool");
    await viewerAction(page.locator("#one-to-one"), "click");
    assert.equal(await tool.isEnabled(), false);
    assert.equal(await page.locator("#seg-editor-limit").textContent(), "Leave 1:1 display to edit a segmentation.");
    await viewerAction(page.locator("#fit"), "click");
    const beforeBrush = await editingPixels(page, [], sourceReadback);
    assert.equal(await tool.isEnabled(), true);
    if (receipts) await receipts.reach(page, "#seg-edit-tool");
    assert.deepEqual(requests, []);
    const actionReply = (kind) => page.waitForResponse(response => {
      const request = response.request();
      return new URL(request.url()).pathname === "/seg-edit" && request.postDataJSON().action.kind === kind;
    });
    const point = ([column, row]) => page.evaluate(([x, y]) => imageToClient(viewports[activeCell], { x, y }), [column, row]);
    const mouse = async (points, onMove = null) => {
      const start = await point(points[0]);
      await page.mouse.move(start.x, start.y);
      if (onMove) await onMove();
      await page.mouse.down();
      for (const coord of points.slice(1)) {
        const position = await point(coord);
        await page.mouse.move(position.x, position.y);
        await page.evaluate(() => new Promise(resolve => window.requestAnimationFrame(resolve)));
      }
      await page.mouse.up();
    };
    const gesture = async (kind, points, onMove = null) => {
      await viewerAction(tool, "selectOption", kind);
      const reply = actionReply(kind);
      await mouse(points, onMove);
      const response = await reply;
      assert.ok(response.ok(), await response.text());
      return response.json();
    };
    const history = async (control, kind, expected, readback = null) => {
      const reply = actionReply(kind);
      await viewerAction(page.locator("#" + control + "-button"), "click");
      assert.ok((await reply).ok());
      return editingPixels(page, expected, readback);
    };
    const cross = [7, 11, 12, 13, 17];
    const all = Array.from({ length: 25 }, (_, index) => index);
    const drawShortMark = async (points) => {
      const count = await page.evaluate(() => [...notes.values()].flat().length);
      await viewerAction(page.locator("#tool-length"), "click");
      await mouse(points);
      await page.waitForFunction(prior => [...notes.values()].flat().length === prior + 1, count);
    };
    const step = async (key, index) => {
      await page.evaluate(() => document.activeElement?.blur());
      await page.keyboard.press(key);
      await page.waitForFunction(expected => viewports[activeCell].viewIndex === expected
        && viewports[activeCell].paintedImage === currentImage(viewports[activeCell]), index);
    };
    // F-313. The shown slice is painted under the key the viewport names now,
    // so a picture of a revision the session has left does not count.
    const currentPaint = index => page.waitForFunction(expected => {
      const vp = viewports[activeCell];
      return vp.viewIndex === expected && vp.paintedImage === currentImage(vp)
        && vp.paintedKey === cacheKey(currentImage(vp), vp);
    }, index);
    // F-313. The next edit is held until release, which forces a slice
    // change into the window before the page adopts the new revision. By
    // default the edit reaches the native session and commits there first,
    // and only its reply is held. With `beforeCommit` the request itself is
    // held, so a preview sent meanwhile is drawn at the old revision.
    const holdEditReply = async (beforeCommit = false) => {
      let release, reportHeld;
      const gate = new Promise(resolve => { release = resolve; });
      const held = new Promise(resolve => { reportHeld = resolve; });
      await page.route(new URL("seg-edit", url).href, async route => {
        if (beforeCommit) {
          reportHeld(true);
          await gate;
        }
        const response = await route.fetch();
        if (!beforeCommit) {
          reportHeld(response.ok());
          await gate;
        }
        await route.fulfill({ response });
      }, { times: 1 });
      return { held, release };
    };
    // F-313. A seg-stale refusal of the preview is read in full, and the page
    // has acted on it before a held reply is released: the pump is parked on
    // the edit for the wanted index, or, without the retry, the editor notice
    // names the refusal. This pins the refusal before the revision lands.
    const staleRefusal = () => page.waitForResponse(response => new URL(response.url()).pathname === "/preview"
      && response.headers()["x-ocelli-error"] === "seg-stale");
    const refusalHandled = async (refused, index) => {
      const response = await refused;
      assert.equal(response.status(), 409);
      await response.finished();
      await page.waitForFunction(expected => viewports[activeCell].segStaleWait?.index === expected
        || /seg-stale/u.test(document.getElementById("seg-edit-status").textContent), index);
    };
    const pressDuringEdit = async key => {
      await page.evaluate(() => document.activeElement?.blur());
      await page.keyboard.press(key);
    };

    await viewerAction(page.locator("#tool-pan"), "click");
    await mouse([[2.5, 2.5], [2.8, 2.9]]);
    await viewerAction(page.locator("#tool-zoom"), "click");
    await mouse([[2.5, 2.5], [2.5, 2.75]]);
    const brush = await gesture("brush", [[2.5, 2.5]], async () => {
      await page.waitForFunction(() => {
        const ellipse = document.querySelector(".cell.active .seg-edit-cursor ellipse");
        return ellipse && !ellipse.parentElement.hasAttribute("hidden") &&
          Number(ellipse.getAttribute("ry")) > Number(ellipse.getAttribute("rx"));
      });
    });
    const initial = requests[0];
    assert.notEqual(initial.view.zoom, 1);
    assert.notEqual(initial.view.panX, 0);
    // Prove the physical pointer reached the exact centre of the odd source grid.
    assert.deepEqual(initial.action.point,
      [initial.view.width / 2 + initial.view.panX, initial.view.height / 2 + initial.view.panY]);
    assert.equal(initial.action.radius, 1);
    assert.equal(brush.covered, 5);
    assert.equal(brush.changed, 5);
    const brushed = await editingPixels(page, cross, sourceReadback);
    await drawShortMark([[0.5, 0.5], [2.5, 0.5]]);
    const handle = await point([0.5, 0.5]);
    assert.equal(await page.evaluate(({ x, y }) =>
      document.elementFromPoint(x, y)?.classList.contains("handle"), handle), true);
    const fill = await gesture("paint-fill", [[0.5, 0.5]]);
    assert.equal(fill.changed, 20);
    const filled = await editingPixels(page, all, sourceReadback);

    const undone = await history("undo", "undo", cross, sourceReadback);
    await viewerAction(page.locator("#undo-button"), "click");
    await page.waitForFunction(() => notes.size === 0);
    await editingPixels(page, cross);
    await history("undo", "undo", []);
    await history("redo", "redo", cross);
    await viewerAction(page.locator("#redo-button"), "click");
    await page.waitForFunction(() => notes.size > 0);
    await editingPixels(page, cross);
    const redone = await history("redo", "redo", all, sourceReadback);

    await history("undo", "undo", cross);
    const discard = actionReply("discard-redo");
    await drawShortMark([[0.5, 4.5], [2.5, 4.5]]);
    assert.ok((await discard).ok());
    assert.equal(await page.locator("#redo-button").isEnabled(), false);
    await editingPixels(page, cross);

    await viewerAction(page.locator("#seg-shape"), "selectOption", "circle");
    const erased = await gesture("erase", [[2.5, 2.5]]);
    assert.equal(erased.changed, 5);
    await editingPixels(page);
    await viewerAction(page.locator("#seg-shape"), "selectOption", "rectangle");
    await viewerAction(page.locator("#seg-threshold-start"), "fill", "39");
    await viewerAction(page.locator("#seg-threshold-end"), "fill", "41");
    // The edges fall between adjacent sample centres, enclosing the nine expected samples.
    const threshold = await gesture("threshold", [[1.25, 1.25], [3.75, 3.75]]);
    assert.equal(threshold.changed, 9, "threshold uses rescaled 40 HU rather than stored 20");
    await editingPixels(page, [6, 7, 8, 11, 12, 13, 16, 17, 18]);
    await gesture("erase", [[1.25, 1.25], [3.75, 3.75]]);
    await editingPixels(page);
    await viewerAction(page.locator("#seg-shape"), "selectOption", "circle");
    const circle = await gesture("threshold", [[2.5, 2.5]]);
    assert.equal(circle.changed, 5);
    await editingPixels(page, cross);
    await gesture("erase", [[2.5, 2.5]]);
    await editingPixels(page);
    const flood = await gesture("flood-fill", [[0.5, 0.5]]);
    assert.equal(flood.changed, 25);
    await editingPixels(page, all);

    const chosen = await gesture("select", [[2.5, 2.5]]);
    assert.equal(chosen.selected, 1);
    await viewerAction(page.locator("#seg-label"), "fill", "Edited foreground");
    // F-313 AC1. The next slice's preview still names the old revision while
    // the reply is held, and the native session refuses it seg-stale. The
    // slice is still painted at the edit's revision once the reply lands,
    // and the refusal is not left as the editor's notice. A second slice
    // change while the pump waits is not held up by the edit: its own
    // preview goes out and is refused before the reply is released.
    const heldLabel = await holdEditReply();
    const label = actionReply("label");
    await viewerAction(page.locator("#seg-label-apply"), "click");
    assert.equal(await heldLabel.held, true);
    const stalePreview = staleRefusal();
    await pressDuringEdit("ArrowRight");
    await refusalHandled(stalePreview, 1);
    const staleNext = staleRefusal();
    await pressDuringEdit("ArrowRight");
    await refusalHandled(staleNext, 2);
    heldLabel.release();
    assert.ok((await label).ok());
    await currentPaint(2);
    assert.doesNotMatch(await page.locator("#seg-edit-status").textContent(), /seg-stale/u);
    await editingPixels(page);
    await step("ArrowLeft", 1);
    await currentPaint(1);
    await editingPixels(page);
    const polygon = await gesture("polygon", [[1.1, 1.1], [3.9, 1.1], [3.9, 3.9], [1.1, 3.9], [1.1, 1.1]]);
    assert.equal(polygon.changed, 9);
    await editingPixels(page, [6, 7, 8, 11, 12, 13, 16, 17, 18]);
    await history("undo", "undo", []);
    await step("ArrowRight", 2);
    await editingPixels(page);
    const lastKey = await gesture("paint-fill", [[2.5, 2.5]]);
    assert.equal(lastKey.changed, 25);
    await editingPixels(page, all);
    const interpolate = actionReply("interpolate");
    await viewerAction(page.locator("#seg-interpolate"), "click");
    const middle = await interpolate;
    assert.ok(middle.ok());
    assert.equal((await middle.json()).changed, 25);
    await step("ArrowLeft", 1);
    await editingPixels(page, all);

    const setSegment = async (number, name, colour) => {
      await viewerAction(page.locator("#seg-segment"), "fill", String(number));
      await viewerAction(page.locator("#seg-label"), "fill", name);
      await viewerAction(page.locator("#seg-colour"), "selectOption", colour);
      const done = actionReply("label");
      await viewerAction(page.locator("#seg-label-apply"), "click");
      assert.ok((await done).ok());
    };
    // F-313 AC2. An edit from slice 0 is held before the native session
    // commits it, so the return to slice 1 is drawn at the old revision. The
    // landing reply redraws slice 1 at the edit's revision although the
    // edit's own slice is no longer shown.
    await step("ArrowLeft", 0);
    await editingPixels(page, all);
    const heldSegment = await holdEditReply(true);
    await viewerAction(page.locator("#seg-segment"), "fill", "17");
    await viewerAction(page.locator("#seg-label"), "fill", "Retained white segment");
    await viewerAction(page.locator("#seg-colour"), "selectOption", "white");
    const named = actionReply("label");
    await viewerAction(page.locator("#seg-label-apply"), "click");
    assert.equal(await heldSegment.held, true);
    await pressDuringEdit("ArrowRight");
    await page.waitForFunction(() => viewports[activeCell].viewIndex === 1
      && viewports[activeCell].paintedImage === currentImage(viewports[activeCell]));
    heldSegment.release();
    assert.ok((await named).ok());
    await currentPaint(1);
    await viewerAction(page.locator("#seg-radius"), "fill", "0.25");
    assert.equal((await gesture("brush", [[2.5, 2.5]])).changed, 1);
    await editingPixels(page, all);
    await setSegment(9, "Omitted segment", "none");
    assert.equal((await gesture("brush", [[1.5, 1.5]])).changed, 1);
    const exportedMask = all.filter(index => index !== 6);
    const beforeExport = await editingPixels(page, exportedMask, sourceReadback);

    if (receipts) await receipts.reach(page, "#seg-export");
    const exportResponse = page.waitForResponse(response => new URL(response.url()).pathname === "/seg-export");
    const exported = page.waitForEvent("download");
    await viewerAction(page.locator("#seg-export"), "click");
    const snapshot = await exportResponse;
    assert.equal(snapshot.headers()["x-ocelli-seg-map"], "1:1,17:2");
    assert.equal(snapshot.headers()["x-ocelli-seg-skipped"], "9");
    const file = await exported;
    assert.match(await page.locator("#seg-edit-status").textContent(), /Segments without a colour skipped: 9.*17 → 2/);
    assert.equal(file.suggestedFilename(), "segmentation.dcm");
    const path = join(folder, "edited-seg.dcm");
    await file.saveAs(path);
    const bytes = readFileSync(path);
    assert.equal(bytes.subarray(128, 132).toString("ascii"), "DICM");
    await page.locator("#folder").setInputFiles(folder);
    const reloaded = await editingPixels(page, [], sourceReadback);
    await viewerAction(page.locator("#acquired-seg-apply"), "click");
    const importedFirst = await editingPixels(page, all, sourceReadback);
    await step("ArrowRight", 1);
    const importedSecond = await editingPixels(page, exportedMask, sourceReadback);

    const replacement = join(scratch, "replacement");
    mkdirSync(replacement);
    writeEditingFixtures(replacement, 265);
    let releaseReply, reportHeld;
    const untilRelease = new Promise(resolve => { releaseReply = resolve; });
    const held = new Promise(resolve => { reportHeld = resolve; });
    await page.route(new URL("seg-edit", url).href, async route => {
      const response = await route.fetch();
      reportHeld({ ok: response.ok(), reply: response.ok() ? await response.json() : null,
        request: route.request().postDataJSON() });
      await untilRelease;
      await route.fulfill({ response });
    }, { times: 1 });
    try {
      await viewerAction(tool, "selectOption", "erase");
      const settled = actionReply("erase");
      await mouse([[2.5, 2.5]]);
      const prior = await held;
      assert.equal(prior.ok, true, "the old native request must settle before replacement");
      assert.match(prior.request.seedRevision, /^[1-9][0-9]*$/u);
      assert.equal(prior.reply.changed, 1, "first edit must use the reimported mask");
      await page.locator("#folder").setInputFiles(replacement);
      await page.waitForFunction(() => viewports[activeCell]?.seriesKey === "uid:2.25.265002");
      await editingPixels(page);
      releaseReply();
      assert.ok((await settled).ok());
      await page.evaluate(() => new Promise(resolve => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve))));
      const clearedAfterReplacement = await editingPixels(page, [], replacementReadback);
      assert.equal(await page.locator("#undo-button").isEnabled(), false);
      if (receipts) {
        receipts.settle({
          before: beforeBrush, brush: brushed, fill: filled, undo: undone, redo: redone, clearedAfterReplacement,
          counts: { brush: brush.changed, fill: fill.changed }, retiredReply: true,
        }, "#seg-edit-tool");
        receipts.settle({
          beforeExport, reloaded, first: importedFirst, second: importedSecond,
          download: { ok: snapshot.ok(), size: bytes.length, magic: bytes.subarray(128, 132).toString("ascii"),
            name: file.suggestedFilename(), map: snapshot.headers()["x-ocelli-seg-map"],
            skipped: snapshot.headers()["x-ocelli-seg-skipped"] },
          seed: { revision: prior.request.seedRevision, changed: prior.reply.changed },
        }, "#seg-export");
      }
    } finally {
      releaseReply();
    }

    // F-126. Only the left island is connected. The middle column is
    // outside the inclusive single-value range on every plane.
    const islands = join(scratch, "islands");
    mkdirSync(islands);
    writeEditingFixtures(islands, 126, true);
    const left = [0, 1, 5, 6, 10, 11, 15, 16, 20, 21];
    const islandPaint = mask => editingPixels(page, mask, { series: "uid:2.25.126002" }, true);
    await page.locator("#folder").setInputFiles(islands);
    await islandPaint([]);
    await viewerAction(tool, "selectOption", "region-grow");
    const scope = page.locator("#seg-grow-scope");
    assert.equal(await scope.inputValue(), "slice");
    if (receipts) await receipts.reach(page, "#seg-grow-scope");
    await viewerAction(page.locator("#seg-segment"), "fill", "1");
    await viewerAction(page.locator("#seg-threshold-start"), "fill", "40");
    await viewerAction(page.locator("#seg-threshold-end"), "fill", "40");
    const grow = async x => {
      const pending = actionReply("region-grow");
      await mouse([[x, 2.5]]);
      const response = await pending;
      assert.ok(response.ok(), await response.text());
      return response.json();
    };
    const slice = await grow(1.5);
    assert.equal(slice.changed, 10);
    const grown = await islandPaint(left);
    await step("ArrowRight", 1);
    const untouched = await islandPaint([]);
    await viewerAction(scope, "selectOption", "stack");
    const stack = await grow(1.5);
    assert.equal(stack.covered, 30);
    assert.equal(stack.changed, 20);
    await step("ArrowRight", 2);
    const distant = await islandPaint(left);
    const islandHistory = async (kind, mask) => {
      const pending = actionReply(kind);
      await viewerAction(page.locator("#" + kind + "-button"), "click");
      assert.ok((await pending).ok());
      return islandPaint(mask);
    };
    const reverted = await islandHistory("undo", []);
    const restored = await islandHistory("redo", left);
    const delayed = await holdEditReply();
    try {
      await mouse([[3.5, 2.5]]);
      assert.equal(await delayed.held, true);
      const previous = await page.evaluateHandle(() => segEditJob);
      assert.equal(await tool.isEnabled(), false);
      await page.locator("#folder").setInputFiles(replacement);
      await editingPixels(page, [], { series: "uid:2.25.265002" });
      assert.equal(await scope.inputValue(), "slice", "replacement resets stack scope");
      await viewerAction(tool, "selectOption", "brush");
      await viewerAction(page.locator("#seg-radius"), "fill", "1");
      const newer = await gesture("brush", [[2.5, 2.5]]);
      await editingPixels(page, cross);
      const old = actionReply("region-grow");
      delayed.release();
      const late = await old;
      assert.ok(late.ok());
      await previous.evaluate(job => job.settled);
      await previous.dispose();
      const preserved = await editingPixels(page, cross, { series: "uid:2.25.265002" });
      assert.equal(await page.evaluate(() => segEditSessions.get(viewports[activeCell].seriesKey).revision),
        newer.revision);
      await history("undo", "undo", []);
      assert.equal(await page.locator("#undo-button").isEnabled(), false);
      if (receipts) receipts.settle({ grown, untouched, distant, reverted, restored, preserved,
        counts: [slice.changed, stack.covered, stack.changed] }, "#seg-grow-scope");
    } finally {
      delayed.release();
    }

    // F-313 S1. A second cell of the same series in 1:1 display cannot edit,
    // but its key names the session's revision, so an edit from the first
    // cell redraws it at the new revision.
    await viewerAction(page.locator("#tool-pan"), "click");
    await viewerAction(tool, "selectOption", "");
    await viewerAction(page.locator("#layout"), "click");
    await page.locator('#layout-picker [aria-label="2 by 1"]').click();
    await page.locator('.cell[data-cell="1"]').click();
    await page.waitForFunction(() => activeCell === 1);
    await page.locator("#series-list button", { hasText: "Editing series" }).click();
    await page.waitForFunction(() => viewports[1].seriesKey === viewports[0].seriesKey
      && viewports[1].paintedImage === currentImage(viewports[1]));
    await viewerAction(page.locator("#one-to-one"), "click");
    await page.waitForFunction(() => viewports[1].zoomMode === "one"
      && viewports[1].paintedImage === currentImage(viewports[1]));
    assert.equal(await page.locator("#seg-editor-limit").textContent(), "Leave 1:1 display to edit a segmentation.");
    await page.locator('.cell[data-cell="0"]').click();
    await page.waitForFunction(() => activeCell === 0);
    await gesture("brush", [[2.5, 2.5]]);
    await page.waitForFunction(() => {
      const vp = viewports[1], key = cacheKey(currentImage(vp), vp);
      return key.includes("\0edit:") && vp.paintedImage === currentImage(vp) && vp.paintedKey === key;
    });

    // F-313 N2. A pump parked on an in-flight edit does not hold up a
    // replacement folder's first draw: the replacement aborts the main
    // signal, which ends the wait before the edit's reply is released.
    const third = join(scratch, "third");
    mkdirSync(third);
    writeEditingFixtures(third, 266);
    const heldBrush = await holdEditReply();
    try {
      const brushed = actionReply("brush");
      await mouse([[0.5, 0.5]]);
      assert.equal(await heldBrush.held, true);
      const refused = staleRefusal();
      await pressDuringEdit("ArrowRight");
      await refusalHandled(refused, 1);
      await page.locator("#folder").setInputFiles(third);
      await page.waitForFunction(() => viewports[0].seriesKey === "uid:2.25.266002"
        && viewports[0].paintedImage === currentImage(viewports[0]));
      heldBrush.release();
      assert.ok((await brushed).ok());
    } finally {
      heldBrush.release();
    }
    assert.deepEqual(errors, []);
    return { editing: true, chronologicalUndoRedo: true, staleReplyDiscarded: true, exportedBytes: bytes.length,
      actions: requests.map(request => request.action.kind), actualTier: tier,
      ...(mprFixture ? { mprLimit: true, devices } : {}) };
  } finally {
    await browser.close();
  }
}

async function main() {
  const scratch = mkdtempSync(join(tmpdir(), "ocelli-segmentation-"));
  let server;
  try {
    const fixtures = makeSegFixtures(scratch);
    const { chromium } = await loadPlaywright();
    const runId = process.env.OCELLI_WORKFLOW_RECEIPTS_RUN;
    if (runId) assert(process.env.OCELLI_SEG_VIEWER, "segmentation receipt needs its pinned release");
    const binary = process.env.OCELLI_SEG_VIEWER || await ensureViewerBinary("release", true);
    const remote = process.argv.includes("--remote-segmentation");
    server = await startViewer(binary, remote ? {
      OCELLI_VIEWER_STUDIES_SERVICE_URL: REMOTE,
      OCELLI_VIEWER_WADO_URI_URL: REMOTE + "/wado",
    } : undefined);
    let receipts;
    if (runId) {
      const { createSegmentationObserver } = await import("./segmentation-case-receipts.mjs");
      const { observeImagesControl } = await import("./rendered-workflows.mjs");
      const args = process.argv.slice(2).join(" ");
      const invocation = new Map([
        ["", "segmentation/default"], ["--mpr-planar-tier-c", "segmentation/mpr-planar-tier-c"],
        ["--editing", "segmentation/editing"], ["--surface-acquired", "segmentation/surface-acquired"],
        ["--rt-acquired", "segmentation/rt-acquired"],
        ["--surface3d-tier-a", "segmentation/surface3d-tier-a"],
        ["--remote-segmentation", "segmentation/remote-segmentation"],
      ]).get(args);
      const assets = JSON.parse(readFileSync(process.env.OCELLI_WORKFLOW_RECEIPTS_ASSETS, "utf8"));
      const observer = { runId, invocation, binary, viewerUrl: server.url, observeControl: observeImagesControl, assets };
      if (invocation === "segmentation/surface3d-tier-a") {
        const { createOpaqueSurfaceObserver } = await import("./opaque-surface-case-receipts.mjs");
        receipts = await createOpaqueSurfaceObserver(observer);
      } else {
        receipts = await createSegmentationObserver(observer);
      }
    }
    const tier = ["A", "B", "C"].find(value => process.argv.includes("--mpr-tier-" + value.toLowerCase()));
    const planarTier = ["A", "B", "C"].find(value => process.argv.includes("--mpr-planar-tier-" + value.toLowerCase()));
    const binaryAndContourTier = ["A", "B", "C"].find(value => process.argv.includes("--mpr-binary-contour-tier-" + value.toLowerCase()));
    const colourTier = ["A", "B", "C"].find(value =>
      process.argv.includes("--mpr-colour-order-tier-" + value.toLowerCase()));
    const obliqueSurfaceTier = ["A", "B", "C"].find(value =>
      process.argv.includes("--mpr-surface-oblique-tier-" + value.toLowerCase()));
    const solidTier = ["A", "B", "C"].find(value => process.argv.includes("--surface3d-tier-" + value.toLowerCase()));
    const editingTier = ["A", "B", "C"].find(value => process.argv.includes("--editing-tier-" + value.toLowerCase()));
    let result;
    if (remote) {
      result = await remoteSegmentation(server.url, chromium, scratch, receipts);
    } else if (obliqueSurfaceTier) {
      result = await mprOverlay(server.url, chromium, makeObliqueSurfaceFixtures(scratch), obliqueSurfaceTier);
    } else if (planarTier || binaryAndContourTier || colourTier) {
      result = await mprOverlay(server.url, chromium,
        makePlanarFixtures(scratch, Boolean(binaryAndContourTier), Boolean(colourTier)),
        planarTier ?? binaryAndContourTier ?? colourTier, receipts);
    } else if (solidTier) {
      const testRecovery = process.argv.includes("--surface3d-recovery");
      const testBudget = process.argv.includes("--surface3d-budget");
      const testPeer = testBudget || process.argv.includes("--surface3d-peer");
      const testUnsupported = process.argv.includes("--surface3d-unsupported");
      assert.ok(!testRecovery || solidTier === "A", "the device recovery control requires Tier A");
      assert.ok(!testPeer || solidTier !== "C", "the peer control requires physical 3D display");
      assert.ok(!testUnsupported || (!testBudget && solidTier !== "C"), "the presentation control requires physical 3D and its own selection");
      result = await mprOverlay(
        server.url, chromium, { ...makeSolidFixtures(scratch, testPeer, testBudget, testUnsupported), testRecovery }, solidTier, receipts,
      );
    } else if (tier) result = await mprOverlay(server.url, chromium, fixtures, tier);
    else if (editingTier) result = await editingWorkflow(server.url, chromium, scratch, editingTier, fixtures.acquired);
    else if (process.argv.includes("--editing")) {
      result = await editingWorkflow(server.url, chromium, scratch, "C", null, receipts);
      result.staleBound = await editingStaleBound(server.url, binary, chromium, scratch);
    }
    else if (process.argv.includes("--rt-acquired")) {
      result = await acquiredRtOverlay(server.url, chromium, makeRtFixtures(scratch), receipts);
    } else if (process.argv.includes("--surface-acquired")) {
      result = await acquiredSurfaceOverlay(server.url, chromium, makePlanarFixtures(scratch).acquired, receipts);
    } else result = await acquiredOverlay(server.url, chromium, fixtures, receipts);
    await receipts?.finish();
    console.log(JSON.stringify(result));
  } finally {
    if (server) await stopByPid(server.pid);
    rmSync(scratch, { recursive: true, force: true });
  }
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main().catch(error => { console.error(error.stack || error.message); process.exitCode = 1; });
}
