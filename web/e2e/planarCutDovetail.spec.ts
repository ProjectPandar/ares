import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { firstDifferentLine, normalize } from "./orcaGcode";
import { expectFamilyArchive, lanes, nativeMember, nativeReadback } from "./planarCutDowelArchive";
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
  const options = { root, logLevel: "warn" as const, build: { outDir, emptyOutDir: true, target: "es2022" } };
  await build(options);
  server = await preview({ ...options, preview: { host: "127.0.0.1", port: 0 } });
});
test.afterAll(async () => server?.close());
test.beforeEach(async ({ page }) => {
  await page.goto(server.resolvedUrls!.local[0]);
  await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
});

function grooveReference(info: TestInfo, { flapAngleDegrees, grooveAngleDegrees } = groove, rejected = false) {
  const probe = oraclePath("ARES_ORCA_CUT_GROOVE_BIN", "Orca Dovetail cut probe", "tools/chain-probe/cut-groove.nix");
  test.skip(probe === null, "The Dovetail cut probe is required");
  mkdirSync(info.outputDir, { recursive: true });
  const request = info.outputPath("groove.json");
  const initialized = flapAngleDegrees === groove.flapAngleDegrees;
  const name =
    initialized && grooveAngleDegrees === 0 ? "default" : `flap-${flapAngleDegrees}-groove-${grooveAngleDegrees}`;
  writeFileSync(
    request,
    JSON.stringify({
      name,
      bed_z: center[2],
      inverse_zoom: 1 / 16,
      groove: { ...(initialized ? {} : { flaps_angle_degrees: flapAngleDegrees }), angle_degrees: grooveAngleDegrees },
    }),
  );
  const reference = nativeCut(probe!, fixture, name, info, request, true, rejected);
  expect(reference.receipt).toMatchObject({
    plane_center: center,
    ...(rejected ? {} : { object_count: 2, volume_count: 2 }),
    admission: { allowed: !rejected, flaps_fit: true, line_hits: [true, !rejected, true, !rejected] },
    groove: {
      depth: groove.depth,
      width: groove.width,
      flaps_angle_degrees: flapAngleDegrees,
      angle_degrees: grooveAngleDegrees,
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

async function references(page: Page, info: TestInfo, geometry = groove) {
  const { project, receipt } = grooveReference(info, geometry);
  const native = await expectFamilyArchive(page, project, undefined, []);
  const streams = [];
  for (const lane of lanes) {
    const readback = nativeReadback(project, lane, info.outputPath("native", lane, "readback"));
    const reopened = await expectFamilyArchive(page, readback, native.id, []);
    streams.push(
      roles.map((role, member) =>
        nativeMember(readback, lane, info.outputPath("native", lane, role), [reopened.identifyIds[1 - member]]),
      ),
    );
  }
  return { project, receipt, streams };
}

test("slices both members of a Native-authored Dovetail", async ({ page }, info) => {
  const { project, streams } = await references(page, info);
  await compareMembers(page, project, streams, info);
});

for (const [flapAngleDegrees, grooveAngleDegrees] of [
  [60, 0],
  [45, 0],
  [120, 0],
  [60, 6],
  [60, 9],
]) {
  const geometry = { ...groove, flapAngleDegrees, grooveAngleDegrees };
  test(`authors a centered Dovetail at ${flapAngleDegrees}° flap and ${grooveAngleDegrees}° groove`, async ({
    page,
  }, info) => {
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

const rejected = Object.entries(groove)
  .filter(([field]) => field !== "flapAngleDegrees" && field !== "grooveAngleDegrees")
  .map(([field, value]) => ({ field, value: value + 0.01, diagnostic: `${field} must be ${value}` }));
for (const value of [29.9999999, 120.0000001]) {
  rejected.push({ field: "flapAngleDegrees", value, diagnostic: "flapAngleDegrees must be in [30, 120]" });
}
for (const value of [-1e-46, 15.0000001]) {
  rejected.push({ field: "grooveAngleDegrees", value, diagnostic: "grooveAngleDegrees must be in [0, 15]" });
}
rejected.push({ field: "grooveAngleDegrees", value: 15, diagnostic: "groove lines must intersect the selected solid" });
for (const { field, value, diagnostic } of rejected) {
  test(`rejects Dovetail ${field} ${value} without editing the project`, async ({ page }, info) => {
    if (field === "grooveAngleDegrees" && value === 15) {
      grooveReference(info, { ...groove, grooveAngleDegrees: value }, true);
    }
    await load(page, fixture);
    const before = await scene(page);
    const beforeBytes = await save(page);
    const result = await call(page, "cut", 0, 0, plane, { groove: { ...groove, [field]: value } }).then(
      () => "accepted",
      String,
    );
    expect(await scene(page)).toEqual(before);
    const afterBytes = await save(page);
    expect(afterBytes.equals(beforeBytes)).toBe(true);
    writeFileSync(info.outputPath("before-rejected-cut.3mf"), beforeBytes);
    writeFileSync(info.outputPath("after-rejected-cut.3mf"), afterBytes);
    expect(result).toContain(diagnostic);
  });
}
