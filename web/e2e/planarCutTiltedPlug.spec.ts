import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { CutDowel, CutPlug, CutSnap } from "@ares-slicer/wasm";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { firstDifferentLine, normalize } from "./orcaGcode";
import { expectFamilyScene, lanes, nativeMember, nativeReadback } from "./planarCutDowelArchive";
import { expectCutArchive, exportedGeometry, placedBounds, type PublicScene, volumePositions } from "./planarCutOracle";
import { connectorAt, cutPlane, planeRequest, runCut, type CutRequest } from "./cutProbe";
import { expectPlugArchive } from "./planarCutPlugArchive";
import { expectTiltedCutFamily } from "./planarCutTiltedFamily";
import { orcaPlateReference } from "./platerOracle";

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
const plug = {
  center: [136.75, 135],
  style: "prism",
  shape: "circle",
  radius: 1.5,
  depth: 1.5,
  radiusTolerance: 0.25,
  heightTolerance: 0.5,
} satisfies CutPlug;
const onPlane = [...plug.center, bedZ - (plug.center[0] - plane.center[0]) * Math.tan(angle)];
const roles = ["upper", "lower"] as const;
type Lane = (typeof lanes)[number];
type CutReceipt = ReturnType<typeof runCut>["receipt"];
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;
const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(([name, values]) => (window as unknown as { plater: Harness }).plater[name](...values), [
    method,
    args,
  ] as const) as Promise<T>;

let server: PreviewServer;
test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "planar-cut-tilted-plug-page");
  const options = {
    root,
    logLevel: "warn" as const,
    build: { outDir, emptyOutDir: true, target: "es2022" },
  };
  await build(options);
  server = await preview({
    ...options,
    preview: { host: "127.0.0.1", port: 0 },
  });
});
test.afterAll(async () => server?.close());
test.beforeEach(async ({ page }) => {
  await page.goto(server.resolvedUrls!.local[0]);
  await expect(page.getByTestId("ready")).toHaveText("ready", {
    timeout: 60_000,
  });
});

const load = (page: Page, path: string) => call(page, "load", [...readFileSync(path)], basename(path));
const scene = (page: Page) => call<PublicScene>(page, "scene");

async function saveUnchanged(page: Page, path: string, before: PublicScene) {
  const bytes = await call<number[]>(page, "saveProject");
  expect(bytes.length).toBeGreaterThan(0);
  writeFileSync(path, Uint8Array.from(bytes));
  expect(await scene(page)).toEqual(before);
}

async function oracle(page: Page, lane: Lane, tilted: boolean, info: TestInfo) {
  const probe = oraclePath("ARES_ORCA_CUT_PLANE_BIN", "Orca tilted Plug cut probe", "tools/chain-probe/cut-plane.nix");
  test.skip(probe === null, "Tilted Plug probe was not provisioned");
  test.skip(orcaPlateReference(lane) === null, `The ${lane} Orca reference is required`);
  const input = info.outputPath("plug-request.json");
  mkdirSync(dirname(input), { recursive: true });
  const rotation = [0, tilted ? degrees : 0, 0];
  const planeSpec = cutPlane(bedZ, [rotation[0], rotation[1], rotation[2]] as [number, number, number]);
  const request: CutRequest = planeRequest({
    plane: planeSpec,
    connectors: [
      connectorAt(planeSpec, {
        type: "plug",
        style: "prism",
        shape: "circle",
        center: plug.center as [number, number],
        radius: plug.radius,
        height: plug.depth,
        radius_tolerance: plug.radiusTolerance,
        height_tolerance: plug.heightTolerance,
      }),
    ],
    slice: false,
  });
  void input;
  const { project, receipt } = runCut(probe!, fixture, request, info);
  expect(receipt).toMatchObject({
    bed_z: bedZ,
    plane_center: plane.center,
    rotation_degrees: rotation,
    object_count: 2,
    volume_count: 4,
  });
  expect(receipt.reopened_objects).toHaveLength(2);
  expectCutArchive(await exportedGeometry(page, project), receipt.objects);
  const { id, identifyIds } = await expectPlugArchive(page, project);
  const reopened = nativeReadback(project, lane, info.outputPath("native-readback", lane));
  await expectPlugArchive(page, reopened, id);
  const references = roles.map((role, member) =>
    nativeMember(project, lane, info.outputPath("native-slices", lane, role), [identifyIds[1 - member]]),
  );
  return { project, receipt, id, references };
}

type Reference = Awaited<ReturnType<typeof oracle>>;

function expectBedPlacement(actual: PublicScene, native: CutReceipt["objects"]) {
  for (const [member, { instances, volumes }] of actual.objects.entries()) {
    const expected = native[member];
    const bounds = volumes.map((volume) =>
      placedBounds(volumePositions(actual, volume), volume.matrix, instances[0].matrix),
    );
    expect(bounds).toEqual(
      expected.volumes.map((part) => part.bed_bounds.map((axis) => axis.map((v) => expect.closeTo(v, 6)))),
    );
    const solidBounds = bounds.filter((_, part) => volumes[part].type === "ModelPart");
    expect(Math.min(...solidBounds.map((box) => box[2][0]))).toBeCloseTo(0, 6);
    expect(Math.max(...solidBounds.map((box) => box[2][1]))).toBeCloseTo(expected.bed_z_max, 6);
  }
}

function expectReopened(actual: PublicScene, native: CutReceipt["objects"]) {
  expect(
    actual.objects.map((object) => ({
      name: object.name,
      instances: object.instances.length,
      volumes: object.volumes.map(({ name, type }) => ({ name, type })),
    })),
  ).toEqual(
    native.map((object) => ({
      name: object.name,
      instances: object.instances.length,
      volumes: object.volumes.map(({ name, model_part }) => ({
        name,
        type: model_part ? "ModelPart" : "NegativeVolume",
      })),
    })),
  );
  expect(actual.plates.find(({ id }) => id === 1)?.instances).toEqual(
    actual.objects.map(({ instances }) => instances[0].id),
  );
}

async function reopenResaveAndSlice(page: Page, path: string, id: string, native: Reference, info: TestInfo) {
  const reopened = native.receipt.reopened_objects!;
  await load(page, path);
  const complete = await scene(page);
  expectReopened(complete, reopened);
  const resaved = info.outputPath("resaved.3mf");
  await saveUnchanged(page, resaved, complete);
  await expectPlugArchive(page, resaved, id);

  for (const [member, role] of roles.entries()) {
    await test.step(`reopen and slice only the ${role}`, async () => {
      await load(page, path);
      await call(page, "deleteObject", 1 - member);
      expectReopened(await scene(page), [reopened[member]]);
      const gcode = await call<string>(page, "slice", 1);
      writeFileSync(info.outputPath(`${role}.gcode`), gcode);
      const first = firstDifferentLine(normalize(gcode, "Ares"), native.references[member]);
      writeFileSync(info.outputPath(`${role}-comparison.json`), JSON.stringify({ firstDifferentLine: first }));
      expect(first, `first differing line of the complete ${role} G-code`).toBeNull();
    });
  }
}

const tilt = [0, 12, 0] as const;
const identity = [0, 0, 0] as const;
const yaw = [0, 0, 12] as const;
for (const [title, mode, rotationDegrees, shape, style] of [
  ["Tilted circle frustum Plug", "tilted-circle-frustum-plug", tilt, "circle", "frustum"],
  ["Yawed horizontal square prism Plug", "yawed-horizontal-square-prism-plug", yaw, "square", "prism"],
  ["Identity horizontal square frustum Plug", "identity-horizontal-square-frustum-plug", identity, "square", "frustum"],
  ["Yawed horizontal square frustum Plug", "yawed-horizontal-square-frustum-plug", yaw, "square", "frustum"],
  ["Identity horizontal circle frustum Plug", "identity-horizontal-circle-frustum-plug", identity, "circle", "frustum"],
  ["Yawed horizontal circle frustum Plug", "yawed-horizontal-circle-frustum-plug", yaw, "circle", "frustum"],
  ["Tilted square frustum Plug", "tilted-frustum-square-plug", tilt, "square", "frustum"],
  ["Identity-frame square prism Plug", "horizontal-oriented-square-plug", identity, "square", "prism"],
  ["Tilted square Plug", "tilted-square-plug", tilt, "square", "prism"],
  ["Tilted hexagonal prism Plug", "tilted-hexagonal-prism-plug", tilt, "hexagon", "prism"],
  ["Tilted triangular prism Plug", "tilted-triangular-prism-plug", tilt, "triangle", "prism"],
] as const) {
  test(`${title} matches Native through reopen and slicing`, async ({ page }, info) => {
    await expectTiltedCutFamily(page, server.resolvedUrls!.local[0], info, {
      mode,
      rotationDegrees,
      order: [{ kind: "plug", value: { ...plug, shape, style } }],
    });
  });
}

for (const [title, firstShape] of [
  ["Square", "square"],
  ["Hexagon", "hexagon"],
] as const) {
  test(`Tilted ${title} then Triangle Prism Plugs match Native through reopen and slicing`, async ({ page }, info) => {
    await expectTiltedCutFamily(page, server.resolvedUrls!.local[0], info, {
      mode: `tilted-${firstShape}-then-triangle-plugs`,
      order: [
        { kind: "plug", value: { ...plug, center: [136.75, 133], shape: firstShape } },
        { kind: "plug", value: { ...plug, center: [136.75, 139], shape: "triangle" } },
      ],
    });
  });
}

test("Tilted square prism Dowel matches Native through reopen and slicing", async ({ page }, info) => {
  await expectTiltedCutFamily(page, server.resolvedUrls!.local[0], info, {
    mode: "tilted-square-dowel",
    order: [
      {
        kind: "dowel",
        value: { center: [138, 138], radius: 0.8, depthPerSide: 1, radiusTolerance: 0.15, heightTolerance: 0.3 },
      },
    ],
  });
});

for (const lane of lanes) {
  for (const tilted of [true, false]) {
    const name = tilted ? "Tilted" : "Horizontal";
    test(`${name} round Plug authors a family whose isolated halves slice like ${lane} Orca`, async ({
      page,
    }, info) => {
      const native = await oracle(page, lane, tilted, info);
      await load(page, fixture);
      const before = await scene(page);
      expect(before.objects.map(({ instances, volumes }) => [instances.length, volumes.length])).toEqual([[1, 1]]);
      const value = tilted ? { ...plug, center: onPlane } : plug;
      await test.step("cut through PlaterSession.cut", () =>
        call(page, "cut", 0, 0, tilted ? plane : bedZ, {
          connectors: [{ kind: "plug", value }],
        }));
      const live = await scene(page);
      writeFileSync(info.outputPath("live-scene.json"), JSON.stringify(live));
      expectFamilyScene(live, native.receipt.objects);
      expectBedPlacement(live, native.receipt.objects);

      const saved = info.outputPath("cut-saved.3mf");
      await saveUnchanged(page, saved, live);
      const { id } = await expectPlugArchive(page, saved);
      const readback = nativeReadback(saved, lane, info.outputPath("saved-readback", lane));
      await expectPlugArchive(page, readback, id);
      await reopenResaveAndSlice(page, saved, id, native, info);
    });
  }

  test(`Tilted round Plug reopens the family authored by ${lane} Orca`, async ({ page }, info) => {
    const native = await oracle(page, lane, true, info);
    await reopenResaveAndSlice(page, native.project, native.id, native, info);
  });
}

const dowel = {
  center: plug.center,
  radius: plug.radius,
  depthPerSide: plug.depth,
  radiusTolerance: plug.radiusTolerance,
  heightTolerance: plug.heightTolerance,
} satisfies CutDowel;
const snap = {
  center: plug.center,
  radius: plug.radius,
  depth: plug.depth,
  radiusTolerance: plug.radiusTolerance,
  heightTolerance: plug.heightTolerance,
} satisfies CutSnap;
const dedicatedMessage =
  "expected one of dowel, dowels, plug, plugs, snap, snaps, keepAsParts, or separate keep flags and placement";
for (const [input, result, message] of [
  [
    "list dowel with a two-coordinate center",
    { connectors: [{ kind: "dowel", value: dowel }] },
    "expected a dowel center with 3 coordinates",
  ],
  ["dedicated dowel", { dowel }, dedicatedMessage],
  ["dedicated snap", { snap }, dedicatedMessage],
] as const) {
  test(`Tilted Cut rejects a ${input} without changing the scene`, async ({ page }) => {
    await load(page, fixture);
    const before = await scene(page);
    await expect(call(page, "cut", 0, 0, plane, result)).rejects.toThrow(message);
    expect(await scene(page)).toEqual(before);
  });
}
