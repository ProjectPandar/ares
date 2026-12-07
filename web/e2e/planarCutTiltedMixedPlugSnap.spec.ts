import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { CutPlug, CutSnap } from "@ares-slicer/wasm";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { firstDifferentLine, normalize } from "./orcaGcode";
import { expectFamilyScene, familyArchive, lanes, nativeMember, nativeReadback } from "./planarCutDowelArchive";
import { expectCutArchive, expectCutScene, exportedGeometry, nativeCut, type PublicScene } from "./planarCutOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
const bedZ = 5;
const degrees = 12;
const angle = (degrees * Math.PI) / 180;
const [sin, cos] = [Math.sin(angle), Math.cos(angle)];
const plane = {
  center: [135.5, 136, bedZ],
  rotation: [cos, 0, -sin, 0, 1, 0, sin, 0, cos],
};
const plug: CutPlug = {
  center: [136.75, 135],
  shape: "circle",
  style: "prism",
  radius: 1.5,
  depth: 1.5,
  radiusTolerance: 0.25,
  heightTolerance: 0.5,
};
const snap: CutSnap = {
  center: [133.75, 138],
  radius: 1.5,
  depth: 1.5,
  radiusTolerance: 0.125,
  heightTolerance: 0.375,
};
type Connector = { kind: "plug"; value: CutPlug } | { kind: "snap"; value: CutSnap };
const plugEntry = { kind: "plug", value: plug } satisfies Connector;
const snapEntry = { kind: "snap", value: snap } satisfies Connector;
const cases = [
  {
    name: "Plug then Snap",
    mode: "tilted-plug-then-snap",
    order: [plugEntry, snapEntry],
  },
  {
    name: "Snap then Plug",
    mode: "tilted-snap-then-plug",
    order: [snapEntry, plugEntry],
  },
] satisfies { name: string; mode: string; order: Connector[] }[];
const roles = ["upper", "lower"] as const;
type CutCase = (typeof cases)[number];
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;
const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(([name, values]) => (window as unknown as { plater: Harness }).plater[name](...values), [
    method,
    args,
  ] as const) as Promise<T>;
const onPlane = ([x, y]: readonly [number, number]): [number, number, number] => [
  x,
  y,
  bedZ - (x - plane.center[0]) * Math.tan(angle),
];

let server: PreviewServer;
test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "planar-cut-tilted-mixed-plug-snap");
  const options = {
    root,
    logLevel: "warn" as const,
    build: {
      outDir,
      emptyOutDir: true,
      target: "es2022",
      chunkSizeWarningLimit: 16_000,
    },
  };
  await build(options);
  server = await preview({
    ...options,
    preview: { host: "127.0.0.1", port: 0 },
  });
});
test.afterAll(async () => server?.close());

async function open(page: Page, path: string) {
  await page.goto(server.resolvedUrls!.local[0]);
  await expect(page.getByTestId("ready")).toHaveText("ready", {
    timeout: 60_000,
  });
  await call(page, "load", [...readFileSync(path)], path.split("/").at(-1)!);
}

async function saveUnchanged(page: Page, path: string, scene: PublicScene) {
  const bytes = await call<number[]>(page, "saveProject");
  expect(bytes.length).toBeGreaterThan(0);
  writeFileSync(path, Uint8Array.from(bytes));
  expect(await call<PublicScene>(page, "scene")).toEqual(scene);
  return path;
}

function nativeInput(info: TestInfo, mode: string, connectors: readonly Connector[]) {
  const input = info.outputPath(`${mode}.json`);
  mkdirSync(dirname(input), { recursive: true });
  writeFileSync(
    input,
    JSON.stringify({
      name: mode,
      bed_z: bedZ,
      rotation_degrees: [0, degrees, 0],
      connectors: connectors.map(({ kind, value }) => ({
        type: kind === "plug" ? "Plug" : "Snap",
        style: "Prism",
        shape: "Circle",
        center: value.center,
        radius: value.radius,
        height: value.depth,
        radius_tolerance: value.radiusTolerance,
        height_tolerance: value.heightTolerance,
      })),
    }),
  );
  return input;
}

function nativeProbe(info: TestInfo, scenario: CutCase) {
  const probe = oraclePath(
    "ARES_ORCA_CUT_TILTED_DOWEL_BIN",
    "Orca tilted mixed Plug and Snap cut probe",
    "pinned Cut::perform_with_plane",
  );
  test.skip(probe === null, "The tilted connector-list probe is required");
  return nativeCut(probe!, fixture, scenario.mode, info, nativeInput(info, scenario.mode, scenario.order));
}

async function expectArchive(page: Page, path: string, scenario: CutCase, retainedId?: string) {
  const { kinds, records, build: buildIds, instances } = await familyArchive(page, path);
  expect(kinds).toEqual([
    ["normal_part", "negative_part", "negative_part"],
    ["normal_part", "normal_part", "normal_part"],
  ]);
  expect(records).toHaveLength(2);
  const id = records[0].identity.id;
  expect(id).toMatch(/^[1-9]\d*$/);
  if (retainedId !== undefined) expect(id).toBe(retainedId);
  expect(records).toEqual(
    ["1", "2"].map((ordinal) => ({
      ordinal,
      identity: { id, check_sum: "2", connectors_cnt: "2" },
      connectors: scenario.order.map(({ kind, value }, index) => ({
        volume_id: String(index + 1),
        type: kind === "plug" ? "0" : "2",
        r_tolerance: String(value.radiusTolerance),
        h_tolerance: String(value.heightTolerance),
      })),
    })),
  );
  expect(instances).toHaveLength(2);
  const identifyIds = buildIds.map(
    (objectId) =>
      instances.find((instance) => instance.objectId === objectId && instance.instanceId === "0")!.identifyId!,
  );
  expect(identifyIds).toEqual([expect.stringMatching(/^\d+$/), expect.stringMatching(/^\d+$/)]);
  expect(new Set(identifyIds).size).toBe(2);
  return { path, id, identifyIds };
}

async function nativeReference(page: Page, scenario: CutCase, info: TestInfo) {
  const { project, receipt } = nativeProbe(info, scenario);
  expect(receipt).toMatchObject({
    schema: 10,
    bed_z: bedZ,
    plane_center: plane.center,
    rotation_degrees: [0, degrees, 0],
    object_count: 2,
    volume_count: 6,
  });
  const archive = await expectArchive(page, project, scenario);
  expectCutArchive(await exportedGeometry(page, project), receipt.objects);
  const references = roles.map((role, member) =>
    lanes.map((lane) =>
      nativeMember(project, lane, info.outputPath("native-reference", lane, role), [archive.identifyIds[1 - member]]),
    ),
  );
  for (const streams of references) expect(firstDifferentLine(streams[0], streams[1])).toBeNull();
  return { project, receipt, archive, references };
}

type NativeReference = Awaited<ReturnType<typeof nativeReference>>;
async function reopenResaveAndSlice(
  page: Page,
  scenario: CutCase,
  info: TestInfo,
  source: Awaited<ReturnType<typeof expectArchive>>,
  reference: NativeReference,
) {
  await open(page, source.path);
  const reopened = await call<PublicScene>(page, "scene");
  expectFamilyScene(reopened, reference.receipt.reopened_objects!);
  for (const lane of lanes) {
    const readback = nativeReadback(source.path, lane, info.outputPath("archive-readback", lane));
    await expectArchive(page, readback, scenario, source.id);
  }
  const resavedPath = await saveUnchanged(page, info.outputPath("resaved.3mf"), reopened);
  const resaved = await expectArchive(page, resavedPath, scenario, source.id);
  expectCutArchive(await exportedGeometry(page, resaved.path), reference.receipt.reopened_objects!);
  for (const [member, role] of roles.entries()) {
    await open(page, resaved.path);
    await call(page, "deleteObject", 1 - member);
    expectFamilyScene(await call<PublicScene>(page, "scene"), [reference.receipt.reopened_objects![member]]);
    const gcode = await call<string>(page, "slice", 1);
    writeFileSync(info.outputPath(`${role}.gcode`), gcode);
    const actual = normalize(gcode, "Ares");
    const comparisons = lanes.map((lane, index) => ({
      lane,
      nativeFirstDiff: firstDifferentLine(
        reference.references[member][index],
        nativeMember(resaved.path, lane, info.outputPath("archive-sliced", lane, role), [
          resaved.identifyIds[1 - member],
        ]),
      ),
      aresFirstDiff: firstDifferentLine(reference.references[member][index], actual),
    }));
    expect(comparisons).toEqual(
      lanes.map((lane) => ({
        lane,
        nativeFirstDiff: null,
        aresFirstDiff: null,
      })),
    );
  }
}

for (const scenario of cases) {
  test(`Tilted ${scenario.name} list matches Native through reopen and slicing`, async ({ page }, info) => {
    const reference = await nativeReference(page, scenario, info);
    await open(page, fixture);
    await call(page, "cut", 0, 0, plane, {
      connectors: scenario.order.map(({ kind, value }) => ({
        kind,
        value: { ...value, center: onPlane(value.center) },
      })),
    });
    const live = await call<PublicScene>(page, "scene");
    expectCutScene(live, reference.receipt.objects);
    const savedPath = await saveUnchanged(page, info.outputPath("cut-saved.3mf"), live);
    const saved = await expectArchive(page, savedPath, scenario);
    expectCutArchive(await exportedGeometry(page, saved.path), reference.receipt.objects);
    await reopenResaveAndSlice(page, scenario, info, saved, reference);
  });
}

test("Tilted two-Snap list rejects without changing the scene", async ({ page }) => {
  await open(page, fixture);
  const before = await call<PublicScene>(page, "scene");
  const first = { ...snap, center: onPlane(snap.center) };
  const second = { ...snap, center: onPlane([137.25, 137.75]) };
  await expect(
    call(page, "cut", 0, 0, plane, {
      connectors: [
        { kind: "snap", value: first },
        { kind: "snap", value: second },
      ],
    }),
  ).rejects.toThrow(/only connector/i);
  expect(await call<PublicScene>(page, "scene")).toEqual(before);
});
