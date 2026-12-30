import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { firstDifferentLine, normalize } from "./orcaGcode";
import {
  expectFamilyArchive,
  lanes as nativeLanes,
  nativeMember,
  nativeMemberWithEmptyFirstLayer,
  nativeReadback,
} from "./planarCutDowelArchive";
import { columnMajor, expectCutScene, type PublicScene } from "./planarCutOracle";
import { grooveRequest, runCut, shiftedCenter } from "./cutProbe";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
const center: [number, number, number] = [135.5, 136, 5];
const plane = { center, rotation: [1, 0, 0, 0, 1, 0, 0, 0, 1] };
const groove = {
  depth: 1,
  width: 4,
  flapAngleDegrees: 60,
  grooveAngleDegrees: 0,
  depthTolerance: 0.1,
  widthTolerance: 0.1,
};
const roles = ["upper", "lower"] as const;
const oracleLane = process.env.ARES_DOVETAIL_ORACLE_LANE;
const lanes = nativeLanes.filter((lane) => oracleLane === undefined || lane === oracleLane);
if (!lanes.length) throw new Error("ARES_DOVETAIL_ORACLE_LANE must be official or seeded");

type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;
const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(([name, values]) => (window as unknown as { plater: Harness }).plater[name](...values), [
    method,
    args,
  ] as const) as Promise<T>;
const scene = (page: Page) => call<PublicScene>(page, "scene");
const save = (page: Page) => call<number[]>(page, "saveProject").then((bytes) => Buffer.from(bytes));
const load = (page: Page, path: string) => call(page, "load", [...readFileSync(path)], basename(path));

let server: PreviewServer;
test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "planar-cut-dovetail-page");
  const options = {
    root,
    logLevel: "warn" as const,
    build: { outDir, emptyOutDir: true, target: "es2022" },
  };
  await build(options);
  server = await preview({ ...options, preview: { host: "127.0.0.1", port: 0 } });
});
test.afterAll(async () => server?.close());
test.beforeEach(async ({ page }) => {
  await page.goto(server.resolvedUrls!.local[0]);
  await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
});

type Rotation = readonly [number, number, number];
const identity: Rotation = [0, 0, 0];

type Shift = { local_x_shift?: number; normal_shift?: number };
type Rejection = "flaps" | "lines" | "miss";
function grooveReference(
  info: TestInfo,
  geometry = groove,
  rejection?: Rejection,
  rotation = identity,
  shift: Shift = {},
) {
  const { depth, width, flapAngleDegrees, grooveAngleDegrees, depthTolerance, widthTolerance } = geometry;
  const probe = oraclePath("ARES_ORCA_CUT_PLANE_BIN", "Orca Cut chain probe", "tools/chain-probe/cut-plane.nix");
  test.skip(probe === null, "The Dovetail cut probe is required");
  mkdirSync(info.outputDir, { recursive: true });
  const request = grooveRequest({
    plane: {
      center: shiftedCenter(
        center,
        [rotation[0], rotation[1], rotation[2]],
        shift.local_x_shift ?? 0,
        shift.normal_shift ?? 0,
      ),
      rotation_degrees: [rotation[0], rotation[1], rotation[2]],
    },
    groove: {
      inverse_zoom: 1 / 16,
      depth,
      width,
      flaps_angle_degrees: flapAngleDegrees,
      angle_degrees: grooveAngleDegrees,
      depth_tolerance: depthTolerance,
      width_tolerance: widthTolerance,
      count: 1,
      gap: 10,
    },
  });
  const reference = runCut(probe!, fixture, request, info, { rejected: rejection !== undefined });
  const outerHit = rejection !== "miss";
  const innerHit = outerHit && rejection !== "lines";
  expect(reference.receipt).toMatchObject({
    ...(shift.local_x_shift || shift.normal_shift ? {} : { plane_center: center }),
    rotation_degrees: [rotation[0], rotation[1], rotation[2]],
    ...(rotation[0] === 0 && rotation[1] === 0 ? { plane_normal: [0, 0, 1] } : {}),
    ...(rejection ? {} : { object_count: 2, volume_count: 2 }),
    admission: {
      allowed: rejection === undefined,
      flaps_fit: rejection !== "flaps",
      line_hits: [outerHit, innerHit, outerHit, innerHit],
    },
    groove: {
      depth: Math.fround(depth),
      width: Math.fround(width),
      flaps_angle_degrees: flapAngleDegrees,
      angle_degrees: grooveAngleDegrees,
      depth_tolerance: Math.fround(depthTolerance),
      width_tolerance: Math.fround(widthTolerance),
    },
  });
  return reference;
}

async function compareMembers(page: Page, path: string, streams: (string | null)[][], info: TestInfo) {
  const comparisons = [];
  for (const [member, role] of roles.entries()) {
    await load(page, path);
    await call(page, "deleteObject", 1 - member);
    const slice = call<string>(page, "slice", 1);
    if (streams.every((stream) => stream[member] === null)) {
      const diagnostic = await slice.then(() => "unexpected slice success", String);
      writeFileSync(info.outputPath(`ares-${role}-slice-error.txt`), diagnostic);
      expect(diagnostic).toMatch(/empty first layer/i);
      continue;
    }
    const gcode = await slice;
    expect(gcode).toContain(";TYPE:Outer wall");
    writeFileSync(info.outputPath(`ares-${role}.gcode`), gcode);
    const actual = normalize(gcode, "Ares");
    for (const [index, lane] of lanes.entries()) {
      const expected = streams[index][member];
      expect(expected).not.toBeNull();
      comparisons.push({ role, lane, firstDifference: firstDifferentLine(actual, expected!) });
    }
  }
  writeFileSync(info.outputPath("comparisons.json"), JSON.stringify(comparisons));
  for (const { role, lane, firstDifference } of comparisons) {
    expect(firstDifference, `${role} whole G-code vs ${lane}`).toBeNull();
  }
}

async function references(page: Page, info: TestInfo, geometry = groove, rotation = identity, shift?: Shift) {
  const { project, receipt } = grooveReference(info, geometry, undefined, rotation, shift);
  const native = await expectFamilyArchive(page, project, undefined, []);
  const streams = [];
  for (const lane of lanes) {
    const readback = nativeReadback(project, lane, info.outputPath("native", lane, "readback"));
    const reopened = await expectFamilyArchive(page, readback, native.id, []);
    streams.push(
      roles.map((role, member) => {
        const work = info.outputPath("native", lane, role);
        const skip = reopened.identifyIds[1 - member];
        if (role === "upper" && geometry.widthTolerance === 0) {
          nativeMemberWithEmptyFirstLayer(readback, lane, work, skip);
          return null;
        }
        return nativeMember(readback, lane, work, [skip]);
      }),
    );
  }
  return { project, receipt, streams };
}

for (const widthTolerance of [0.1, 0]) {
  test(`replays a Native-authored Dovetail with ${widthTolerance} mm width tolerance`, async ({ page }, info) => {
    const { project, streams } = await references(page, info, { ...groove, widthTolerance });
    await compareMembers(page, project, streams, info);
  });
}

type Witness = { label: string; geometry: typeof groove; rotation?: Rotation; shift?: Shift };
const witnesses: Witness[] = [
  ...[
    [60, 0],
    [45, 0],
    [120, 0],
    [60, 6],
    [60, 9],
  ].map(([flapAngleDegrees, grooveAngleDegrees]) => ({
    label: `${flapAngleDegrees}° flap and ${grooveAngleDegrees}° groove`,
    geometry: { ...groove, flapAngleDegrees, grooveAngleDegrees },
  })),
  ...[
    [0, 0.1],
    [0.3, 0.1],
    [0.1, 0],
    [0.1, 1.2],
    [0.3, 1.2],
  ].map(([depthTolerance, widthTolerance]) => ({
    label: `${depthTolerance} mm depth and ${widthTolerance} mm width tolerance`,
    geometry: { ...groove, depthTolerance, widthTolerance },
  })),
];
const dimensionWitnesses: Witness[] = [
  ...[
    [1.25, 4],
    [1, 3.5],
    [4, 4],
    [1, 1],
  ].map(([depth, width]) => ({
    label: `${depth} mm depth and ${width} mm width`,
    geometry: { ...groove, depth, width },
  })),
  {
    label: "1.25 mm depth with 0.35 mm depth tolerance",
    geometry: { ...groove, depth: 1.25, depthTolerance: 0.35 },
  },
];
const frameWitnesses: Witness[] = [
  ...[45, 90, 135].map((yaw) => ({
    label: `${yaw}° cut-frame yaw`,
    geometry: groove,
    rotation: [0, 0, yaw] as const,
  })),
  ...[15, 45].map((tilt) => ({
    label: `${tilt}° X tilt`,
    geometry: groove,
    rotation: [tilt, 0, 0] as const,
  })),
  ...[15, 45].map((tilt) => ({
    label: `${tilt}° Y tilt`,
    geometry: groove,
    rotation: [0, tilt, 0] as const,
  })),
  {
    label: "15° Y tilt followed by 15° X tilt",
    geometry: groove,
    rotation: [15, 15, 0] as const,
  },
];
const shiftedWitnesses: Witness[] = [
  { label: "−1 mm local X shift", geometry: groove, shift: { local_x_shift: -1 } },
  { label: "+1 mm local X shift", geometry: groove, shift: { local_x_shift: 1 } },
  { label: "+1 mm local X shift at 45° yaw", geometry: groove, rotation: [0, 0, 45], shift: { local_x_shift: 1 } },
  { label: "+1 mm local X shift at 15° Y tilt", geometry: groove, rotation: [0, 15, 0], shift: { local_x_shift: 1 } },
  { label: "+1 mm horizontal normal move", geometry: groove, shift: { normal_shift: 1 } },
  { label: "+1 mm normal move at 15° X tilt", geometry: groove, rotation: [15, 0, 0], shift: { normal_shift: 1 } },
  { label: "−1 mm normal move at 15° X tilt", geometry: groove, rotation: [15, 0, 0], shift: { normal_shift: -1 } },
];
const exclusionWitnesses: Witness[] = [0, 15, 45].map((tilt) => ({
  label: `${tilt}° Y tilt (exclusion outline)`,
  geometry: groove,
  rotation: [0, tilt, 0] as const,
}));
const frameAndDimension = [...dimensionWitnesses, ...frameWitnesses, ...shiftedWitnesses];
for (const { label, geometry, rotation, shift } of [...frameAndDimension, ...exclusionWitnesses]) {
  test(`replays a Native-authored Dovetail at ${label}`, async ({ page }, info) => {
    const { project, streams } = await references(page, info, geometry, rotation, shift);
    await load(page, project);
    const resaved = info.outputPath("ares-replayed.3mf");
    writeFileSync(resaved, await save(page));
    await compareMembers(page, resaved, streams, info);
  });
}
for (const { label, geometry, rotation, shift } of [...witnesses, ...frameAndDimension]) {
  test(`authors a Dovetail at ${label}`, async ({ page }, info) => {
    const { receipt, streams } = await references(page, info, geometry, rotation, shift);
    const frame = {
      center: receipt.plane_center!,
      rotation: columnMajor(receipt.cut_frame!.slice(0, 3).map((row) => row.slice(0, 3))),
    };
    await load(page, fixture);
    const before = await scene(page);
    const beforeBytes = await save(page);
    try {
      await call(page, "cut", 0, 0, frame, { groove: geometry });
    } catch (error) {
      expect(await scene(page)).toEqual(before);
      const afterBytes = await save(page);
      expect(afterBytes.equals(beforeBytes)).toBe(true);
      writeFileSync(info.outputPath("before-rejected-cut.3mf"), beforeBytes);
      writeFileSync(info.outputPath("after-rejected-cut.3mf"), afterBytes);
      throw error;
    }
    const live = await scene(page);
    writeFileSync(info.outputPath("ares-scene.json"), JSON.stringify(live));
    expectCutScene(live, receipt.objects);
    const saved = info.outputPath("ares-cut.3mf");
    writeFileSync(saved, await save(page));
    const { id } = await expectFamilyArchive(page, saved, undefined, []);
    await load(page, saved);
    expectCutScene(await scene(page), receipt.reopened_objects!);
    const resaved = info.outputPath("ares-resaved.3mf");
    writeFileSync(resaved, await save(page));
    await expectFamilyArchive(page, resaved, id, []);
    await compareMembers(page, resaved, streams, info);
  });
}

function scaledFrustum(info: TestInfo) {
  const path = info.outputPath("small.3mf");
  const files = unzipSync(readFileSync(fixture));
  const modelPath = "3D/3dmodel.model";
  const original = strFromU8(files[modelPath]);
  const scaled = original.replace(
    'transform="1 0 0 0 1 0 0 0 1 135.5 136 6"',
    'transform="0.25 0 0 0 0.25 0 0 0 0.25 135.5 136 1.5"',
  );
  expect(scaled).not.toBe(original);
  files[modelPath] = strToU8(scaled);
  writeFileSync(path, zipSync(files));
  return path;
}

const rejected: { field: string; value: number; diagnostic: string; small?: boolean }[] = [];
for (const field of ["depth", "width"]) {
  for (const value of [0.99999999, 4.0000001]) {
    rejected.push({ field, value, diagnostic: `${field} must be in [1, 4]` });
  }
}
for (const value of [29.9999999, 120.0000001]) {
  rejected.push({
    field: "flapAngleDegrees",
    value,
    diagnostic: "flapAngleDegrees must be in [30, 120]",
  });
}
for (const value of [-1e-46, 15.0000001]) {
  rejected.push({
    field: "grooveAngleDegrees",
    value,
    diagnostic: "grooveAngleDegrees must be in [0, 15]",
  });
}
rejected.push({
  field: "grooveAngleDegrees",
  value: 15,
  diagnostic: "groove lines must intersect the selected solid",
});
for (const [field, maximum] of [
  ["depthTolerance", 0.3],
  ["widthTolerance", 1.2],
] as const) {
  for (const value of [-1e-46, Math.fround(maximum) + 1e-9]) {
    rejected.push({ field, value, diagnostic: `${field} must be in [0, ${maximum}]` });
  }
}
// Extents 2.5 × 3.5 × 3 mm produce a 1 mm upper dimension bound.
rejected.push({ field: "width", value: 1.01, diagnostic: "width must be in [1, 1]", small: true });
for (const { field, value, diagnostic, small } of rejected) {
  test(`rejects Dovetail ${field} ${value} without editing the project`, async ({ page }, info) => {
    const geometry = { ...groove, [field]: value };
    if (field === "grooveAngleDegrees" && value === 15) grooveReference(info, geometry, "lines");
    await expectRejection(page, info, geometry, diagnostic, { small });
  });
}

test("rejects in-range dimensions when the Dovetail flaps are too wide", async ({ page }, info) => {
  const geometry = { ...groove, depth: 2, width: 1, flapAngleDegrees: 120 };
  grooveReference(info, geometry, "flaps");
  await expectRejection(page, info, geometry, "flaps must fit within the groove width");
});

test("rejects clearance above 30% of the submitted Dovetail width", async ({ page }, info) => {
  await expectRejection(
    page,
    info,
    { ...groove, width: 1, widthTolerance: 0.31 },
    "widthTolerance must be in [0, 0.3]",
  );
});

test("rejects a local X move whose groove misses the solid", async ({ page }, info) => {
  const { receipt } = grooveReference(info, groove, "miss", identity, { local_x_shift: 100 });
  const frame = { ...plane, center: receipt.plane_center! as [number, number, number] };
  await expectRejection(page, info, groove, "groove lines must intersect the selected solid", { frame });
});

async function expectRejection(
  page: Page,
  info: TestInfo,
  geometry: typeof groove,
  diagnostic: string,
  { small = false, frame = plane } = {},
) {
  await load(page, small ? scaledFrustum(info) : fixture);
  const before = await scene(page);
  const beforeBytes = await save(page);
  if (small) frame = { ...frame, center: [center[0], center[1], center[2] / 4] };
  const result = await call(page, "cut", 0, 0, frame, { groove: geometry }).then(() => "accepted", String);
  expect(await scene(page)).toEqual(before);
  const afterBytes = await save(page);
  expect(afterBytes.equals(beforeBytes)).toBe(true);
  writeFileSync(info.outputPath("before-rejected-cut.3mf"), beforeBytes);
  writeFileSync(info.outputPath("after-rejected-cut.3mf"), afterBytes);
  expect(result).toContain(diagnostic);
}
