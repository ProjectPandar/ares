import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type { CutDowel } from "@ares-slicer/wasm";
import { expect, type Page } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { normalize } from "./orcaGcode";
import { expectFamilyArchive, expectFamilyScene, lanes, nativeMember, nativeReadback } from "./planarCutDowelArchive";
import { expectCutArchive, exportedGeometry, type PublicScene } from "./planarCutOracle";
import { planeRequest, runCut } from "./cutProbe";
import { orcaPlateReference } from "./platerOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
const cube = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-dowel-cube.3mf", import.meta.url));
const dowel: CutDowel = {
  center: [136.75, 135],
  radius: 1.5,
  depthPerSide: 1.5,
  radiusTolerance: 0.25,
  heightTolerance: 0.5,
};
const secondDowel: CutDowel = { ...dowel, center: [133.75, 138] };
const connectorFor = (
  item: CutDowel,
  angle = 0,
  radiusTolerance = item.radiusTolerance,
  heightTolerance = item.heightTolerance,
) => ({
  type: "dowel" as const,
  style: "prism" as const,
  shape: "square" as const,
  position: [item.center[0] - 135.5, item.center[1] - 136, -1] as [number, number, number],
  radius: item.radius,
  height: item.depthPerSide,
  radius_tolerance: radiusTolerance,
  height_tolerance: heightTolerance,
  z_angle: angle,
});
const requestFor = (items: CutDowel[]) =>
  planeRequest({
    plane: { center: [135.5, 136, 5], rotation_degrees: [0, 0, 0] },
    connectors: items.map((item) => connectorFor(item)),
  });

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
  const probe = oraclePath("ARES_ORCA_CUT_PLANE_BIN", "Orca Cut chain probe", "tools/chain-probe/cut-plane.nix");
  test.skip(probe === null, "Planar dowel probe was not provisioned");
  test.skip(
    lanes.some((lane) => orcaPlateReference(lane) === null),
    "Both OrcaSlicer references are required",
  );
  const { project, receipt } = runCut(probe!, fixture, requestFor([dowel]), info);
  expect(receipt).toMatchObject({ schema: 10, bed_z: 5, object_count: 3, volume_count: 5 });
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

for (const { title, mode: _mode, connectors } of [
  { title: "Planar Cut round trips one square Dowel on a cube", mode: "dowel-one", connectors: [dowel] },
  {
    title: "Planar Cut round trips two square Dowels in input order",
    mode: "dowel-two",
    connectors: [dowel, secondDowel],
  },
]) {
  test(title, async ({ page }, info) => {
    const probe = oraclePath("ARES_ORCA_CUT_PLANE_BIN", "Orca Dowel list probe", "tools/chain-probe/cut-plane.nix");
    test.skip(probe === null, "Planar Dowel list probe was not provisioned");
    test.skip(
      lanes.some((lane) => orcaPlateReference(lane) === null),
      "Both OrcaSlicer references are required",
    );

    const roles = ["upper", "lower", ...connectors.map((_, index) => `pin-${index + 1}`)];
    const { project, receipt } = runCut(probe!, cube, requestFor(connectors), info);
    expect(receipt).toMatchObject({ bed_z: 5, object_count: roles.length, volume_count: 2 + 3 * connectors.length });
    const reopened = receipt.reopened_objects!;
    expect(reopened).toHaveLength(roles.length);
    await openProject(page, [...readFileSync(cube)], "cut-dowel-cube.3mf");
    const original = await expectFamilyArchive(page, project, undefined, connectors);
    expectCutArchive(await exportedGeometry(page, project), receipt.objects);

    const references = roles.map((role, index) => {
      const skip = original.identifyIds.filter((_, member) => member !== index);
      const [official, seeded] = lanes.map((lane) =>
        nativeMember(project, lane, info.outputPath("native-reference", lane, role), skip),
      );
      expect(firstDifferentLine(official, seeded), `${role} Native lanes agree`).toBeNull();
      return official;
    });

    await test.step("cut through PlaterSession.cut", () =>
      call(page, "cut", 0, 0, 5, connectors.length === 1 ? { dowel } : { dowels: connectors }));
    const live = await call<PublicScene>(page, "scene");
    expectFamilyScene(live, receipt.objects);
    const bytes = await call<number[]>(page, "saveProject");
    expect(await call<PublicScene>(page, "scene")).toEqual(live);
    const saved = info.outputPath("cut-saved.3mf");
    writeFileSync(saved, Uint8Array.from(bytes));
    const { id, identifyIds } = await expectFamilyArchive(page, saved, undefined, connectors);
    expectCutArchive(await exportedGeometry(page, saved), receipt.objects);
    for (const lane of lanes) {
      const archive = nativeReadback(saved, lane, info.outputPath("native-readback", lane));
      await expectFamilyArchive(page, archive, id, connectors);
      expectCutArchive(await exportedGeometry(page, archive), reopened);
    }

    for (const { input, name, identity } of [
      { input: bytes, name: "ares", identity: id },
      { input: [...readFileSync(project)], name: "orca", identity: original.id },
    ]) {
      await openProject(page, input, `${name}-cut.3mf`);
      const scene = await call<PublicScene>(page, "scene");
      expectFamilyScene(scene, reopened);
      const resaved = info.outputPath(`${name}-resaved.3mf`);
      writeFileSync(resaved, Uint8Array.from(await call<number[]>(page, "saveProject")));
      expect(await call<PublicScene>(page, "scene")).toEqual(scene);
      await expectFamilyArchive(page, resaved, identity, connectors);
      expectCutArchive(await exportedGeometry(page, resaved), reopened);
    }

    for (const [index, role] of roles.entries()) {
      await test.step(`reopen and slice only ${role}`, async () => {
        await openProject(page, bytes, "cut-saved.3mf");
        for (let other = roles.length - 1; other >= 0; other--) {
          if (other !== index) await call(page, "deleteObject", other);
        }
        expectFamilyScene(await call<PublicScene>(page, "scene"), [reopened[index]]);
        const gcode = await call<string>(page, "slice", 1);
        writeFileSync(info.outputPath(`${role}.gcode`), gcode);
        const actual = normalize(gcode, "Ares");
        const skip = identifyIds.filter((_, member) => member !== index);
        for (const lane of lanes) {
          const native = nativeMember(saved, lane, info.outputPath("saved-sliced", lane, role), skip);
          expect(firstDifferentLine(native, references[index]), `${lane} saved vs Native ${role}`).toBeNull();
          expect(firstDifferentLine(actual, native), `Ares vs ${lane} ${role}`).toBeNull();
        }
      });
    }
  });
}

test("Save Project retains each Dowel's tolerances on its two holes and pin", async ({ page }, info) => {
  const dowels = [dowel, { ...secondDowel, radiusTolerance: 0.375, heightTolerance: 0.75 }];
  await openProject(page, [...readFileSync(cube)], "cut-dowel-cube.3mf");
  await call(page, "cut", 0, 0, 5, { dowels });
  const first = await call<number[]>(page, "saveProject");
  const saved = info.outputPath("cut-saved.3mf");
  writeFileSync(saved, Uint8Array.from(first));
  const { id } = await expectFamilyArchive(page, saved, undefined, dowels);
  await openProject(page, first, "cut-saved.3mf");
  const resaved = info.outputPath("cut-resaved.3mf");
  writeFileSync(resaved, Uint8Array.from(await call<number[]>(page, "saveProject")));
  await expectFamilyArchive(page, resaved, id, dowels);
});

for (const { name, options, diagnostic } of [
  { name: "an empty Dowel list", options: { dowels: [] }, diagnostic: /exactly two dowels/i },
  { name: "a singleton Dowel list", options: { dowels: [dowel] }, diagnostic: /exactly two dowels/i },
  {
    name: "a list of three Dowels",
    options: { dowels: [dowel, secondDowel, { ...dowel, center: [138, 139] }] },
    diagnostic: /exactly two dowels/i,
  },
  {
    name: "a Dowel pair with a zero radius",
    options: { dowels: [dowel, { ...secondDowel, radius: 0 }] },
    diagnostic: /positive radius and depth/i,
  },
  {
    name: "a Dowel pair combined with a single Dowel",
    options: { dowel, dowels: [dowel, secondDowel] },
    diagnostic: /mutually exclusive|expected one of dowel/i,
  },
]) {
  test(`Planar Cut rejects ${name} without changing the scene`, async ({ page }) => {
    await openProject(page, [...readFileSync(cube)], "cut-dowel-cube.3mf");
    const before = await call<PublicScene>(page, "scene");
    const error: unknown = await call(page, "cut", 0, 0, 5, options).then(
      () => null,
      (failure: unknown) => failure,
    );
    expect(await call<PublicScene>(page, "scene")).toEqual(before);
    expect(String(error)).toMatch(diagnostic);
  });
}
