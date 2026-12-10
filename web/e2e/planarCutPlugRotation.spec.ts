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
const plug = {
  center: [136.75, 135],
  radius: 1.5,
  depth: 1.5,
  radiusTolerance: 0.25,
  heightTolerance: 0.5,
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

function rotationInput(info: TestInfo, angle: number) {
  const input = info.outputPath(`square-plug-rotation-${angle}.json`);
  writeFileSync(
    input,
    JSON.stringify({
      name: `square-plug-rotation-${angle}`,
      bed_z: 5,
      connectors: [
        {
          type: "Plug",
          style: "Prism",
          shape: "Square",
          center: [136.75, 135],
          radius: plug.radius,
          height: plug.depth,
          radius_tolerance: plug.radiusTolerance,
          height_tolerance: plug.heightTolerance,
          z_angle: (angle * Math.PI) / 180,
        },
      ],
    }),
  );
  return input;
}

let server: PreviewServer;
test.beforeAll(async () => {
  const outDir = `${test.info().project.outputDir}/planar-cut-plug-rotation-page`;
  await build({
    root,
    logLevel: "warn",
    build: { outDir, emptyOutDir: true, target: "es2022" },
  });
  server = await preview({
    root,
    logLevel: "warn",
    build: { outDir },
    preview: { host: "127.0.0.1", port: 0 },
  });
});
test.afterAll(async () => server?.close());

test("Planar Cut square Prism Plug rotation preserves the control and 45 degree witness", async ({ page }, info) => {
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
  await expect(page.getByTestId("ready")).toHaveText("ready", {
    timeout: 60_000,
  });
  for (const angle of [0, 45]) {
    const { receipt, project } = nativeCut(
      probe!,
      fixture,
      `square-plug-rotation-${angle}`,
      info,
      rotationInput(info, angle),
    );
    expect(receipt).toMatchObject({
      schema: 10,
      bed_z: 5,
      object_count: 2,
      volume_count: 4,
    });
    await call(page, "load", [...readFileSync(project)], `native-rotation-${angle}.3mf`);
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
          info.outputPath("native-reference", String(angle), lane, role),
          identifyIds.filter((_, index) => index !== member),
        ),
      ),
    );

    await call(page, "load", [...readFileSync(fixture)], "cut-frustum.3mf");
    await call(page, "cut", 0, 0, 5, {
      connectors: [
        {
          kind: "plug",
          value: { ...plug, style: "prism", shape: "square", zAngle: angle },
        },
      ],
    });
    expectCutScene(await call<PublicScene>(page, "scene"), receipt.objects);
    const saved = info.outputPath(`square-plug-rotation-${angle}-saved.3mf`);
    writeFileSync(saved, Uint8Array.from(await call<number[]>(page, "saveProject")));
    expectCutArchive(await exportedGeometry(page, saved), receipt.objects);
    const savedArchive = await familyArchive(page, saved);
    expect(savedArchive.records.map(({ connectors }) => connectors)).toEqual(
      nativeArchive.records.map(({ connectors }) => connectors),
    );

    await call(page, "load", [...readFileSync(saved)], `square-plug-rotation-${angle}-saved.3mf`);
    expectCutScene(await call<PublicScene>(page, "scene"), receipt.objects);
    for (const [member, role] of members.entries()) {
      await call(page, "load", [...readFileSync(saved)], `square-plug-rotation-${angle}-saved.3mf`);
      await call(page, "deleteObject", 1 - member);
      const actual = normalize(await call<string>(page, "slice", 1), "Ares");
      expect(
        references[member].map((expected, index) => ({
          lane: lanes[index],
          firstDifferentLine: firstDifferentLine(actual, expected),
        })),
      ).toEqual(lanes.map((lane) => ({ lane, firstDifferentLine: null })));
      writeFileSync(info.outputPath(`square-plug-rotation-${angle}-${role}.gcode`), actual);
    }
  }
});
