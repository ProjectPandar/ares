import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type { PlaterLayout } from "@ares-slicer/wasm";
import { expect, type Page } from "@playwright/test";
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
          call<PlaterLayout>(sessionPage, "cut", 0, 0, 5, { plug: { ...plug, style } }));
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
