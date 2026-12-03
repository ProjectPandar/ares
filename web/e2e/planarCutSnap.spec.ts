import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type { PlaterLayout } from "@ares-slicer/wasm";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { normalize } from "./orcaGcode";
import { lanes, nativeMember } from "./planarCutDowelArchive";
import { columnMajor, meshSha1, nativeCut, type PublicScene } from "./planarCutOracle";
import { orcaPlateReference } from "./platerOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
const snap = { center: [136.75, 135], radius: 1.5, depth: 1.5, radiusTolerance: 0.25, heightTolerance: 0.5 };
const members = ["upper", "lower"] as const;
const assemblyTypes = [
  ["ModelPart", "NegativeVolume"],
  ["ModelPart", "ModelPart"],
];

type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;
type NativeObject = ReturnType<typeof nativeCut>["receipt"]["objects"][number];
type Volume = PublicScene["objects"][number]["volumes"][number];
const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(([name, values]) => (window as unknown as { plater: Harness }).plater[name](...values), [
    method,
    args,
  ] as const) as Promise<T>;
const close = (values: number[]) => values.map((value) => expect.closeTo(value, 6));

function firstDifferentLine(a: string, b: string) {
  const left = a.split("\n");
  const right = b.split("\n");
  for (let i = 0; i < Math.max(left.length, right.length); i++) {
    if (left[i] !== right[i]) return i + 1;
  }
  return null;
}

async function identifyIds(page: Page, path: string) {
  const files = unzipSync(readFileSync(path), {
    filter: ({ name }) => ["3D/3dmodel.model", "Metadata/model_settings.config"].includes(name),
  });
  const ids = await page.evaluate(
    ([buildXml, settingsXml]) => {
      const parser = new DOMParser();
      const model = parser.parseFromString(buildXml, "application/xml");
      const settings = parser.parseFromString(settingsXml, "application/xml");
      const entries = Array.from(settings.querySelectorAll("plate > model_instance"));
      const meta = (entry: Element, key: string) =>
        entry.querySelector(`metadata[key="${key}"]`)?.getAttribute("value");
      return Array.from(model.querySelectorAll("build > item"), (item) => {
        const entry = entries.find((candidate) => meta(candidate, "object_id") === item.getAttribute("objectid"));
        return entry && meta(entry, "identify_id");
      });
    },
    [strFromU8(files["3D/3dmodel.model"]), strFromU8(files["Metadata/model_settings.config"])],
  );
  expect(ids).toEqual([expect.stringMatching(/^\d+$/), expect.stringMatching(/^\d+$/)]);
  expect(new Set(ids).size).toBe(2);
  return ids as string[];
}

function bounds(scene: PublicScene, volume: Volume, instance: readonly number[]) {
  const point = (matrix: readonly number[], [x, y, z]: number[]) =>
    [0, 1, 2].map((axis) => matrix[axis] * x + matrix[axis + 4] * y + matrix[axis + 8] * z + matrix[axis + 12]);
  const points = Array.from({ length: volume.vertexCount }, (_, index) => {
    const start = (volume.vertexOffset + index) * 3;
    return point(instance, point(volume.matrix, scene.positions.slice(start, start + 3)));
  });
  return [0, 1, 2].map((axis) => {
    const coordinates = points.map((position) => position[axis]);
    return [Math.min(...coordinates), Math.max(...coordinates)];
  });
}

function expectSnapScene(scene: PublicScene, native: NativeObject[]) {
  expect(scene.objects).toHaveLength(native.length);
  for (const [index, { name, instances, volumes }] of scene.objects.entries()) {
    const expected = native[index];
    expect(name).toBe(expected.name);
    expect(instances.map(({ matrix }) => matrix)).toEqual(
      expected.instances.map((matrix) => close(columnMajor(matrix))),
    );
    expect(volumes).toHaveLength(expected.volumes.length);
    for (const [part, volume] of volumes.entries()) {
      const reference = expected.volumes[part];
      expect(volume).toMatchObject({
        name: reference.name,
        type: reference.model_part ? "ModelPart" : "NegativeVolume",
        vertexCount: reference.vertices,
        indexCount: 3 * reference.triangles,
        matrix: close(columnMajor(reference.transform)),
      });
      expect(bounds(scene, volume, instances[0].matrix)).toEqual(reference.bed_bounds.map(close));
    }
    expect(meshSha1(scene, volumes[0])).toBe(expected.volumes[0].mesh_sha1_f32le_indices_u32le);
  }
  expect(scene.plates.find(({ id }) => id === 1)?.instances).toEqual(
    scene.objects.map(({ instances }) => instances[0].id),
  );
}

let server: PreviewServer;
test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "planar-cut-snap-page");
  await build({
    root,
    logLevel: "warn",
    build: { outDir, emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 16_000 },
  });
  server = await preview({ root, logLevel: "warn", build: { outDir }, preview: { host: "127.0.0.1", port: 0 } });
});
test.afterAll(async () => server?.close());

test("Planar Cut with a round Snap slices both live pieces like Native", async ({ page, context }, info) => {
  const probe = oraclePath("ARES_ORCA_CUT_SNAP_BIN", "Orca planar Snap probe", "pinned Cut::perform_with_plane");
  test.skip(probe === null, "Planar Snap probe was not provisioned");
  test.skip(
    lanes.some((lane) => orcaPlateReference(lane) === null),
    "Both OrcaSlicer references are required",
  );
  const { receipt, project } = nativeCut(probe!, fixture, "snap", info);
  expect(receipt).toMatchObject({ schema: 9, bed_z: 5, object_count: 2, volume_count: 4 });
  expect(receipt.objects.map(({ volumes }) => volumes.map(({ model_part }) => model_part))).toEqual([
    [true, false],
    [true, true],
  ]);
  expect(receipt.objects.map(({ volumes }) => [volumes[1].vertices, volumes[1].triangles])).toEqual([
    [722, 1440],
    [130, 252],
  ]);
  const ids = await identifyIds(page, project);
  const references = members.map((role, member) =>
    lanes.map((lane) =>
      nativeMember(project, lane, info.outputPath("native-reference", lane, role), [ids[1 - member]]),
    ),
  );
  const nativeChecks = members.map((role, member) => ({
    role,
    lines: references[member].map((stream) => stream.split("\n").length),
    firstDifferentLine: firstDifferentLine(references[member][0], references[member][1]),
  }));
  writeFileSync(info.outputPath("native-lanes.json"), JSON.stringify(nativeChecks));
  expect(
    nativeChecks.map((check) => check.firstDifferentLine),
    "ordered Native lanes agree",
  ).toEqual([null, null]);

  for (const [member, role] of members.entries()) {
    const sessionPage = member === 0 ? page : await context.newPage();
    try {
      await sessionPage.goto(server.resolvedUrls!.local[0]);
      await expect(sessionPage.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
      await call(sessionPage, "load", [...readFileSync(fixture)], "cut-frustum.3mf");
      const before = await call<PublicScene>(sessionPage, "scene");
      expect(before.objects.map(({ instances, volumes }) => [instances.length, volumes.length])).toEqual([[1, 1]]);
      writeFileSync(info.outputPath(`${role}-before-cut.json`), JSON.stringify(before));

      const layout = await test.step("cut the round Snap through PlaterSession.cut", () =>
        call<PlaterLayout>(sessionPage, "cut", 0, 0, 5, { snap }));
      const live = await call<PublicScene>(sessionPage, "scene");
      expect(live.objects.map(({ volumes }) => volumes.map(({ type }) => type))).toEqual(assemblyTypes);
      expectSnapScene(live, receipt.objects);
      expect(layout.objects.map(({ id }) => id)).toEqual(live.objects.map(({ id }) => id));
      writeFileSync(info.outputPath(`${role}-live-scene.json`), JSON.stringify(live));

      await call(sessionPage, "deleteObject", 1 - member);
      expectSnapScene(await call<PublicScene>(sessionPage, "scene"), [receipt.objects[member]]);
      const gcode = await call<string>(sessionPage, "slice", 1);
      writeFileSync(info.outputPath(`${role}.gcode`), gcode);
      const actual = normalize(gcode, "Ares");
      const differences = lanes.map((lane, index) => ({
        lane,
        firstDifferentLine: firstDifferentLine(actual, references[member][index]),
      }));
      writeFileSync(info.outputPath(`${role}-gcode-comparison.json`), JSON.stringify(differences));
      expect(differences, `ordered live ${role} plate 1 G-code matches both Native lanes`).toEqual(
        lanes.map((lane) => ({ lane, firstDifferentLine: null })),
      );
    } finally {
      if (sessionPage !== page) await sessionPage.close();
    }
  }
});
