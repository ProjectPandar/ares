import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { normalize } from "./orcaGcode";
import { expectFamilyArchive, expectFamilyScene, lanes, nativeMember, nativeReadback } from "./planarCutDowelArchive";
import { expectCutArchive, exportedGeometry, nativeCut, type PublicScene } from "./planarCutOracle";
import { orcaPlateReference } from "./platerOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
const dowel = { center: [136.75, 135], radius: 1.5, depthPerSide: 1.5, radiusTolerance: 0.25, heightTolerance: 0.5 };

type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;
const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(([name, values]) => (window as unknown as { plater: Harness }).plater[name](...values), [
    method,
    args,
  ] as const) as Promise<T>;

function firstDifferentLine(a: string, b: string) {
  const actual = a.split("\n");
  const expected = b.split("\n");
  for (let index = 0; index < Math.max(actual.length, expected.length); index++) {
    if (actual[index] !== expected[index]) return index + 1;
  }
  return null;
}

let server: PreviewServer;
test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "planar-cut-dowel-save-page");
  await build({
    root,
    logLevel: "warn",
    build: { outDir, emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 16_000 },
  });
  server = await preview({ root, logLevel: "warn", build: { outDir }, preview: { host: "127.0.0.1", port: 0 } });
});
test.afterAll(async () => server?.close());

async function openProject(page: Page, bytes: number[], filename: string) {
  await page.goto(server.resolvedUrls!.local[0]);
  await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
  await call(page, "load", bytes, filename);
}

test("Save Project reopens a dowel cut family and slices each member like Native", async ({ page, context }, info) => {
  const probe = oraclePath("ARES_ORCA_CUT_DOWEL_BIN", "Orca planar dowel probe", "pinned Cut::perform_with_plane");
  test.skip(probe === null, "Planar dowel probe was not provisioned");
  test.skip(
    lanes.some((lane) => orcaPlateReference(lane) === null),
    "Both OrcaSlicer references are required",
  );
  const { project, receipt } = nativeCut(probe!, fixture, "square-dowel", info);
  expect(receipt).toMatchObject({ schema: 7, bed_z: 5, object_count: 3, volume_count: 5 });
  expect(receipt.reopened_objects).toHaveLength(3);
  const reopened = receipt.reopened_objects!;

  await openProject(page, [...readFileSync(fixture)], "cut-frustum.3mf");
  const original = await expectFamilyArchive(page, project);
  expectCutArchive(await exportedGeometry(page, project), receipt.objects);
  for (const lane of lanes) {
    const archive = nativeReadback(project, lane, info.outputPath("native-control", lane));
    await expectFamilyArchive(page, archive, original.id);
    expectCutArchive(await exportedGeometry(page, archive), reopened);
  }

  await call(page, "cut", 0, 0, 5, { dowel });
  const live = await call<PublicScene>(page, "scene");
  expectFamilyScene(live, receipt.objects);
  writeFileSync(info.outputPath("ares-live-scene.json"), JSON.stringify(live));

  const bytes = await test.step("save the live cut through PlaterSession.saveProject", () =>
    call<number[]>(page, "saveProject"));
  const saved = info.outputPath("cut-saved.3mf");
  writeFileSync(saved, Uint8Array.from(bytes));
  expect(await call<PublicScene>(page, "scene")).toEqual(live);
  const { id, identifyIds } = await expectFamilyArchive(page, saved);
  expectCutArchive(await exportedGeometry(page, saved), receipt.objects);
  for (const lane of lanes) {
    const archive = nativeReadback(saved, lane, info.outputPath("native-readback", lane));
    await expectFamilyArchive(page, archive, id);
    expectCutArchive(await exportedGeometry(page, archive), reopened);
  }

  for (const [member, role] of ["upper", "lower", "pin"].entries()) {
    await test.step(`reopen and slice only the ${role} on plate 1`, async () => {
      const fresh = await context.newPage();
      try {
        await openProject(fresh, bytes, "cut-saved.3mf");
        expectFamilyScene(await call<PublicScene>(fresh, "scene"), reopened);
        if (member === 0) {
          const resaved = info.outputPath("cut-resaved.3mf");
          writeFileSync(resaved, Uint8Array.from(await call<number[]>(fresh, "saveProject")));
          await expectFamilyArchive(fresh, resaved, id);
          expectCutArchive(await exportedGeometry(fresh, resaved), reopened);
        }
        for (const other of [2, 1, 0]) if (other !== member) await call(fresh, "deleteObject", other);
        expectFamilyScene(await call<PublicScene>(fresh, "scene"), [reopened[member]]);
        const gcode = await call<string>(fresh, "slice", 1);
        writeFileSync(info.outputPath(`${role}.gcode`), gcode);
        const actual = normalize(gcode, "Ares");
        const skip = identifyIds.filter((_, index) => index !== member);
        const differences = lanes.map((lane) => ({
          lane,
          firstDifferentLine: firstDifferentLine(actual, nativeMember(saved, lane, info.outputPath(role, lane), skip)),
        }));
        writeFileSync(info.outputPath(`${role}-gcode-comparison.json`), JSON.stringify(differences));
        expect(differences, `ordered ${role} G-code matches each Native lane`).toEqual(
          lanes.map((lane) => ({ lane, firstDifferentLine: null })),
        );
      } finally {
        await fresh.close();
      }
    });
  }
});
