import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type { PlaterLayout } from "@ares-slicer/wasm";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { normalize } from "./orcaGcode";
import { lanes, nativeMember } from "./planarCutDowelArchive";
import { columnMajor, expectCutArchive, exportedGeometry, meshSha1, type PublicScene } from "./planarCutOracle";
import { connectorAt, cutPlane, planeRequest, runCut, type CutRequest } from "./cutProbe";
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
type NativeObject = ReturnType<typeof runCut>["receipt"]["objects"][number];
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

function tetrahedron(stock: Uint8Array) {
  const files = unzipSync(stock);
  const meshes = Object.keys(files).filter((name) => /^3D\/Objects\/[^/]+\.model$/.test(name));
  expect(meshes).toHaveLength(1);
  const [mesh] = meshes;
  const xml = strFromU8(files[mesh]);
  const vertices = [
    [-12, -14, -6],
    [12, -14, -6],
    [0, 14, -6],
    [0, 0, 6],
  ];
  const faces = [
    [0, 2, 1],
    [0, 1, 3],
    [1, 2, 3],
    [2, 0, 3],
  ];
  const vertexTags = vertices.map(([x, y, z]) => `<vertex x="${x}" y="${y}" z="${z}"/>`).join("");
  const faceTags = faces.map(([a, b, c]) => `<triangle v1="${a}" v2="${b}" v3="${c}"/>`).join("");
  expect(xml.match(/<vertices>/g)).toHaveLength(1);
  expect(xml.match(/<triangles>/g)).toHaveLength(1);
  files[mesh] = strToU8(
    xml
      .replace(/<vertices>[\s\S]*?<\/vertices>/, `<vertices>${vertexTags}</vertices>`)
      .replace(/<triangles>[\s\S]*?<\/triangles>/, `<triangles>${faceTags}</triangles>`),
  );
  return zipSync(files);
}

function firstDifferentWord(reference: ArrayLike<number>, live: ArrayLike<number>) {
  for (let index = 0; index < Math.max(reference.length, live.length); index++) {
    if (reference[index] !== live[index]) return { index, native: reference[index], ares: live[index] };
  }
  return null;
}

const vertexBits = (positions: number[]) => new Uint32Array(new Float32Array(positions).buffer);

function requestFor(mode: "snap" | "no-connector"): CutRequest {
  const plane = cutPlane();
  const connectors =
    mode === "snap"
      ? [
          connectorAt(plane, {
            type: "snap",
            style: "prism",
            shape: "circle",
            center: [136.75, 135],
            radius: snap.radius,
            height: snap.depth,
            radius_tolerance: snap.radiusTolerance,
            height_tolerance: snap.heightTolerance,
          }),
        ]
      : [];
  return planeRequest({ plane, connectors, slice: false });
}

for (const shape of ["stock", "tetra"] as const) {
  for (const mode of ["snap", "no-connector"] as const) {
    test(`Planar Cut ordered ${shape} ${mode} live mesh matches Native`, async ({ page }, info) => {
      const probe = oraclePath("ARES_ORCA_CUT_PLANE_BIN", "Orca Cut chain probe", "tools/chain-probe/cut-plane.nix");
      test.skip(probe === null, "Planar Snap probe was not provisioned");
      const stock = readFileSync(fixture);
      const input = shape === "stock" ? stock : tetrahedron(stock);
      const witness = info.outputPath("input.3mf");
      writeFileSync(witness, input);
      const request = requestFor(mode);
      const { receipt, project } = runCut(probe!, witness, request, info);
      const withSnap = mode === "snap";
      expect(receipt).toMatchObject({ bed_z: 5, object_count: 2, volume_count: withSnap ? 4 : 2 });
      if (withSnap) {
        expect(receipt.objects.map(({ volumes: [, part] }) => [part.vertices, part.triangles])).toEqual([
          [722, 1440],
          [130, 252],
        ]);
      }

      await page.goto(server.resolvedUrls!.local[0]);
      await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
      const expected = await exportedGeometry(page, project);
      expectCutArchive(expected, receipt.objects);
      await call(page, "load", [...input], "input.3mf");
      const initial = await call<PublicScene>(page, "scene");
      expect(
        initial.objects.map(({ instances, volumes }) => [
          instances.length,
          volumes.length,
          volumes[0].vertexCount,
          volumes[0].indexCount,
        ]),
      ).toEqual([shape === "stock" ? [1, 1, 8, 36] : [1, 1, 4, 12]]);
      if (withSnap) {
        await call(page, "cut", 0, 0, 5, { snap });
      } else {
        await call(page, "cut", 0, 0, 5, true, true);
      }
      const live = await call<PublicScene>(page, "scene");
      expect(live.objects.map(({ volumes }) => volumes.map(({ type }) => type))).toEqual(
        withSnap ? assemblyTypes : [["ModelPart"], ["ModelPart"]],
      );
      expectSnapScene(live, receipt.objects);
      const comparisons = live.objects.flatMap(({ volumes }, object) =>
        volumes.map((volume, part) => {
          const { positions, indices } = expected[object].volumes[part];
          return {
            role: members[object],
            part: volume.type,
            firstVertexWord: firstDifferentWord(
              vertexBits(positions),
              vertexBits(live.positions.slice(volume.vertexOffset * 3, (volume.vertexOffset + volume.vertexCount) * 3)),
            ),
            firstIndexWord: firstDifferentWord(
              indices,
              live.indices.slice(volume.indexOffset, volume.indexOffset + volume.indexCount),
            ),
          };
        }),
      );
      writeFileSync(info.outputPath("ordered-local-comparison.json"), JSON.stringify(comparisons));
      expect(
        comparisons.filter(({ firstVertexWord, firstIndexWord }) => firstVertexWord || firstIndexWord),
        `${shape} ${mode}: ordered local vertex bits and indices`,
      ).toEqual([]);
    });
  }
}

test("Planar Cut with a round Snap slices both live pieces like Native", async ({ page, context }, info) => {
  const probe = oraclePath("ARES_ORCA_CUT_PLANE_BIN", "Orca Cut chain probe", "tools/chain-probe/cut-plane.nix");
  test.skip(probe === null, "Planar Snap probe was not provisioned");
  test.skip(
    lanes.some((lane) => orcaPlateReference(lane) === null),
    "Both OrcaSlicer references are required",
  );
  const { receipt, project } = runCut(probe!, fixture, requestFor("snap"), info);
  expect(receipt).toMatchObject({ bed_z: 5, object_count: 2, volume_count: 4 });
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
