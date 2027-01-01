import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { firstDifferentLine, normalize } from "./orcaGcode";
import { expectFamilyArchive, lanes as nativeLanes, nativeMember, nativeReadback } from "./planarCutDowelArchive";
import { columnMajor, expectCutScene, exportedGeometry, type PublicScene } from "./planarCutOracle";
import { cutSide, grooveRequest, runCut, type CutSide } from "./cutProbe";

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
type Groove = typeof groove & { count?: number; gap?: number };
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
  const outDir = join(test.info().project.outputDir, "planar-cut-dovetail-grooves-page");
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

function grooveReference(
  info: TestInfo,
  geometry: Groove,
  sourceFixture: string,
  sides?: { upper: CutSide; lower: CutSide },
) {
  const { depth, width, flapAngleDegrees, grooveAngleDegrees, depthTolerance, widthTolerance, count, gap } = geometry;
  const probe = oraclePath("ARES_ORCA_CUT_PLANE_BIN", "Orca Cut chain probe", "tools/chain-probe/cut-plane.nix");
  test.skip(probe === null, "The Dovetail cut probe is required");
  mkdirSync(info.outputDir, { recursive: true });
  const request = grooveRequest({
    plane: { center: [135.5, 136, 5], rotation_degrees: [0, 0, 0] },
    groove: {
      inverse_zoom: 1 / 16,
      depth,
      width,
      flaps_angle_degrees: flapAngleDegrees,
      angle_degrees: grooveAngleDegrees,
      depth_tolerance: depthTolerance,
      width_tolerance: widthTolerance,
      count: count ?? 1,
      gap: gap ?? 10,
    },
    ...sides,
  });
  const reference = runCut(probe!, sourceFixture, request, info);
  const kept = sides ? [sides.upper.keep, sides.lower.keep].filter(Boolean).length : 2;
  expect(reference.receipt).toMatchObject({
    plane_center: center,
    rotation_degrees: identity,
    plane_normal: [0, 0, 1],
    object_count: kept,
    volume_count: kept,
    admission: {
      allowed: true,
      flaps_fit: true,
      line_hits: Array.from({ length: 4 * (count ?? 1) }, () => true),
    },
    groove: {
      depth: Math.fround(depth),
      width: Math.fround(width),
      flaps_angle_degrees: flapAngleDegrees,
      angle_degrees: grooveAngleDegrees,
      depth_tolerance: Math.fround(depthTolerance),
      width_tolerance: Math.fround(widthTolerance),
      ...(count === undefined ? {} : { count }),
      ...(gap === undefined ? {} : { gap }),
    },
  });
  return reference;
}

async function compareMembers(page: Page, path: string, streams: string[][], info: TestInfo) {
  const comparisons = [];
  for (const [member, role] of roles.entries()) {
    await load(page, path);
    await call(page, "deleteObject", 1 - member);
    const gcode = await call<string>(page, "slice", 1);
    expect(gcode).toContain(";TYPE:Outer wall");
    writeFileSync(info.outputPath(`ares-${role}.gcode`), gcode);
    const actual = normalize(gcode, "Ares");
    for (const [index, lane] of lanes.entries()) {
      comparisons.push({ role, lane, firstDifference: firstDifferentLine(actual, streams[index][member]) });
    }
  }
  writeFileSync(info.outputPath("comparisons.json"), JSON.stringify(comparisons));
  for (const { role, lane, firstDifference } of comparisons) {
    expect(firstDifference, `${role} whole G-code vs ${lane}`).toBeNull();
  }
}

async function references(page: Page, info: TestInfo, geometry: Groove, sourceFixture: string, readback = true) {
  const { project, receipt } = grooveReference(info, geometry, sourceFixture);
  const native = await expectFamilyArchive(page, project, undefined, []);
  const streams = [];
  for (const lane of lanes) {
    const source = readback ? nativeReadback(project, lane, info.outputPath("native", lane, "readback")) : project;
    const archive = readback ? await expectFamilyArchive(page, source, native.id, []) : native;
    streams.push(
      roles.map((_, member) =>
        nativeMember(source, lane, info.outputPath("native", lane, roles[member]), [archive.identifyIds[1 - member]]),
      ),
    );
  }
  return { project, receipt, streams };
}

function wideFixture(info: TestInfo, factor = 3) {
  const path = info.outputPath("wide.3mf");
  const files = unzipSync(readFileSync(fixture));
  const modelPath = "3D/Objects/cut-prism.stl_1.model";
  const original = strFromU8(files[modelPath]);
  const widened = original.replace(
    /(<vertex x=")([^"]+)(")/g,
    (_, prefix, value, suffix) => `${prefix}${Number(value) * factor}${suffix}`,
  );
  expect(widened).not.toBe(original);
  files[modelPath] = strToU8(widened);
  writeFileSync(path, zipSync(files));
  return path;
}

const countWitnesses = [
  { label: "Count 1 with the default Gap", geometry: { ...groove, count: 1, gap: 10 } },
  { label: "Count 2 with the default Gap", geometry: { ...groove, count: 2, gap: 10 } },
  { label: "Count 2 with a changed Gap", geometry: { ...groove, count: 2, gap: 6 } },
];
for (const { label, geometry } of countWitnesses) {
  test(`replays a Native-authored Dovetail at ${label}`, async ({ page }, info) => {
    const sourceFixture = wideFixture(info);
    const { project, streams } = await references(page, info, geometry, sourceFixture);
    await load(page, project);
    const resaved = info.outputPath("ares-replayed.3mf");
    writeFileSync(resaved, await save(page));
    await compareMembers(page, resaved, streams, info);
  });

  test(`authors a Dovetail at ${label}`, async ({ page }, info) => {
    const sourceFixture = wideFixture(info);
    const { receipt, streams } = await references(page, info, geometry, sourceFixture, false);
    const frame = {
      center: receipt.plane_center!,
      rotation: columnMajor(receipt.cut_frame!.slice(0, 3).map((row) => row.slice(0, 3))),
    };
    await load(page, sourceFixture);
    await call(page, "cut", 0, 0, frame, { groove: geometry.count === 1 ? groove : geometry });
    expectCutScene(await scene(page), receipt.objects);
    const saved = info.outputPath("ares-cut.3mf");
    writeFileSync(saved, await save(page));
    await expectFamilyArchive(page, saved, undefined, []);
    await load(page, saved);
    expectCutScene(await scene(page), receipt.reopened_objects!);
    await compareMembers(page, saved, streams, info);
  });
}

async function expectRejection(page: Page, info: TestInfo, geometry: Groove, diagnostic: string) {
  await load(page, fixture);
  const before = await scene(page);
  const beforeBytes = await save(page);
  const result = await call(page, "cut", 0, 0, plane, { groove: geometry }).then(() => "accepted", String);
  expect(await scene(page)).toEqual(before);
  expect((await save(page)).equals(beforeBytes)).toBe(true);
  writeFileSync(info.outputPath("before-rejected-cut.3mf"), beforeBytes);
  writeFileSync(info.outputPath("after-rejected-cut.3mf"), await save(page));
  expect(result).toContain(diagnostic);
}

for (const count of [0, 101]) {
  test(`rejects Dovetail Count ${count} without editing the project`, async ({ page }, info) => {
    await expectRejection(page, info, { ...groove, count }, "Count must be in [1, 100]");
  });
}

for (const count of [1, 3]) {
  test(`saved Dovetail Count ${count} keeps the original geometry`, async ({ page }, info) => {
    const sourceFixture = wideFixture(info, count === 3 ? 5 : 3);
    const geometry = { ...groove, count, gap: 10 };
    const { receipt, project: nativeProject } = grooveReference(info, geometry, sourceFixture);
    const frame = {
      center: receipt.plane_center!,
      rotation: columnMajor(receipt.cut_frame!.slice(0, 3).map((row) => row.slice(0, 3))),
    };
    await load(page, sourceFixture);
    await call(page, "cut", 0, 0, frame, { groove: geometry });
    const saved = info.outputPath(`ares-dovetail-count-${count}.3mf`);
    writeFileSync(saved, await save(page));
    const nativeGeometry = await exportedGeometry(page, nativeProject);
    const aresGeometry = await exportedGeometry(page, saved);
    expect(aresGeometry).toEqual(nativeGeometry);
  });
}

const afterCutScenarios: {
  label: string;
  upper: CutSide;
  lower: CutSide;
  placement: { upper: "keepOrientation" | "placeOnCut" | "flip"; lower: "keepOrientation" | "placeOnCut" | "flip" };
}[] = [
  {
    label: "upper keeps orientation and the lower part flips",
    upper: cutSide(true, false, false),
    lower: cutSide(true, false, true),
    placement: { upper: "keepOrientation", lower: "flip" },
  },
  {
    label: "only the lower part is kept",
    upper: cutSide(false, false, false),
    lower: cutSide(true, false, false),
    placement: { upper: "keepOrientation", lower: "keepOrientation" },
  },
];

for (const scenario of afterCutScenarios) {
  test(`Dovetail After cut matches Native when ${scenario.label}`, async ({ page }, info) => {
    const { receipt, project: nativeProject } = grooveReference(info, groove, fixture, {
      upper: scenario.upper,
      lower: scenario.lower,
    });
    const frame = {
      center: receipt.plane_center!,
      rotation: columnMajor(receipt.cut_frame!.slice(0, 3).map((row) => row.slice(0, 3))),
    };
    await load(page, fixture);
    await call(page, "cut", 0, 0, frame, {
      groove,
      keepUpper: scenario.upper.keep,
      keepLower: scenario.lower.keep,
      placement: scenario.placement,
    });
    expectCutScene(await scene(page), receipt.objects);
    const saved = info.outputPath("ares-after-cut.3mf");
    writeFileSync(saved, await save(page));
    expect(await exportedGeometry(page, saved)).toEqual(await exportedGeometry(page, nativeProject));
    await load(page, saved);
    expectCutScene(await scene(page), receipt.reopened_objects!);
  });
}
