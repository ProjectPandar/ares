import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import type { Page, TestInfo } from "@playwright/test";
import { expect } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { normalize } from "./orcaGcode";
import { familyArchive, lanes, nativeMember } from "./planarCutDowelArchive";
import { expectCutArchive, expectCutScene, exportedGeometry, nativeCut, type PublicScene } from "./planarCutOracle";
import { orcaPlateReference } from "./platerOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
const baseDowel = {
  center: [136.75, 135],
  radius: 1.5,
  depthPerSide: 1.5,
  radiusTolerance: 0.25,
  heightTolerance: 0.5,
};
const members = ["upper", "lower", "pin"] as const;
const shapes = ["Square", "Circle", "Hexagon", "Triangle"] as const;
type PublicShape = (typeof shapes)[number] | undefined;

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

function nativeInput(info: TestInfo, shape: (typeof shapes)[number]) {
  const input = info.outputPath(`horizontal-dowel-${shape}.json`);
  writeFileSync(
    input,
    JSON.stringify({
      name: `horizontal-dowel-${shape.toLowerCase()}`,
      bed_z: 5,
      connectors: [
        {
          type: "Dowel",
          style: "Prism",
          shape,
          center: baseDowel.center,
          radius: baseDowel.radius,
          height: baseDowel.depthPerSide,
          radius_tolerance: baseDowel.radiusTolerance,
          height_tolerance: baseDowel.heightTolerance,
          z_angle: 0,
        },
      ],
    }),
  );
  return input;
}

function publicDowel(shape: PublicShape) {
  return shape === undefined ? { ...baseDowel } : { ...baseDowel, shape: shape.toLowerCase() };
}

let server: PreviewServer;
test.beforeAll(async () => {
  const outDir = `${test.info().project.outputDir}/planar-cut-horizontal-dowel-shapes-page`;
  await build({ root, logLevel: "warn", build: { outDir, emptyOutDir: true, target: "es2022" } });
  server = await preview({ root, logLevel: "warn", build: { outDir }, preview: { host: "127.0.0.1", port: 0 } });
});
test.afterAll(async () => server?.close());

test("Planar Cut horizontal Dowel shapes preserve profiles and the pin", async ({ page }, info) => {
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

  await page.goto(server.resolvedUrls!.local[0]);
  await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
  for (const shape of [...shapes, undefined] as const) {
    const nativeShape = shape ?? "Square";
    const { receipt, project } = nativeCut(
      probe!,
      fixture,
      `horizontal-dowel-${nativeShape.toLowerCase()}`,
      info,
      nativeInput(info, nativeShape),
    );
    expect(receipt).toMatchObject({ schema: 10, bed_z: 5, object_count: 3, volume_count: 5 });
    const reopened = receipt.reopened_objects!;
    expect(reopened).toHaveLength(3);

    await call(page, "load", [...readFileSync(project)], `native-${nativeShape}.3mf`);
    const nativeArchive = await familyArchive(page, project);
    const identifyIds = nativeArchive.build.map(
      (objectId) =>
        nativeArchive.instances.find((instance) => instance.objectId === objectId && instance.instanceId === "0")!
          .identifyId!,
    );
    const references = members.map((role, member) =>
      lanes.map((lane) =>
        nativeMember(
          project,
          lane,
          info.outputPath("native-reference", shape?.toLowerCase() ?? "absent", lane, role),
          identifyIds.filter((_, index) => index !== member),
        ),
      ),
    );

    await call(page, "load", [...readFileSync(fixture)], "cut-frustum.3mf");
    await call(page, "cut", 0, 0, 5, { dowel: publicDowel(shape) });
    expectCutScene(await call<PublicScene>(page, "scene"), receipt.objects);
    const saved = info.outputPath(`horizontal-dowel-${shape?.toLowerCase() ?? "absent"}-saved.3mf`);
    writeFileSync(saved, Uint8Array.from(await call<number[]>(page, "saveProject")));
    expectCutArchive(await exportedGeometry(page, saved), receipt.objects);
    const savedArchive = await familyArchive(page, saved);
    expect(savedArchive.records.map(({ connectors }) => connectors)).toEqual(
      nativeArchive.records.map(({ connectors }) => connectors),
    );

    await call(page, "load", [...readFileSync(saved)], "saved.3mf");
    expectCutScene(await call<PublicScene>(page, "scene"), reopened);
    for (const [member, role] of members.entries()) {
      await call(page, "load", [...readFileSync(saved)], "saved.3mf");
      for (const other of [2, 1, 0]) if (other !== member) await call(page, "deleteObject", other);
      const actual = normalize(await call<string>(page, "slice", 1), "Ares");
      expect(
        references[member].map((expected, index) => ({
          lane: lanes[index],
          firstDifferentLine: firstDifferentLine(actual, expected),
        })),
      ).toEqual(lanes.map((lane) => ({ lane, firstDifferentLine: null })));
      writeFileSync(info.outputPath(`horizontal-dowel-${shape?.toLowerCase() ?? "absent"}-${role}.gcode`), actual);
    }
  }
});
