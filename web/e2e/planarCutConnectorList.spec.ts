import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { CutDowel, CutPlug, CutSnap } from "@ares-slicer/wasm";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { firstDifferentLine, normalize } from "./orcaGcode";
import { expectFamilyScene, familyArchive, lanes, nativeMember, nativeReadback } from "./planarCutDowelArchive";
import {
  expectCutArchive,
  expectSceneGeometry,
  exportedGeometry,
  nativeCut,
  type PublicScene,
} from "./planarCutOracle";
import { orcaPlateReference } from "./platerOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
const bedZ = 5;
const values = {
  plug: {
    center: [136.75, 135],
    radius: 1.5,
    depth: 1.5,
    style: "prism",
    shape: "circle",
    radiusTolerance: 0.25,
    heightTolerance: 0.5,
  } satisfies CutPlug,
  dowel: {
    center: [133.5, 134],
    radius: 1,
    depthPerSide: 1,
    radiusTolerance: 0.125,
    heightTolerance: 0.25,
  } satisfies CutDowel,
  snap: {
    center: [133.75, 138],
    radius: 1.5,
    depth: 1.5,
    radiusTolerance: 0.125,
    heightTolerance: 0.375,
  } satisfies CutSnap,
};
const cases = [
  { mode: "plug-dowel-snap", order: ["plug", "dowel", "snap"] },
  { mode: "dowel-snap-plug", order: ["dowel", "snap", "plug"] },
] as const;
const roles = ["upper", "lower", "pin"] as const;
type CutCase = (typeof cases)[number];
type Kind = keyof typeof values;
type Lane = (typeof lanes)[number];
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;
const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(([name, payload]) => (window as unknown as { plater: Harness }).plater[name](...payload), [
    method,
    args,
  ] as const) as Promise<T>;

let server: PreviewServer;
test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "planar-cut-connector-list-page");
  const options = { root, logLevel: "warn" as const, build: { outDir, emptyOutDir: true, target: "es2022" } };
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
}

function inputFor(info: TestInfo, { mode, order }: CutCase) {
  const input = info.outputPath("connector-list.json");
  mkdirSync(dirname(input), { recursive: true });
  const types = { plug: "Plug", dowel: "Dowel", snap: "Snap" };
  const connectors = order.map((kind) => {
    const value = values[kind];
    return {
      type: types[kind],
      style: "Prism",
      shape: kind === "dowel" ? "Square" : "Circle",
      center: value.center,
      radius: value.radius,
      height: "depthPerSide" in value ? value.depthPerSide : value.depth,
      radius_tolerance: value.radiusTolerance,
      height_tolerance: value.heightTolerance,
    };
  });
  writeFileSync(input, JSON.stringify({ name: mode, bed_z: bedZ, connectors }));
  return input;
}

async function expectArchive(page: Page, path: string, { order }: CutCase, retainedId?: string) {
  const { kinds, records, build: buildIds, instances } = await familyArchive(page, path);
  expect(kinds).toEqual([
    ["normal_part", "negative_part", "negative_part", "negative_part"],
    ["normal_part", ...order.map((kind) => (kind === "dowel" ? "negative_part" : "normal_part"))],
    ["normal_part"],
  ]);
  expect(records).toHaveLength(3);
  const id = records[0].identity.id;
  expect(id).toMatch(/^[1-9]\d*$/);
  if (retainedId !== undefined) expect(id).toBe(retainedId);
  const type = { plug: "0", dowel: "1", snap: "2" };
  const binding = (kind: Kind, ordinal: number) => ({
    volume_id: String(ordinal),
    type: type[kind],
    r_tolerance: String(values[kind].radiusTolerance),
    h_tolerance: String(values[kind].heightTolerance),
  });
  const halves = order.map((kind, index) => binding(kind, index + 1));
  expect(records).toEqual(
    [halves, halves, [binding("dowel", 0)]].map((connectors, index) => ({
      ordinal: String(index + 1),
      identity: { id, check_sum: "3", connectors_cnt: "3" },
      connectors,
    })),
  );
  expect(instances).toHaveLength(3);
  expect(new Set(buildIds).size).toBe(3);
  const identifyIds = buildIds.map(
    (objectId) =>
      instances.find((instance) => instance.objectId === objectId && instance.instanceId === "0")!.identifyId!,
  );
  expect(identifyIds).toEqual(roles.map(() => expect.stringMatching(/^\d+$/)));
  expect(new Set(identifyIds).size).toBe(3);
  return { path, id, identifyIds };
}

const otherMembers = (ids: readonly string[], member: number) => ids.filter((_, index) => index !== member);

async function oracle(page: Page, scenario: CutCase, lane: Lane, info: TestInfo) {
  const probe = oraclePath(
    "ARES_ORCA_CUT_CONNECTOR_LIST_BIN",
    "Orca ordered connector-list cut probe",
    "pinned Cut::perform_with_plane",
  );
  test.skip(probe === null, "The ordered connector-list probe is required");
  test.skip(orcaPlateReference(lane) === null, `The ${lane} Orca reference is required`);
  const { project, receipt } = nativeCut(probe!, fixture, scenario.mode, info, inputFor(info, scenario));
  expect(receipt).toMatchObject({ schema: 10, bed_z: bedZ, object_count: 3, volume_count: 9 });
  const reopened = receipt.reopened_objects!;
  expect(reopened).toHaveLength(3);
  const archive = await expectArchive(page, project, scenario);
  expectCutArchive(await exportedGeometry(page, project), receipt.objects);
  const references = roles.map((role, member) =>
    nativeMember(
      project,
      lane,
      info.outputPath("native-reference", lane, role),
      otherMembers(archive.identifyIds, member),
    ),
  );
  return { archive, receipt, reopened, references };
}

type Archive = Awaited<ReturnType<typeof expectArchive>>;
type NativeCase = Awaited<ReturnType<typeof oracle>>;
async function reopenResaveAndSlice(
  page: Page,
  scenario: CutCase,
  info: TestInfo,
  [lane, source, native]: [Lane, Archive, NativeCase],
) {
  await open(page, source.path);
  const scene = await call<PublicScene>(page, "scene");
  expectFamilyScene(scene, native.reopened);
  const readback = nativeReadback(source.path, lane, info.outputPath("archive-readback", lane));
  await expectArchive(page, readback, scenario, source.id);
  expectSceneGeometry(scene, await exportedGeometry(page, readback));

  const path = info.outputPath("resaved.3mf");
  await saveUnchanged(page, path, scene);
  const resaved = await expectArchive(page, path, scenario, source.id);
  expectSceneGeometry(scene, await exportedGeometry(page, path));

  for (const [member, role] of roles.entries()) {
    await test.step(`reopen the resave and slice only the ${role}`, async () => {
      await open(page, path);
      expectFamilyScene(await call<PublicScene>(page, "scene"), native.reopened);
      for (const other of [2, 1, 0]) if (other !== member) await call(page, "deleteObject", other);
      expectFamilyScene(await call<PublicScene>(page, "scene"), [native.reopened[member]]);
      const gcode = await call<string>(page, "slice", 1);
      writeFileSync(info.outputPath(`${role}.gcode`), gcode);
      const reference = nativeMember(
        path,
        lane,
        info.outputPath("archive-sliced", lane, role),
        otherMembers(resaved.identifyIds, member),
      );
      const comparison = {
        nativeFirstDiff: firstDifferentLine(native.references[member], reference),
        aresFirstDiff: firstDifferentLine(reference, normalize(gcode, "Ares")),
      };
      writeFileSync(info.outputPath(`${role}-comparison.json`), JSON.stringify(comparison));
      expect(comparison, `${lane} ordered ${role} G-code`).toEqual({ nativeFirstDiff: null, aresFirstDiff: null });
    });
  }
}

for (const scenario of cases) {
  for (const lane of lanes) {
    test(`Planar Cut keeps ${scenario.mode} order through slicing the reopened halves and pin like ${lane} Orca`, async ({
      page,
    }, info) => {
      const native = await oracle(page, scenario, lane, info);
      await open(page, fixture);
      const connectors = scenario.order.map((kind) => ({ kind, value: values[kind] }));
      await test.step("cut through PlaterSession.cut", () => call(page, "cut", 0, 0, bedZ, { connectors }));
      const scene = await call<PublicScene>(page, "scene");
      expectFamilyScene(scene, native.receipt.objects);
      const path = info.outputPath("cut-saved.3mf");
      await saveUnchanged(page, path, scene);
      const saved = await expectArchive(page, path, scenario);
      expectCutArchive(await exportedGeometry(page, path), native.receipt.objects);
      await reopenResaveAndSlice(page, scenario, info, [lane, saved, native]);
    });

    test(`Save Project preserves and slices the ${scenario.mode} family authored by ${lane} Orca`, async ({
      page,
    }, info) => {
      const native = await oracle(page, scenario, lane, info);
      await reopenResaveAndSlice(page, scenario, info, [lane, native.archive, native]);
    });
  }
}

const mixed = cases[0].order.map((kind) => ({ kind, value: values[kind] }));
const rejections = [
  {
    label: "a mixed Dowel entry with a missing depth",
    options: {
      connectors: [mixed[0], { kind: "dowel", value: { ...values.dowel, depthPerSide: undefined } }, mixed[2]],
    },
    diagnostic: /missing field.*depthPerSide/i,
  },
  {
    label: "a mixed Dowel entry with a nonpositive radius",
    options: { connectors: [mixed[0], { kind: "dowel", value: { ...values.dowel, radius: 0 } }, mixed[2]] },
    diagnostic: /dowel.*positive radius/i,
  },
  {
    label: "a mixed connector list combined with the dedicated Dowel option",
    options: { connectors: mixed, dowel: values.dowel },
    diagnostic: /mutually exclusive/i,
  },
  {
    label: "a mixed connector list combined with KeepAsParts",
    options: { connectors: mixed, keepAsParts: true },
    diagnostic: /mutually exclusive/i,
  },
];
for (const { label, options, diagnostic } of rejections) {
  test(`Planar Cut rejects ${label} without changing the scene`, async ({ page }) => {
    await open(page, fixture);
    const before = await call<PublicScene>(page, "scene");
    const error = await call(page, "cut", 0, 0, bedZ, options).then(
      () => null,
      (failure: unknown) => failure,
    );
    expect(await call<PublicScene>(page, "scene")).toEqual(before);
    expect(String(error)).toMatch(diagnostic);
  });
}
