import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import type { CutDowel, CutPlug, CutSnap } from "@ares-slicer/wasm";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { firstDifferentLine, normalize } from "./orcaGcode";
import { expectFamilyScene, familyArchive, lanes, nativeMember, nativeReadback } from "./planarCutDowelArchive";
import { expectCutArchive, expectCutScene, exportedGeometry, type PublicScene } from "./planarCutOracle";
import { connectorAt, cutPlane, planeRequest, runCut, type CutRequest } from "./cutProbe";

const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
const tilt = [0, 12, 0] as const;
const planeCenter = [135.5, 136, 5] as const;

export type TiltedConnector =
  | { kind: "plug"; value: Omit<CutPlug, "shape"> & { shape: CutPlug["shape"] | "hexagon" | "triangle" } }
  | { kind: "snap"; value: CutSnap }
  | {
      kind: "dowel";
      value: CutDowel;
    };
type CutCase = {
  mode: string;
  order: readonly TiltedConnector[];
  rotationDegrees?: typeof tilt | readonly [0, 0, 0] | readonly [0, 0, 12];
};
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;
const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(([name, values]) => (window as unknown as { plater: Harness }).plater[name](...values), [
    method,
    args,
  ] as const) as Promise<T>;
const scene = (page: Page) => call<PublicScene>(page, "scene");
const save = (page: Page) => call<number[]>(page, "saveProject");

const types = { plug: ["Plug", "0"], dowel: ["Dowel", "1"], snap: ["Snap", "2"] } as const;
const plugShapes = { circle: "Circle", square: "Square", hexagon: "Hexagon", triangle: "Triangle" } as const;
const rolesFor = (order: CutCase["order"]) => [
  "upper",
  "lower",
  ...order.filter(({ kind }) => kind === "dowel").map((_, index) => `pin-${index + 1}`),
];
const except = <T>(items: readonly T[], member: number) => items.filter((_, index) => index !== member);

async function open(page: Page, url: string, path: string) {
  await page.goto(url);
  await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
  await call(page, "load", [...readFileSync(path)], basename(path));
}

async function saveUnchanged(page: Page, path: string, before: PublicScene) {
  const bytes = await save(page);
  expect(bytes.length).toBeGreaterThan(0);
  writeFileSync(path, Uint8Array.from(bytes));
  expect(await scene(page)).toEqual(before);
  return path;
}

function nativeProbe(info: TestInfo, { mode, order, rotationDegrees = tilt }: CutCase) {
  const probe = oraclePath(
    "ARES_ORCA_CUT_PLANE_BIN",
    "Orca tilted connector-list cut probe",
    "tools/chain-probe/cut-plane.nix",
  );
  test.skip(probe === null, "The tilted connector-list probe is required");
  const input = info.outputPath(`${mode}.json`);
  mkdirSync(info.outputDir, { recursive: true });
  const planeSpec = cutPlane(planeCenter[2], [rotationDegrees[0], rotationDegrees[1], rotationDegrees[2]] as [
    number,
    number,
    number,
  ]);
  const request: CutRequest = planeRequest({
    plane: planeSpec,
    connectors: order.map(({ kind, value }) =>
      connectorAt(planeSpec, {
        type: kind,
        style: kind === "plug" && value.style === "frustum" ? "frustum" : "prism",
        shape: (kind === "plug" ? plugShapes[value.shape] : kind === "dowel" ? "Square" : "Circle").toLowerCase() as
          "circle" | "square" | "hexagon" | "triangle",
        center: value.center as [number, number] | [number, number, number],
        radius: value.radius,
        height: kind === "dowel" ? value.depthPerSide : value.depth,
        radius_tolerance: value.radiusTolerance,
        height_tolerance: value.heightTolerance,
      }),
    ),
    slice: false,
  });
  void input;
  return runCut(probe!, fixture, request, info);
}

async function expectArchive(page: Page, path: string, { order }: CutCase, retainedId?: string) {
  const { kinds, records, build, instances } = await familyArchive(page, path);
  const dowels = order.filter(({ kind }) => kind === "dowel");
  const count = 2 + dowels.length;
  expect(kinds).toEqual([
    ["normal_part", ...order.map(() => "negative_part")],
    ["normal_part", ...order.map(({ kind }) => (kind === "dowel" ? "negative_part" : "normal_part"))],
    ...dowels.map(() => ["normal_part"]),
  ]);
  expect(records).toHaveLength(count);
  const id = records[0].identity.id;
  expect(id).toMatch(/^[1-9]\d*$/);
  if (retainedId !== undefined) expect(id).toBe(retainedId);
  // Orca and Ares can spell the same f32 Dowel tolerances differently in XML.
  const asStored = (connector: Record<string, string>) =>
    connector.type !== types.dowel[1]
      ? connector
      : {
          ...connector,
          r_tolerance: Math.fround(Number(connector.r_tolerance)),
          h_tolerance: Math.fround(Number(connector.h_tolerance)),
        };
  const binding = ({ kind, value }: TiltedConnector, ordinal: number) =>
    asStored({
      volume_id: String(ordinal),
      type: types[kind][1],
      r_tolerance: String(value.radiusTolerance),
      h_tolerance: String(value.heightTolerance),
    });
  const half = order.map((entry, index) => binding(entry, index + 1));
  expect(records.map((record) => ({ ...record, connectors: record.connectors.map(asStored) }))).toEqual(
    [half, half, ...dowels.map((entry) => [binding(entry, 0)])].map((connectors, index) => ({
      ordinal: String(index + 1),
      identity: { id, check_sum: String(count), connectors_cnt: String(order.length) },
      connectors,
    })),
  );
  expect(instances).toHaveLength(count);
  const identifyIds = build.map(
    (objectId) =>
      instances.find((instance) => instance.objectId === objectId && instance.instanceId === "0")!.identifyId!,
  );
  expect(identifyIds).toEqual(Array.from({ length: count }, () => expect.stringMatching(/^\d+$/)));
  expect(new Set(identifyIds).size).toBe(count);
  return { path, id, identifyIds };
}

async function nativeReference(page: Page, scenario: CutCase, info: TestInfo) {
  const { project, receipt } = nativeProbe(info, scenario);
  const roles = rolesFor(scenario.order);
  expect(receipt).toMatchObject({
    bed_z: planeCenter[2],
    plane_center: planeCenter,
    rotation_degrees: scenario.rotationDegrees ?? tilt,
    object_count: roles.length,
    volume_count: 2 * scenario.order.length + roles.length,
  });
  expect(receipt.reopened_objects).toHaveLength(roles.length);
  const archive = await expectArchive(page, project, scenario);
  expectCutArchive(await exportedGeometry(page, project), receipt.objects);
  const references = roles.map((role, member) =>
    lanes.map((lane) =>
      nativeMember(project, lane, info.outputPath("native-reference", lane, role), except(archive.identifyIds, member)),
    ),
  );
  for (const [member, streams] of references.entries()) {
    expect(firstDifferentLine(streams[0], streams[1]), `${roles[member]}: Native lanes agree`).toBeNull();
  }
  return { receipt, references, roles };
}

async function cutUnchangedOnError(page: Page, info: TestInfo, { order, rotationDegrees = tilt }: CutCase) {
  const [, tiltDegrees, yawDegrees] = rotationDegrees;
  const angle = ((tiltDegrees || yawDegrees) * Math.PI) / 180;
  const [sin, cos] = [Math.sin(angle), Math.cos(angle)];
  const rotation = yawDegrees ? [cos, sin, 0, -sin, cos, 0, 0, 0, 1] : [cos, 0, -sin, 0, 1, 0, sin, 0, cos];
  const plane = { center: planeCenter, rotation };
  const connectors = order.map(({ kind, value }) => {
    const [x, y] = value.center;
    const z = tiltDegrees ? planeCenter[2] - (x - planeCenter[0]) * Math.tan(angle) : planeCenter[2];
    return { kind, value: { ...value, center: [x, y, z] } };
  });
  writeFileSync(info.outputPath("ares-cut-request.json"), JSON.stringify({ plane, connectors }));
  const before = await scene(page);
  const bytes = await save(page);
  expect(bytes.length).toBeGreaterThan(0);
  try {
    await call(page, "cut", 0, 0, plane, { connectors });
  } catch (error) {
    await test.step("verify that the rejected cut left the project unchanged", async () => {
      expect(await scene(page)).toEqual(before);
      const after = await save(page);
      writeFileSync(info.outputPath("before-rejected-cut.3mf"), Uint8Array.from(bytes));
      writeFileSync(info.outputPath("after-rejected-cut.3mf"), Uint8Array.from(after));
      expect(Buffer.from(after).equals(Buffer.from(bytes)), "Save Project bytes after rejection").toBe(true);
      expect(await scene(page)).toEqual(before);
    });
    throw error;
  }
}

export async function expectTiltedCutFamily(page: Page, url: string, info: TestInfo, scenario: CutCase) {
  const { receipt, references, roles } = await nativeReference(page, scenario, info);
  await open(page, url, fixture);
  await test.step("cut through PlaterSession.cut", () => cutUnchangedOnError(page, info, scenario));
  const live = await scene(page);
  expectCutScene(live, receipt.objects);
  const savedPath = await saveUnchanged(page, info.outputPath("cut-saved.3mf"), live);
  const saved = await expectArchive(page, savedPath, scenario);
  expectCutArchive(await exportedGeometry(page, saved.path), receipt.objects);

  await open(page, url, saved.path);
  const reopened = await scene(page);
  expectFamilyScene(reopened, receipt.reopened_objects!);
  for (const lane of lanes) {
    const readback = nativeReadback(saved.path, lane, info.outputPath("archive-readback", lane));
    await expectArchive(page, readback, scenario, saved.id);
  }
  const resavedPath = await saveUnchanged(page, info.outputPath("resaved.3mf"), reopened);
  const resaved = await expectArchive(page, resavedPath, scenario, saved.id);
  expectCutArchive(await exportedGeometry(page, resaved.path), receipt.reopened_objects!);
  for (const [member, role] of roles.entries()) {
    await open(page, url, resaved.path);
    expectFamilyScene(await scene(page), receipt.reopened_objects!);
    for (let index = roles.length - 1; index >= 0; index--) {
      if (index !== member) await call(page, "deleteObject", index);
    }
    expectFamilyScene(await scene(page), [receipt.reopened_objects![member]]);
    const gcode = await call<string>(page, "slice", 1);
    writeFileSync(info.outputPath(`${role}.gcode`), gcode);
    const actual = normalize(gcode, "Ares");
    const comparisons = lanes.map((lane, index) => ({
      lane,
      nativeFirstDiff: firstDifferentLine(
        references[member][index],
        nativeMember(
          resaved.path,
          lane,
          info.outputPath("archive-sliced", lane, role),
          except(resaved.identifyIds, member),
        ),
      ),
      aresFirstDiff: firstDifferentLine(references[member][index], actual),
    }));
    writeFileSync(info.outputPath(`${role}-comparison.json`), JSON.stringify(comparisons));
    expect(comparisons).toEqual(lanes.map((lane) => ({ lane, nativeFirstDiff: null, aresFirstDiff: null })));
  }
}
