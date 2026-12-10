import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { CutDowel } from "@ares-slicer/wasm";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { firstDifferentLine, normalize } from "./orcaGcode";
import { expectFamilyArchive, expectFamilyScene, lanes, nativeMember, nativeReadback } from "./planarCutDowelArchive";
import { exportedGeometry, nativeCut, placedBounds, type PublicScene, volumePositions } from "./planarCutOracle";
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
const dowel = {
  center: [136.75, 135],
  radius: 1.5,
  depthPerSide: 1.5,
  radiusTolerance: 0.25,
  heightTolerance: 0.5,
} satisfies CutDowel;
const onPlane = ([x, y]: [number, number], zOffset = 0): [number, number, number] => [
  x,
  y,
  bedZ - (x - plane.center[0]) * Math.tan(angle) + zOffset,
];
const profiles = [
  ["Circle", "round"],
  ["Square", "square"],
  ["Hexagon", "hexagonal"],
  ["Triangle", "triangular"],
] as const;
type Dowel = Omit<CutDowel, "shape"> & { shape: (typeof profiles)[number][0] };
const singleSquare = [{ ...dowel, shape: "Square" }] satisfies Dowel[];
const firstDowel = { ...dowel, center: [136.75, 133], shape: "Square" } satisfies Dowel;
const second = { ...dowel, center: [136.75, 139] } satisfies CutDowel;
const cases: { profile: string; dowels: Dowel[] }[] = [
  ...profiles.map(([shape, label]) => ({ profile: `${label} Dowel`, dowels: [{ ...dowel, shape }] })),
  { profile: "square Dowel pair", dowels: [firstDowel, { ...second, shape: "Square" }] },
  { profile: "square then hexagonal Dowel pair", dowels: [firstDowel, { ...second, shape: "Hexagon" }] },
];
const result = (dowels: readonly Dowel[], zOffset = 0) => ({
  connectors: dowels.map(({ center, shape, ...dimensions }) => ({
    kind: "dowel",
    value: {
      ...dimensions,
      center: onPlane(center, zOffset),
      ...(shape !== "Square" && { shape: shape.toLowerCase() }),
    },
  })),
});
type Lane = (typeof lanes)[number];
type CutObjects = ReturnType<typeof nativeCut>["receipt"]["objects"];
type Geometry = Awaited<ReturnType<typeof exportedGeometry>>;
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;
const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(([name, values]) => (window as unknown as { plater: Harness }).plater[name](...values), [
    method,
    args,
  ] as const) as Promise<T>;

let server: PreviewServer;
test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "planar-cut-tilted-dowel-page");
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

const load = (page: Page, path: string) => call(page, "load", [...readFileSync(path)], basename(path));
const scene = (page: Page) => call<PublicScene>(page, "scene");
const close = (values: readonly number[]) => values.map((value) => expect.closeTo(value, 6));

async function saveUnchanged(page: Page, path: string, before: PublicScene) {
  const bytes = await call<number[]>(page, "saveProject");
  expect(bytes.length).toBeGreaterThan(0);
  writeFileSync(path, Uint8Array.from(bytes));
  expect(await scene(page)).toEqual(before);
}

function expectGeometry(actual: Geometry, expected: Geometry) {
  expect(actual).toEqual(
    expected.map(({ buildMatrix, volumes }) => ({
      buildMatrix: close(buildMatrix),
      volumes: volumes.map(({ matrix, positions, indices }) => ({
        matrix: close(matrix),
        positions: close(positions),
        indices,
      })),
    })),
  );
}

function expectReopened(actual: PublicScene, objects: CutObjects, geometry: Geometry) {
  expect(
    actual.objects.map(({ name, instances, volumes }) => ({
      name,
      instances: instances.length,
      volumes: volumes.map(({ name: volumeName, type }) => ({ name: volumeName, type })),
    })),
  ).toEqual(
    objects.map(({ name, instances, volumes }) => ({
      name,
      instances: instances.length,
      volumes: volumes.map(({ name: volumeName, model_part }) => ({
        name: volumeName,
        type: model_part ? "ModelPart" : "NegativeVolume",
      })),
    })),
  );
  expect(actual.plates.find(({ id }) => id === 1)?.instances).toEqual(
    actual.objects.map(({ instances }) => instances[0].id),
  );
  expectGeometry(
    actual.objects.map(({ instances, volumes }) => ({
      buildMatrix: [...instances[0].matrix],
      volumes: volumes.map((volume) => ({
        matrix: [...volume.matrix],
        positions: volumePositions(actual, volume),
        indices: actual.indices.slice(volume.indexOffset, volume.indexOffset + volume.indexCount),
      })),
    })),
    geometry,
  );
}

function expectLiveFamily(actual: PublicScene, objects: CutObjects) {
  expectFamilyScene(actual, objects);
  for (const [member, { instances, volumes }] of actual.objects.entries()) {
    for (const [part, volume] of volumes.entries()) {
      expect(placedBounds(volumePositions(actual, volume), volume.matrix, instances[0].matrix)).toEqual(
        objects[member].volumes[part].bed_bounds.map(close),
      );
    }
  }
}

async function oracle(page: Page, lane: Lane, info: TestInfo, dowels: readonly Dowel[] = singleSquare) {
  const probe = oraclePath(
    "ARES_ORCA_CUT_TILTED_DOWEL_BIN",
    "Orca tilted Dowel cut probe",
    "pinned Cut::perform_with_plane",
  );
  test.skip(probe === null, "Tilted Dowel probe was not provisioned");
  test.skip(orcaPlateReference(lane) === null, `The ${lane} Orca reference is required`);
  const input = info.outputPath("dowel-request.json");
  mkdirSync(dirname(input), { recursive: true });
  const name = `tilted-${dowels.map(({ shape }) => shape.toLowerCase()).join("-then-")}-prismatic-dowel`;
  const rotation = [0, degrees, 0];
  const roles = ["upper", "lower", ...(dowels.length === 1 ? ["pin"] : dowels.map((_, i) => `pin-${i + 1}`))];
  writeFileSync(
    input,
    JSON.stringify({
      name,
      bed_z: bedZ,
      rotation_degrees: rotation,
      connectors: dowels.map((entry) => ({
        type: "Dowel",
        style: "Prism",
        shape: entry.shape,
        center: entry.center,
        radius: entry.radius,
        height: entry.depthPerSide,
        radius_tolerance: entry.radiusTolerance,
        height_tolerance: entry.heightTolerance,
      })),
    }),
  );
  const { project, receipt } = nativeCut(probe!, fixture, name, info, input);
  expect(receipt).toMatchObject({
    bed_z: bedZ,
    plane_center: plane.center,
    rotation_degrees: rotation,
    connector_bed_positions: dowels.map(({ center }) => {
      const [x, y, z] = onPlane(center);
      return [x, y, expect.closeTo(z, 12)];
    }),
    object_count: roles.length,
    volume_count: 2 + 3 * dowels.length,
  });
  const { id, identifyIds } = await expectFamilyArchive(page, project, undefined, dowels);
  const archive = nativeReadback(project, lane, info.outputPath("native-readback", lane));
  await expectFamilyArchive(page, archive, id, dowels);
  expect(receipt.reopened_objects).toHaveLength(roles.length);
  const references = roles.map((role, member) =>
    nativeMember(
      project,
      lane,
      info.outputPath("native-slices", lane, role),
      identifyIds.filter((_, index) => index !== member),
    ),
  );
  return {
    project,
    id,
    receipt,
    roles,
    dowels,
    savedGeometry: await exportedGeometry(page, project),
    reopenedGeometry: await exportedGeometry(page, archive),
    reopenedObjects: receipt.reopened_objects!,
    references,
  };
}

type Reference = Awaited<ReturnType<typeof oracle>>;

async function reopenResaveAndSlice(page: Page, path: string, id: string, native: Reference, info: TestInfo) {
  await load(page, path);
  const reopened = await scene(page);
  expectReopened(reopened, native.reopenedObjects, native.reopenedGeometry);
  const resaved = info.outputPath("resaved.3mf");
  await saveUnchanged(page, resaved, reopened);
  await expectFamilyArchive(page, resaved, id, native.dowels);
  expectGeometry(await exportedGeometry(page, resaved), native.reopenedGeometry);

  for (const [member, role] of native.roles.entries()) {
    await test.step(`reopen and slice only the ${role}`, async () => {
      await load(page, path);
      for (let other = native.roles.length - 1; other >= 0; other--) {
        if (other !== member) await call(page, "deleteObject", other);
      }
      expectReopened(await scene(page), [native.reopenedObjects[member]], [native.reopenedGeometry[member]]);
      const gcode = await call<string>(page, "slice", 1);
      writeFileSync(info.outputPath(`${role}.gcode`), gcode);
      const first = firstDifferentLine(normalize(gcode, "Ares"), native.references[member]);
      writeFileSync(info.outputPath(`${role}-comparison.json`), JSON.stringify({ firstDifferentLine: first }));
      expect(first, `first differing line of the complete ${role} G-code`).toBeNull();
    });
  }
}

for (const lane of lanes) {
  for (const { profile, dowels } of cases) {
    test(`Tilted ${profile} authors a family whose isolated members slice like ${lane} Orca`, async ({
      page,
    }, info) => {
      const native = await oracle(page, lane, info, dowels);
      await load(page, fixture);
      const before = await scene(page);
      expect(before.objects.map(({ instances, volumes }) => [instances.length, volumes.length])).toEqual([[1, 1]]);
      const beforeBytes = Uint8Array.from(await call<number[]>(page, "saveProject"));
      expect(beforeBytes.length).toBeGreaterThan(0);
      await test.step("cut through PlaterSession.cut", async () => {
        try {
          await call(page, "cut", 0, 0, plane, result(dowels));
        } catch (error) {
          await test.step("verify that the rejected cut left the project unchanged", async () => {
            expect(await scene(page)).toEqual(before);
            const afterBytes = Uint8Array.from(await call<number[]>(page, "saveProject"));
            writeFileSync(info.outputPath("before-rejected-cut.3mf"), beforeBytes);
            writeFileSync(info.outputPath("after-rejected-cut.3mf"), afterBytes);
            expect(afterBytes).toEqual(beforeBytes);
          });
          throw error;
        }
      });
      const live = await scene(page);
      writeFileSync(info.outputPath("ares-live-scene.json"), JSON.stringify(live));
      expectLiveFamily(live, native.receipt.objects);
      const saved = info.outputPath("cut-saved.3mf");
      await saveUnchanged(page, saved, live);
      const { id } = await expectFamilyArchive(page, saved, undefined, dowels);
      expectGeometry(await exportedGeometry(page, saved), native.savedGeometry);
      const archive = nativeReadback(saved, lane, info.outputPath("saved-readback", lane));
      await expectFamilyArchive(page, archive, id, dowels);
      expectGeometry(await exportedGeometry(page, archive), native.reopenedGeometry);
      await reopenResaveAndSlice(page, saved, id, native, info);
    });
  }

  test(`Tilted square Dowel reopens the family authored by ${lane} Orca`, async ({ page }, info) => {
    const native = await oracle(page, lane, info);
    await reopenResaveAndSlice(page, native.project, native.id, native, info);
  });
}

test("Tilted Cut rejects an off-plane Dowel center without changing the scene", async ({ page }) => {
  await load(page, fixture);
  const before = await scene(page);
  await expect(call(page, "cut", 0, 0, plane, result(singleSquare, 0.25))).rejects.toThrow();
  expect(await scene(page)).toEqual(before);
});
