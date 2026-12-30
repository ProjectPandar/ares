import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type { CutPlug } from "@ares-slicer/wasm";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { normalize } from "./orcaGcode";
import { expectFamilyScene, lanes, nativeMember, nativeReadback } from "./planarCutDowelArchive";
import { expectCutArchive, exportedGeometry, type PublicScene } from "./planarCutOracle";
import { connectorAt, cutPlane, planeRequest, runCut, type CutRequest } from "./cutProbe";
import { expectPlugArchive } from "./planarCutPlugArchive";
import { orcaPlateReference } from "./platerOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
const plug = { center: [136.75, 135], radius: 1.5, depth: 1.5, radiusTolerance: 0.25, heightTolerance: 0.5 };
const squarePrism: CutPlug = { ...plug, center: [136.75, 135], style: "prism", shape: "square" };
const secondPrism: CutPlug = { ...squarePrism, center: [133.75, 138] };
function plugRequest(style: "prism" | "frustum", two = false): CutRequest {
  const plane = cutPlane();
  const entry = (value: CutPlug) =>
    connectorAt(plane, {
      type: "plug",
      style,
      shape: "square",
      center: value.center as [number, number],
      radius: value.radius,
      height: value.depth,
      radius_tolerance: value.radiusTolerance,
      height_tolerance: value.heightTolerance,
    });
  return planeRequest({
    plane,
    connectors: two ? [entry(squarePrism), entry(secondPrism)] : [entry(squarePrism)],
    slice: false,
  });
}
const members = ["upper", "lower"] as const;
type Style = "prism" | "frustum";
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;

const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(([name, values]) => (window as unknown as { plater: Harness }).plater[name](...values), [
    method,
    args,
  ] as const) as Promise<T>;

function firstDifferentLine(a: string, b: string) {
  const left = a.split("\n");
  const right = b.split("\n");
  for (let i = 0; i < Math.max(left.length, right.length); i++) {
    if (left[i] !== right[i]) return i + 1;
  }
  return null;
}

let server: PreviewServer;
test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "planar-cut-plug-save-page");
  await build({
    root,
    logLevel: "warn",
    build: { outDir, emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 16_000 },
  });
  server = await preview({ root, logLevel: "warn", build: { outDir }, preview: { host: "127.0.0.1", port: 0 } });
});
test.afterAll(async () => server?.close());

async function open(page: Page, bytes: number[], filename: string) {
  await page.goto(server.resolvedUrls!.local[0]);
  await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
  await call(page, "load", bytes, filename);
}

function witness(style: Style, info: TestInfo) {
  const probe = oraclePath("ARES_ORCA_CUT_PLANE_BIN", "Orca Cut chain probe", "tools/chain-probe/cut-plane.nix");
  test.skip(probe === null, "Planar plug probe was not provisioned");
  const result = runCut(probe!, fixture, plugRequest(style), info);
  expect(result.receipt).toMatchObject({ bed_z: 5, object_count: 2, volume_count: 4 });
  expect(result.receipt.reopened_objects).toHaveLength(2);
  return { ...result, reopened: result.receipt.reopened_objects! };
}

for (const style of ["prism", "frustum"] as const) {
  test(`Save Project round trips a live square ${style} Plug family`, async ({ page, context }, info) => {
    test.skip(
      lanes.some((lane) => orcaPlateReference(lane) === null),
      "Both OrcaSlicer references are required",
    );
    const { project, receipt, reopened } = witness(style, info);
    await open(page, [...readFileSync(fixture)], "cut-frustum.3mf");
    const uncut = await call<number[]>(page, "saveProject");
    expect(uncut.length).toBeGreaterThan(0);
    writeFileSync(info.outputPath("uncut.3mf"), Uint8Array.from(uncut));
    const original = await expectPlugArchive(page, project);
    expectCutArchive(await exportedGeometry(page, project), receipt.objects);

    const references = new Map<string, string>();
    const nativeReceipts = [];
    for (const lane of lanes) {
      const archive = nativeReadback(project, lane, info.outputPath("native-control", lane));
      const readback = await expectPlugArchive(page, archive, original.id);
      expectCutArchive(await exportedGeometry(page, archive), reopened);
      for (const [member, role] of members.entries()) {
        const reference = nativeMember(project, lane, info.outputPath("native-reference", lane, role), [
          original.identifyIds[1 - member],
        ]);
        const resliced = nativeMember(archive, lane, info.outputPath("native-control-sliced", lane, role), [
          readback.identifyIds[1 - member],
        ]);
        const first = firstDifferentLine(reference, resliced);
        expect(first, `${lane} reopened Native ${role}`).toBeNull();
        const official = references.get(`official/${role}`);
        if (official !== undefined)
          expect(firstDifferentLine(reference, official), `${role} Native lanes agree`).toBeNull();
        references.set(`${lane}/${role}`, reference);
        nativeReceipts.push({ lane, role, lines: reference.split("\n").length, firstDifferentLine: first });
      }
    }
    writeFileSync(info.outputPath("native-reference-lanes.json"), JSON.stringify(nativeReceipts));

    await call(page, "cut", 0, 0, 5, { plug: { ...plug, style, shape: "square" } });
    const live = await call<PublicScene>(page, "scene");
    expectFamilyScene(live, receipt.objects);
    writeFileSync(info.outputPath("live-scene.json"), JSON.stringify(live));
    const bytes = await test.step("save the live Plug family through PlaterSession.saveProject", () =>
      call<number[]>(page, "saveProject"));
    const saved = info.outputPath("cut-saved.3mf");
    writeFileSync(saved, Uint8Array.from(bytes));
    expect(await call<PublicScene>(page, "scene")).toEqual(live);
    const { id, identifyIds } = await expectPlugArchive(page, saved);
    expectCutArchive(await exportedGeometry(page, saved), receipt.objects);
    for (const lane of lanes) {
      const archive = nativeReadback(saved, lane, info.outputPath("native-readback", lane));
      await expectPlugArchive(page, archive, id);
      expectCutArchive(await exportedGeometry(page, archive), reopened);
    }

    for (const [member, role] of members.entries()) {
      await test.step(`reopen and slice plate 1 with only the ${role}`, async () => {
        const fresh = await context.newPage();
        try {
          await open(fresh, bytes, "cut-saved.3mf");
          const scene = await call<PublicScene>(fresh, "scene");
          expectFamilyScene(scene, reopened);
          if (member === 0) {
            const resaved = info.outputPath("cut-resaved.3mf");
            writeFileSync(resaved, Uint8Array.from(await call<number[]>(fresh, "saveProject")));
            expect(await call<PublicScene>(fresh, "scene")).toEqual(scene);
            await expectPlugArchive(fresh, resaved, id);
            expectCutArchive(await exportedGeometry(fresh, resaved), reopened);
          }
          await call(fresh, "deleteObject", 1 - member);
          expectFamilyScene(await call<PublicScene>(fresh, "scene"), [reopened[member]]);
          const gcode = await call<string>(fresh, "slice", 1);
          writeFileSync(info.outputPath(`${role}.gcode`), gcode);
          const actual = normalize(gcode, "Ares");
          const differences = lanes.map((lane) => {
            const native = nativeMember(saved, lane, info.outputPath("saved-sliced", lane, role), [
              identifyIds[1 - member],
            ]);
            expect(
              firstDifferentLine(native, references.get(`${lane}/${role}`)!),
              `${lane} saved vs Native control`,
            ).toBeNull();
            return { lane, firstDifferentLine: firstDifferentLine(actual, native) };
          });
          writeFileSync(info.outputPath(`${role}-gcode-comparison.json`), JSON.stringify(differences));
          expect(differences).toEqual(lanes.map((lane) => ({ lane, firstDifferentLine: null })));
        } finally {
          await fresh.close();
        }
      });
    }
  });

  test(`Save Project retains a reopened Native square ${style} Plug family`, async ({ page }, info) => {
    const { project, reopened } = witness(style, info);
    await open(page, [...readFileSync(project)], "native-cut.3mf");
    const { id } = await expectPlugArchive(page, project);
    const scene = await call<PublicScene>(page, "scene");
    expectFamilyScene(scene, reopened);
    writeFileSync(info.outputPath("imported-scene.json"), JSON.stringify(scene));
    const resaved = await test.step("save the reopened Native Plug family through PlaterSession.saveProject", () =>
      call<number[]>(page, "saveProject"));
    const path = info.outputPath("native-resaved.3mf");
    writeFileSync(path, Uint8Array.from(resaved));
    expect(await call<PublicScene>(page, "scene")).toEqual(scene);
    await expectPlugArchive(page, path, id);
    expectCutArchive(await exportedGeometry(page, path), reopened);
    await open(page, resaved, "native-resaved.3mf");
    expectFamilyScene(await call<PublicScene>(page, "scene"), reopened);
  });
}

test("Planar Cut round trips two square prism Plugs in input order", async ({ page }, info) => {
  const probe = oraclePath("ARES_ORCA_CUT_PLANE_BIN", "Orca planar Plug list probe", "tools/chain-probe/cut-plane.nix");
  test.skip(probe === null, "Planar Plug list probe was not provisioned");
  test.skip(
    lanes.some((lane) => orcaPlateReference(lane) === null),
    "Both OrcaSlicer references are required",
  );

  const { project, receipt } = runCut(probe!, fixture, plugRequest("prism", true), info);
  expect(receipt).toMatchObject({ bed_z: 5, object_count: 2, volume_count: 6 });
  const reopened = receipt.reopened_objects!;
  expect(reopened).toHaveLength(2);
  await open(page, [...readFileSync(fixture)], "cut-frustum.3mf");
  const original = await expectPlugArchive(page, project, undefined, 2);
  expectCutArchive(await exportedGeometry(page, project), receipt.objects);
  const references = new Map<string, string>();
  for (const [member, role] of members.entries()) {
    for (const lane of lanes) {
      const gcode = nativeMember(project, lane, info.outputPath("native-reference", lane, role), [
        original.identifyIds[1 - member],
      ]);
      references.set(`${lane}/${role}`, gcode);
    }
    expect(firstDifferentLine(references.get(`official/${role}`)!, references.get(`seeded/${role}`)!)).toBeNull();
  }

  await test.step("cut both Plugs through PlaterSession.cut", () =>
    call(page, "cut", 0, 0, 5, { plugs: [squarePrism, secondPrism] }));
  const live = await call<PublicScene>(page, "scene");
  expectFamilyScene(live, receipt.objects);
  const bytes = await call<number[]>(page, "saveProject");
  expect(await call<PublicScene>(page, "scene")).toEqual(live);
  const saved = info.outputPath("cut-saved.3mf");
  writeFileSync(saved, Uint8Array.from(bytes));
  const { id, identifyIds } = await expectPlugArchive(page, saved, undefined, 2);
  expectCutArchive(await exportedGeometry(page, saved), receipt.objects);

  for (const [member, role] of members.entries()) {
    await test.step(`reopen and slice plate 1 with only the ${role}`, async () => {
      await open(page, bytes, "cut-saved.3mf");
      expectFamilyScene(await call<PublicScene>(page, "scene"), reopened);
      await call(page, "deleteObject", 1 - member);
      expectFamilyScene(await call<PublicScene>(page, "scene"), [reopened[member]]);
      const gcode = await call<string>(page, "slice", 1);
      writeFileSync(info.outputPath(`${role}.gcode`), gcode);
      const actual = normalize(gcode, "Ares");
      for (const lane of lanes) {
        const native = nativeMember(saved, lane, info.outputPath("saved-sliced", lane, role), [
          identifyIds[1 - member],
        ]);
        expect(
          firstDifferentLine(native, references.get(`${lane}/${role}`)!),
          `${lane} ${role} saved vs Native control`,
        ).toBeNull();
        expect(firstDifferentLine(actual, native), `${role} Ares vs ${lane} from the same saved archive`).toBeNull();
      }
    });
  }

  for (const { input, filename, identity } of [
    { input: bytes, filename: "ares", identity: id },
    { input: [...readFileSync(project)], filename: "orca", identity: original.id },
  ]) {
    await open(page, input, `${filename}-cut.3mf`);
    const scene = await call<PublicScene>(page, "scene");
    expectFamilyScene(scene, reopened);
    const resaved = info.outputPath(`${filename}-resaved.3mf`);
    writeFileSync(resaved, Uint8Array.from(await call<number[]>(page, "saveProject")));
    expect(await call<PublicScene>(page, "scene")).toEqual(scene);
    await expectPlugArchive(page, resaved, identity, 2);
    expectCutArchive(await exportedGeometry(page, resaved), reopened);
  }
});

for (const { name, plugs, diagnostic } of [
  { name: "an empty Plug list", plugs: [], diagnostic: /at least one plug/i },
  {
    name: "Plugs with different shapes",
    plugs: [squarePrism, { ...secondPrism, shape: "circle" }],
    diagnostic: /same shape and style/i,
  },
  {
    name: "Plugs with different styles",
    plugs: [squarePrism, { ...secondPrism, style: "frustum" }],
    diagnostic: /same shape and style/i,
  },
] satisfies { name: string; plugs: CutPlug[]; diagnostic: RegExp }[]) {
  test(`Planar Cut rejects ${name} without changing the scene`, async ({ page }) => {
    await open(page, [...readFileSync(fixture)], "cut-frustum.3mf");
    const before = await call<PublicScene>(page, "scene");
    const error: unknown = await call(page, "cut", 0, 0, 5, { plugs }).then(
      () => null,
      (failure: unknown) => failure,
    );
    expect(await call<PublicScene>(page, "scene")).toEqual(before);
    expect(String(error)).toMatch(diagnostic);
  });
}
