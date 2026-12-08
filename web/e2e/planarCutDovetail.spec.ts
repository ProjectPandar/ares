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
  lanes,
  nativeMember,
  nativeMemberWithEmptyFirstLayer,
  nativeReadback,
} from "./planarCutDowelArchive";
import { expectCutScene, nativeCut, type PublicScene } from "./planarCutOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
const center = [135.5, 136, 5];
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

function grooveReference(info: TestInfo, geometry = groove, rejected = false) {
  const { flapAngleDegrees, grooveAngleDegrees, depthTolerance, widthTolerance } = geometry;
  const probe = oraclePath("ARES_ORCA_CUT_GROOVE_BIN", "Orca Dovetail cut probe", "tools/chain-probe/cut-groove.nix");
  test.skip(probe === null, "The Dovetail cut probe is required");
  mkdirSync(info.outputDir, { recursive: true });
  const request = info.outputPath("groove.json");
  const initialized = flapAngleDegrees === groove.flapAngleDegrees;
  const name = "dovetail";
  writeFileSync(
    request,
    JSON.stringify({
      name,
      bed_z: center[2],
      inverse_zoom: 1 / 16,
      groove: {
        ...(initialized ? {} : { flaps_angle_degrees: flapAngleDegrees }),
        angle_degrees: grooveAngleDegrees,
        depth_tolerance: depthTolerance,
        width_tolerance: widthTolerance,
      },
    }),
  );
  const reference = nativeCut(probe!, fixture, name, info, request, true, rejected);
  expect(reference.receipt).toMatchObject({
    plane_center: center,
    ...(rejected ? {} : { object_count: 2, volume_count: 2 }),
    admission: {
      allowed: !rejected,
      flaps_fit: true,
      line_hits: [true, !rejected, true, !rejected],
    },
    groove: {
      depth: groove.depth,
      width: groove.width,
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

async function references(page: Page, info: TestInfo, geometry = groove) {
  const { project, receipt } = grooveReference(info, geometry);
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

const witnesses = [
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
for (const { label, geometry } of witnesses) {
  test(`authors a centered Dovetail at ${label}`, async ({ page }, info) => {
    const { receipt, streams } = await references(page, info, geometry);
    await load(page, fixture);
    const before = await scene(page);
    const beforeBytes = await save(page);
    try {
      await call(page, "cut", 0, 0, plane, { groove: geometry });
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

const rejected: { field: string; value: number; diagnostic: string; small?: boolean }[] = Object.entries(groove)
  .filter(([field]) => field === "depth" || field === "width")
  .map(([field, value]) => ({
    field,
    value: value + 0.01,
    diagnostic: `${field} must be ${value}`,
  }));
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
// Extents 2.5 × 3.5 × 3 mm cap the width tolerance at 0.5 mm, below 30% of the requested width.
rejected.push({
  field: "widthTolerance",
  value: 0.6,
  diagnostic: "widthTolerance must be in [0, 0.5]",
  small: true,
});
for (const { field, value, diagnostic, small } of rejected) {
  test(`rejects Dovetail ${field} ${value} without editing the project`, async ({ page }, info) => {
    if (field === "grooveAngleDegrees" && value === 15) {
      grooveReference(info, { ...groove, grooveAngleDegrees: value }, true);
    }
    await load(page, small ? scaledFrustum(info) : fixture);
    const before = await scene(page);
    const beforeBytes = await save(page);
    const frame = small ? { ...plane, center: [center[0], center[1], center[2] / 4] } : plane;
    const result = await call(page, "cut", 0, 0, frame, {
      groove: { ...groove, [field]: value },
    }).then(() => "accepted", String);
    expect(await scene(page)).toEqual(before);
    const afterBytes = await save(page);
    expect(afterBytes.equals(beforeBytes)).toBe(true);
    writeFileSync(info.outputPath("before-rejected-cut.3mf"), beforeBytes);
    writeFileSync(info.outputPath("after-rejected-cut.3mf"), afterBytes);
    expect(result).toContain(diagnostic);
  });
}
