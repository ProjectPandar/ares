import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type { CutPlug, PlaterLayout } from "@ares-slicer/wasm";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { normalize } from "./orcaGcode";
import { expectFamilyScene, lanes } from "./planarCutDowelArchive";
import { nativeCut, type PublicScene } from "./planarCutOracle";
import { orcaPlate, orcaPlateReference } from "./platerOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
const plug = { center: [136.75, 135], radius: 1.5, depth: 1.5, radiusTolerance: 0.25, heightTolerance: 0.5 };
const hexagonPlug: CutPlug = {
  center: [136.75, 135],
  radius: 1.5,
  depth: 1.5,
  radiusTolerance: 0.25,
  heightTolerance: 0.5,
  shape: "hexagon",
  style: "prism",
};
const members = ["upper", "lower"] as const;

type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;
const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(([name, values]) => (window as unknown as { plater: Harness }).plater[name](...values), [
    method,
    args,
  ] as const) as Promise<T>;

function firstDifferentLine(actual: string, expected: string) {
  const a = actual.split("\n");
  const b = expected.split("\n");
  for (let index = 0; index < Math.max(a.length, b.length); index++) {
    if (a[index] !== b[index]) return index + 1;
  }
  return null;
}

function hexagonPlugInput(info: TestInfo) {
  const input = info.outputPath("horizontal-hexagon-plug.json");
  writeFileSync(
    input,
    JSON.stringify({
      name: "horizontal-hexagon-plug",
      bed_z: 5,
      connectors: [
        {
          type: "Plug",
          style: "Prism",
          shape: "Hexagon",
          center: [136.75, 135],
          radius: 1.5,
          height: 1.5,
          radius_tolerance: 0.25,
          height_tolerance: 0.5,
          z_angle: 0,
        },
      ],
    }),
  );
  return input;
}

let server: PreviewServer;
test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "planar-cut-plug-page");
  await build({
    root,
    logLevel: "warn",
    build: { outDir, emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 16_000 },
  });
  server = await preview({ root, logLevel: "warn", build: { outDir }, preview: { host: "127.0.0.1", port: 0 } });
});
test.afterAll(async () => server?.close());

test("Planar Cut accepts a typed horizontal Hexagon Prism Plug like Native", async ({ page }, info) => {
  const probe = oraclePath(
    "ARES_ORCA_CUT_CONNECTOR_LIST_BIN",
    "Orca ordered connector-list cut probe",
    "pinned Cut::perform_with_plane",
  );
  test.skip(probe === null, "The ordered connector-list probe is required");
  test.skip(
    lanes.some((lane) => orcaPlateReference(lane) === null),
    "Both OrcaSlicer references are required",
  );
  const { receipt } = nativeCut(probe!, fixture, "horizontal-hexagon-plug", info, hexagonPlugInput(info));
  expect(receipt).toMatchObject({ schema: 10, bed_z: 5, object_count: 2, volume_count: 4 });

  await page.goto(server.resolvedUrls!.local[0]);
  await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
  await call(page, "load", [...readFileSync(fixture)], "cut-frustum.3mf");
  const layout = await call<PlaterLayout>(page, "cut", 0, 0, 5, { plug: hexagonPlug });
  const live = await call<PublicScene>(page, "scene");
  expectFamilyScene(live, receipt.objects);
  expect(layout.objects.map(({ id }) => id)).toEqual(live.objects.map(({ id }) => id));
});

for (const style of ["prism", "frustum"] as const) {
  test(`Planar Cut with a square ${style} plug slices both live members like Native`, async ({
    page,
    context,
  }, info) => {
    const probe = oraclePath("ARES_ORCA_CUT_PLUG_BIN", "Orca planar plug probe", "pinned Cut::perform_with_plane");
    test.skip(probe === null, "Planar plug probe was not provisioned");
    test.skip(
      lanes.some((lane) => orcaPlateReference(lane) === null),
      "Both OrcaSlicer references are required",
    );
    const { receipt, project } = nativeCut(probe!, fixture, `plug-${style}`, info);
    expect(receipt).toMatchObject({ schema: 8, bed_z: 5, object_count: 2, volume_count: 4 });
    expect(receipt.objects.map(({ volumes }) => volumes.map(({ model_part }) => model_part))).toEqual([
      [true, false],
      [true, true],
    ]);
    const references = members.map((role, member) => {
      const archive = `${project}.member-${member}.3mf`;
      const samples = lanes.map((lane) => orcaPlate(archive, 1, lane)!);
      expect(samples.every((sample) => sample.includes(";TYPE:Outer wall"))).toBe(true);
      expect(firstDifferentLine(samples[0], samples[1]), `${role} ordered Native lanes agree`).toBeNull();
      return samples;
    });

    for (const [member, role] of members.entries()) {
      const sessionPage = member === 0 ? page : await context.newPage();
      try {
        await sessionPage.goto(server.resolvedUrls!.local[0]);
        await expect(sessionPage.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
        await call(sessionPage, "load", [...readFileSync(fixture)], "cut-frustum.3mf");
        const before = await call<PublicScene>(sessionPage, "scene");
        expect(before.objects.map(({ instances, volumes }) => [instances.length, volumes.length])).toEqual([[1, 1]]);
        expect(before.plates.find(({ id }) => id === 1)?.instances).toEqual([before.objects[0].instances[0].id]);
        writeFileSync(info.outputPath(`${role}-before-cut.json`), JSON.stringify(before));

        const layout = await test.step(`cut a square ${style} plug through PlaterSession.cut`, () =>
          call<PlaterLayout>(sessionPage, "cut", 0, 0, 5, { plug: { ...plug, style, shape: "square" } }));
        const live = await call<PublicScene>(sessionPage, "scene");
        expectFamilyScene(live, receipt.objects);
        expect(layout.objects.map(({ id }) => id)).toEqual(live.objects.map(({ id }) => id));
        writeFileSync(info.outputPath(`${role}-live-scene.json`), JSON.stringify(live));

        await call(sessionPage, "deleteObject", 1 - member);
        expectFamilyScene(await call<PublicScene>(sessionPage, "scene"), [receipt.objects[member]]);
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
}

for (const { mode, member } of [
  { mode: "round-plug-prism", member: 0 },
  { mode: "round-plug-prism", member: 1 },
  { mode: "plug-prism", member: 0 },
  { mode: "no-connector", member: 1 },
  { mode: "round-plug-frustum", member: 0 },
  { mode: "round-plug-frustum", member: 1 },
] as const) {
  const role = members[member];
  const frustum = mode === "round-plug-frustum";
  const round = mode.startsWith("round-");
  test(`Plug profile parity for ${mode} ${role}`, async ({ page }, info) => {
    const probe = oraclePath(
      frustum ? "ARES_ORCA_CUT_ROUND_FRUSTUM_BIN" : "ARES_ORCA_CUT_ROUND_PLUG_BIN",
      "Orca round Plug probe",
      "pinned Cut::perform_with_plane",
    );
    test.skip(probe === null, "Round Plug probe was not provisioned");
    test.skip(
      lanes.some((lane) => orcaPlateReference(lane) === null),
      "Both OrcaSlicer references are required",
    );

    const { receipt, project } = nativeCut(probe!, fixture, mode, info);
    const volumeCount = mode === "no-connector" ? 2 : 4;
    expect(receipt).toMatchObject({ schema: 8, bed_z: 5, object_count: 2, volume_count: volumeCount });
    if (round) {
      expect(receipt.objects.map(({ volumes: [, part] }) => [part.vertices, part.triangles])).toEqual([
        [722, 1440],
        [722, 1440],
      ]);
    }
    const archive = `${project}.member-${member}.3mf`;
    const references = lanes.map((lane) => orcaPlate(archive, 1, lane)!);
    expect(references.every((stream) => stream.includes(";TYPE:Outer wall"))).toBe(true);
    expect(firstDifferentLine(references[0], references[1]), "ordered Native lanes agree").toBeNull();
    writeFileSync(
      info.outputPath("native-lanes.json"),
      JSON.stringify(
        lanes.map((lane, index) => ({
          lane,
          lines: references[index].split("\n").length,
        })),
      ),
    );

    await page.goto(server.resolvedUrls!.local[0]);
    await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
    await call(page, "load", [...readFileSync(fixture)], "cut-frustum.3mf");
    const before = await call<PublicScene>(page, "scene");
    expect(before.objects.map(({ instances, volumes }) => [instances.length, volumes.length])).toEqual([[1, 1]]);
    await test.step(`cut ${mode} through PlaterSession.cut`, async () => {
      if (mode === "no-connector") {
        await call(page, "cut", 0, 0, 5, true, true);
      } else {
        await call(page, "cut", 0, 0, 5, {
          plug: { ...plug, style: frustum ? "frustum" : "prism", shape: round ? "circle" : "square" },
        });
      }
    });
    const live = await call<PublicScene>(page, "scene");
    expectFamilyScene(live, receipt.objects);
    writeFileSync(info.outputPath("live-scene.json"), JSON.stringify(live));

    await call(page, "deleteObject", 1 - member);
    expectFamilyScene(await call<PublicScene>(page, "scene"), [receipt.objects[member]]);
    const gcode = await call<string>(page, "slice", 1);
    writeFileSync(info.outputPath(`${role}.gcode`), gcode);
    const actual = normalize(gcode, "Ares");
    const differences = lanes.map((lane, index) => ({
      lane,
      firstDifferentLine: firstDifferentLine(actual, references[index]),
    }));
    writeFileSync(info.outputPath("gcode-comparison.json"), JSON.stringify(differences));
    expect(differences, `ordered live ${role} plate 1 G-code matches both Native lanes`).toEqual(
      lanes.map((lane) => ({ lane, firstDifferentLine: null })),
    );
  });
}
