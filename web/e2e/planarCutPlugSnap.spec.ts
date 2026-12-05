import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type { CutPlug, CutSnap } from "@ares-slicer/wasm";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { normalize } from "./orcaGcode";
import { expectFamilyScene, familyArchive, lanes, nativeMember, nativeReadback } from "./planarCutDowelArchive";
import {
  expectCutArchive,
  exportedGeometry,
  indexedMeshSha1,
  meshSha1,
  nativeCut,
  type PublicScene,
} from "./planarCutOracle";
import { orcaPlateReference } from "./platerOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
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
const plugEntry = { kind: "plug", value: plug } as const;
const snapEntry = { kind: "snap", value: snap } as const;
const connectors = [plugEntry, snapEntry];
const cases = [
  { name: "a single Plug", mode: "single-plug", order: [plugEntry], options: { plug } },
  { name: "a single Snap", mode: "single-snap", order: [snapEntry], options: { snap } },
  { name: "a Plug followed by a Snap", mode: "plug-then-snap", order: connectors, options: { connectors } },
  {
    name: "a Snap followed by a Plug",
    mode: "snap-then-plug",
    order: [snapEntry, plugEntry],
    options: { connectors: [snapEntry, plugEntry] },
  },
];
const roles = ["upper", "lower"] as const;
type CutCase = (typeof cases)[number];
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;
const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(([name, values]) => (window as unknown as { plater: Harness }).plater[name](...values), [
    method,
    args,
  ] as const) as Promise<T>;

let server: PreviewServer;
test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "planar-cut-plug-snap-page");
  const options = {
    root,
    logLevel: "warn" as const,
    build: { outDir, emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 16_000 },
  };
  await build(options);
  server = await preview({ ...options, preview: { host: "127.0.0.1", port: 0 } });
});
test.afterAll(async () => server?.close());

async function open(page: Page, path: string) {
  await page.goto(server.resolvedUrls!.local[0]);
  await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
  await call(page, "load", [...readFileSync(path)], path.split("/").at(-1)!);
}

async function saveUnchanged(page: Page, path: string, scene: PublicScene) {
  const bytes = await call<number[]>(page, "saveProject");
  expect(bytes.length).toBeGreaterThan(0);
  writeFileSync(path, Uint8Array.from(bytes));
  expect(await call<PublicScene>(page, "scene")).toEqual(scene);
  return path;
}

async function expectArchive(page: Page, path: string, { order }: CutCase, retainedId?: string) {
  const { kinds, records, build: buildIds, instances } = await familyArchive(page, path);
  expect(kinds).toEqual([
    ["normal_part", ...order.map(() => "negative_part")],
    ["normal_part", ...order.map(() => "normal_part")],
  ]);
  expect(records).toHaveLength(2);
  const id = records[0].identity.id;
  expect(id).toMatch(/^[1-9]\d*$/);
  if (retainedId !== undefined) expect(id).toBe(retainedId);
  expect(records).toEqual(
    ["1", "2"].map((ordinal) => ({
      ordinal,
      identity: { id, check_sum: "2", connectors_cnt: String(order.length) },
      connectors: order.map(({ kind, value }, index) => ({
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

type ArchiveGeometry = Awaited<ReturnType<typeof exportedGeometry>>;
function expectSceneGeometry(scene: PublicScene, geometry: ArchiveGeometry) {
  const close = (values: number[]) => values.map((value) => expect.closeTo(value, 6));
  expect(scene.objects).toHaveLength(geometry.length);
  for (const [index, { instances, volumes }] of scene.objects.entries()) {
    const reference = geometry[index];
    expect(instances[0].matrix).toEqual(close(reference.buildMatrix));
    expect(volumes).toHaveLength(reference.volumes.length);
    for (const [part, volume] of volumes.entries()) {
      const { positions, indices, matrix } = reference.volumes[part];
      expect(volume.matrix).toEqual(close(matrix));
      expect(meshSha1(scene, volume)).toBe(indexedMeshSha1(positions, indices));
    }
  }
}

function firstDifferentLine(a: string, b: string) {
  const left = a.split("\n");
  const right = b.split("\n");
  for (let index = 0; index < Math.max(left.length, right.length); index++) {
    if (left[index] !== right[index]) return index + 1;
  }
  return null;
}

async function oracle(page: Page, scenario: CutCase, info: TestInfo) {
  const probe = oraclePath(
    "ARES_ORCA_CUT_PLUG_SNAP_BIN",
    "Orca Plug and Snap cut probe",
    "pinned Cut::perform_with_plane",
  );
  test.skip(probe === null, "The Plug and Snap cut probe is required");
  test.skip(
    lanes.some((lane) => orcaPlateReference(lane) === null),
    "Both OrcaSlicer references are required",
  );
  const { project, receipt } = nativeCut(probe!, fixture, scenario.mode, info);
  expect(receipt).toMatchObject({
    schema: 10,
    bed_z: 5,
    object_count: 2,
    volume_count: 2 * (1 + scenario.order.length),
  });
  const reopened = receipt.reopened_objects!;
  expect(reopened).toHaveLength(2);
  const archive = await expectArchive(page, project, scenario);
  expectCutArchive(await exportedGeometry(page, project), receipt.objects);
  const references = roles.map((role, member) => {
    const streams = lanes.map((lane) =>
      nativeMember(project, lane, info.outputPath("native-reference", lane, role), [archive.identifyIds[1 - member]]),
    );
    expect(firstDifferentLine(streams[0], streams[1]), `${role}: Native lanes agree`).toBeNull();
    return streams;
  });
  return { archive, receipt, reopened, references };
}

type Archive = Awaited<ReturnType<typeof expectArchive>>;
type NativeCase = Awaited<ReturnType<typeof oracle>>;
async function reopenResaveAndSlice(
  page: Page,
  scenario: CutCase,
  info: TestInfo,
  [source, native]: [Archive, NativeCase],
) {
  await open(page, source.path);
  const reopened = await call<PublicScene>(page, "scene");
  expectFamilyScene(reopened, native.reopened);
  for (const lane of lanes) {
    const readback = nativeReadback(source.path, lane, info.outputPath("archive-readback", lane));
    await expectArchive(page, readback, scenario, source.id);
    expectSceneGeometry(reopened, await exportedGeometry(page, readback));
  }
  const path = await test.step("resave the reopened family through PlaterSession.saveProject", () =>
    saveUnchanged(page, info.outputPath("resaved.3mf"), reopened));
  const resaved = await expectArchive(page, path, scenario, source.id);
  expectSceneGeometry(reopened, await exportedGeometry(page, resaved.path));

  for (const [member, role] of roles.entries()) {
    await test.step(`reopen the resave and slice only the ${role} on plate 1`, async () => {
      await open(page, resaved.path);
      expectFamilyScene(await call<PublicScene>(page, "scene"), native.reopened);
      await call(page, "deleteObject", 1 - member);
      expectFamilyScene(await call<PublicScene>(page, "scene"), [native.reopened[member]]);
      const gcode = await call<string>(page, "slice", 1);
      writeFileSync(info.outputPath(`${role}.gcode`), gcode);
      const actual = normalize(gcode, "Ares");
      const comparisons = lanes.map((lane, index) => {
        const reference = nativeMember(resaved.path, lane, info.outputPath("archive-sliced", lane, role), [
          resaved.identifyIds[1 - member],
        ]);
        return {
          lane,
          nativeFirstDiff: firstDifferentLine(native.references[member][index], reference),
          aresFirstDiff: firstDifferentLine(reference, actual),
        };
      });
      writeFileSync(info.outputPath(`${role}-comparison.json`), JSON.stringify(comparisons));
      expect(comparisons).toEqual(lanes.map((lane) => ({ lane, nativeFirstDiff: null, aresFirstDiff: null })));
    });
  }
}

for (const scenario of cases) {
  test(`Planar Cut with ${scenario.name} keeps the requested order and slices both reopened halves like Orca`, async ({
    page,
  }, info) => {
    const native = await oracle(page, scenario, info);
    await open(page, fixture);
    await test.step("cut through PlaterSession.cut", () => call(page, "cut", 0, 0, 5, scenario.options));
    const scene = await call<PublicScene>(page, "scene");
    expectFamilyScene(scene, native.receipt.objects);
    const path = await saveUnchanged(page, info.outputPath("cut-saved.3mf"), scene);
    const saved = await expectArchive(page, path, scenario);
    expectCutArchive(await exportedGeometry(page, saved.path), native.receipt.objects);
    await reopenResaveAndSlice(page, scenario, info, [saved, native]);
  });

  test(`Save Project preserves the archived family with ${scenario.name} authored by Orca`, async ({ page }, info) => {
    const native = await oracle(page, scenario, info);
    await reopenResaveAndSlice(page, scenario, info, [native.archive, native]);
  });
}

const dowel = {
  center: plug.center,
  radius: plug.radius,
  depthPerSide: plug.depth,
  radiusTolerance: plug.radiusTolerance,
  heightTolerance: plug.heightTolerance,
};
const conflicts = {
  plug: { plug },
  plugs: { plugs: [plug] },
  snap: { snap },
  snaps: { snaps: [snap, snap] },
  dowel: { dowel },
  dowels: { dowels: [dowel, dowel] },
  keepAsParts: { keepAsParts: true },
  keepUpper: { keepUpper: true },
  keepLower: { keepLower: true },
  placement: { placement: { upper: "placeOnCut" } },
};
const mixedRequired = /at least one plug and (?:at least )?one snap/i;
const exclusive = /mutually exclusive/i;
const rejections: {
  name: string;
  options: unknown;
  diagnostic: RegExp;
  plane?: number | { center: number[]; rotation: number[] };
}[] = [
  { name: "an empty connector list", options: { connectors: [] }, diagnostic: mixedRequired },
  {
    name: "a mixed-list request that contains only a Plug",
    options: { connectors: [plugEntry] },
    diagnostic: mixedRequired,
  },
  {
    name: "a mixed-list request that contains only a Snap",
    options: { connectors: [snapEntry] },
    diagnostic: mixedRequired,
  },
  ...Object.entries(conflicts).map(([key, other]) => ({
    name: `mixed connectors combined with ${key}`,
    options: { connectors, ...other },
    diagnostic: exclusive,
  })),
  {
    name: "mixed connectors on an oriented plane",
    options: { connectors },
    diagnostic: exclusive,
    plane: { center: [135.5, 136, 5], rotation: [1, 0, 0, 0, 1, 0, 0, 0, 1] },
  },
  {
    name: "a mixed connector list with a zero Snap radius",
    options: { connectors: [plugEntry, { ...snapEntry, value: { ...snap, radius: 0 } }] },
    diagnostic: /positive radius and depth/i,
  },
];
for (const { name, options, diagnostic, plane = 5 } of rejections) {
  test(`Planar Cut rejects ${name} without changing the scene`, async ({ page }) => {
    await open(page, fixture);
    const before = await call<PublicScene>(page, "scene");
    const error: unknown = await call(page, "cut", 0, 0, plane, options).then(
      () => null,
      (failure: unknown) => failure,
    );
    expect(await call<PublicScene>(page, "scene")).toEqual(before);
    expect(String(error)).toMatch(diagnostic);
  });
}
