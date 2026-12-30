import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { normalize } from "./orcaGcode";
import { expectFamilyScene, familyArchive, lanes, nativeMember, nativeReadback } from "./planarCutDowelArchive";
import { expectCutArchive, exportedGeometry, indexedMeshSha1, meshSha1, type PublicScene } from "./planarCutOracle";
import { connectorAt, cutPlane, planeRequest, runCut, type CutRequest } from "./cutProbe";
import { expectPlugArchive } from "./planarCutPlugArchive";
import { orcaPlateReference } from "./platerOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
const connector = { center: [136.75, 135], radius: 1.5, depth: 1.5, radiusTolerance: 0.25, heightTolerance: 0.5 };
const second = { ...connector, center: [134.25, 137] };
const snaps = [connector, second];
const roles = ["upper", "lower"] as const;
const kinds = [
  ["ModelPart", "NegativeVolume"],
  ["ModelPart", "ModelPart"],
];

type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;
type ArchiveGeometry = Awaited<ReturnType<typeof exportedGeometry>>;
const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(([name, values]) => (window as unknown as { plater: Harness }).plater[name](...values), [
    method,
    args,
  ] as const) as Promise<T>;

function difference(reference: string, actual: string) {
  const left = reference.split("\n");
  const right = actual.split("\n");
  for (let index = 0; index < Math.max(left.length, right.length); index++) {
    if (left[index] !== right[index]) return index + 1;
  }
  return null;
}

async function expectSnapArchive(page: Page, path: string, retainedId?: string, connectors = [connector]) {
  const { kinds: partKinds, records, build: buildIds, instances } = await familyArchive(page, path);
  expect(partKinds).toEqual([
    ["normal_part", ...connectors.map(() => "negative_part")],
    ["normal_part", ...connectors.map(() => "normal_part")],
  ]);
  expect(records).toHaveLength(2);
  const id = records[0].identity.id;
  expect(id).toMatch(/^[1-9]\d*$/);
  if (retainedId !== undefined) expect(id).toBe(retainedId);
  expect(records).toEqual(
    ["1", "2"].map((ordinal) => ({
      ordinal,
      identity: { id, check_sum: "2", connectors_cnt: String(connectors.length) },
      connectors: connectors.map(({ radiusTolerance, heightTolerance }, index) => ({
        volume_id: String(index + 1),
        type: "2",
        r_tolerance: String(radiusTolerance),
        h_tolerance: String(heightTolerance),
      })),
    })),
  );
  expect(instances).toHaveLength(2);
  const identifyIds = buildIds.map(
    (objectId) =>
      instances.find((instance) => instance.objectId === objectId && instance.instanceId === "0")!.identifyId!,
  );
  expect(identifyIds).toEqual([expect.stringMatching(/^\d+$/), expect.stringMatching(/^\d+$/)]);
  expect(new Set(identifyIds).size).toBe(2);
  return { id, identifyIds };
}

function expectAssembly(scene: PublicScene, expectedKinds = kinds) {
  expect(scene.objects.map(({ volumes }) => volumes.map(({ type }) => type))).toEqual(expectedKinds);
  expect(scene.objects.map(({ instances }) => instances.length)).toEqual(expectedKinds.map(() => 1));
  expect(scene.plates.find(({ id }) => id === 1)?.instances).toEqual(
    scene.objects.map(({ instances }) => instances[0].id),
  );
}

function expectSceneGeometry(scene: PublicScene, geometry: ArchiveGeometry) {
  const close = (values: number[]) => values.map((value) => expect.closeTo(value, 6));
  expect(scene.objects).toHaveLength(geometry.length);
  for (const [index, { instances, volumes }] of scene.objects.entries()) {
    const reference = geometry[index];
    expect(instances[0].matrix).toEqual(close(reference.buildMatrix));
    expect(volumes).toHaveLength(reference.volumes.length);
    for (const [part, volume] of volumes.entries()) {
      const { positions, indices, matrix } = reference.volumes[part];
      expect(volume.matrix).toEqual(close(matrix));
      expect(meshSha1(scene, volume)).toBe(indexedMeshSha1(positions, indices));
    }
  }
}

let server: PreviewServer;
test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "planar-cut-snap-save-page");
  const options = {
    root,
    logLevel: "warn" as const,
    build: { outDir, emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 16_000 },
  };
  await build(options);
  server = await preview({ ...options, preview: { host: "127.0.0.1", port: 0 } });
});
test.afterAll(async () => server?.close());

async function open(page: Page, path: string) {
  await page.goto(server.resolvedUrls!.local[0]);
  await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
  await call(page, "load", [...readFileSync(path)], path.split("/").at(-1)!);
}

async function save(page: Page, path: string) {
  const bytes = await call<number[]>(page, "saveProject");
  expect(bytes.length).toBeGreaterThan(0);
  writeFileSync(path, Uint8Array.from(bytes));
  return path;
}

function requestFor(mode: "snap" | "two-snaps"): CutRequest {
  const plane = cutPlane();
  const items = mode === "snap" ? [connector] : snaps;
  return planeRequest({
    plane,
    connectors: items.map((value) =>
      connectorAt(plane, {
        type: "snap",
        style: "prism",
        shape: "circle",
        center: value.center as [number, number],
        radius: value.radius,
        height: value.depth,
        radius_tolerance: value.radiusTolerance,
        height_tolerance: value.heightTolerance,
      }),
    ),
    slice: false,
  });
}

function witness(info: TestInfo, mode: "snap" | "two-snaps" = "snap") {
  const probe = oraclePath(
    mode === "snap" ? "ARES_ORCA_CUT_PLANE_BIN" : "ARES_ORCA_CUT_PLANE_BIN",
    "Orca planar Snap probe",
    "tools/chain-probe/cut-plane.nix",
  );
  test.skip(probe === null, "Planar Snap probe was not provisioned");
  test.skip(
    lanes.some((lane) => orcaPlateReference(lane) === null),
    "Both OrcaSlicer references are required",
  );
  const { project, receipt } = runCut(probe!, fixture, requestFor(mode), info);
  expect(receipt).toMatchObject({ bed_z: 5, object_count: 2, volume_count: mode === "snap" ? 4 : 6 });
  expect(receipt.reopened_objects).toHaveLength(2);
  return { project, receipt, reopened: receipt.reopened_objects! };
}

test("Save Project round trips a live round Snap family", async ({ page, context }, info) => {
  const { project, receipt, reopened } = witness(info);
  const original = await expectSnapArchive(page, project);
  expectCutArchive(await exportedGeometry(page, project), receipt.objects);
  const references = new Map<string, string>();
  for (const lane of lanes) {
    const archive = nativeReadback(project, lane, info.outputPath("native-control", lane));
    const readback = await expectSnapArchive(page, archive, original.id);
    expectCutArchive(await exportedGeometry(page, archive), reopened);
    for (const [member, role] of roles.entries()) {
      const reference = nativeMember(project, lane, info.outputPath("native-reference", lane, role), [
        original.identifyIds[1 - member],
      ]);
      const resliced = nativeMember(archive, lane, info.outputPath("native-control-sliced", lane, role), [
        readback.identifyIds[1 - member],
      ]);
      expect(difference(reference, resliced), `${lane} Native control ${role} after resave`).toBeNull();
      if (lane === "seeded")
        expect(difference(references.get(`official/${role}`)!, reference), `Native lanes ${role}`).toBeNull();
      references.set(`${lane}/${role}`, reference);
    }
  }

  await open(page, fixture);
  await save(page, info.outputPath("uncut.3mf"));
  await call(page, "cut", 0, 0, 5, { plug: { ...connector, shape: "square", style: "frustum" } });
  const plug = await save(page, info.outputPath("plug-control.3mf"));
  await expectPlugArchive(page, plug);
  await open(page, fixture);
  await call(page, "cut", 0, 0, 5, { snap: connector });
  const live = await call<PublicScene>(page, "scene");
  expectAssembly(live);
  writeFileSync(info.outputPath("live-scene.json"), JSON.stringify(live));
  const saved = await test.step("save the live Snap family through PlaterSession.saveProject", () =>
    save(page, info.outputPath("snap-saved.3mf")));
  expect(await call<PublicScene>(page, "scene")).toEqual(live);
  const { id, identifyIds } = await expectSnapArchive(page, saved);
  expectSceneGeometry(live, await exportedGeometry(page, saved));

  const readbacks: ArchiveGeometry[] = [];
  for (const lane of lanes) {
    const archive = nativeReadback(saved, lane, info.outputPath("saved-readback", lane));
    await expectSnapArchive(page, archive, id);
    readbacks.push(await exportedGeometry(page, archive));
  }
  for (const [member, role] of roles.entries()) {
    await test.step(`reopen and slice only the ${role} on plate 1`, async () => {
      const fresh = await context.newPage();
      try {
        await open(fresh, saved);
        const scene = await call<PublicScene>(fresh, "scene");
        expectAssembly(scene);
        for (const geometry of readbacks) expectSceneGeometry(scene, geometry);
        if (member === 0) {
          writeFileSync(info.outputPath("reopened-scene.json"), JSON.stringify(scene));
          const resaved = await save(fresh, info.outputPath("snap-resaved.3mf"));
          expect(await call<PublicScene>(fresh, "scene")).toEqual(scene);
          await expectSnapArchive(fresh, resaved, id);
          expectSceneGeometry(scene, await exportedGeometry(fresh, resaved));
        }
        await call(fresh, "deleteObject", 1 - member);
        expectAssembly(await call<PublicScene>(fresh, "scene"), [kinds[member]]);
        const gcode = await call<string>(fresh, "slice", 1);
        writeFileSync(info.outputPath(`${role}.gcode`), gcode);
        const comparisons = lanes.map((lane) => {
          const reference = nativeMember(saved, lane, info.outputPath("saved-sliced", lane, role), [
            identifyIds[1 - member],
          ]);
          return {
            lane,
            nativeControlFirstDiff: difference(references.get(`${lane}/${role}`)!, reference),
            aresFirstDiff: difference(reference, normalize(gcode, "Ares")),
          };
        });
        writeFileSync(info.outputPath(`${role}-comparison.json`), JSON.stringify(comparisons));
        expect(comparisons).toEqual(lanes.map((lane) => ({ lane, nativeControlFirstDiff: null, aresFirstDiff: null })));
      } finally {
        await fresh.close();
      }
    });
  }
});

test("Save Project retains a reopened Native round Snap family", async ({ page }, info) => {
  const { project, reopened } = witness(info);
  const { id } = await expectSnapArchive(page, project);
  await open(page, project);
  const scene = await call<PublicScene>(page, "scene");
  expectFamilyScene(scene, reopened);
  writeFileSync(info.outputPath("imported-scene.json"), JSON.stringify(scene));
  const resaved = await test.step("save the reopened Native Snap family through PlaterSession.saveProject", () =>
    save(page, info.outputPath("native-resaved.3mf")));
  expect(await call<PublicScene>(page, "scene")).toEqual(scene);
  await expectSnapArchive(page, resaved, id);
  expectCutArchive(await exportedGeometry(page, resaved), reopened);
  for (const lane of lanes) {
    const archive = nativeReadback(resaved, lane, info.outputPath("native-resaved-readback", lane));
    await expectSnapArchive(page, archive, id);
    expectCutArchive(await exportedGeometry(page, archive), reopened);
  }
  await open(page, resaved);
  expectFamilyScene(await call<PublicScene>(page, "scene"), reopened);
});

test("Planar Cut saves two round Snaps in input order and slices each reopened half like Native", async ({
  page,
}, info) => {
  const { project, receipt, reopened } = witness(info, "two-snaps");
  const original = await expectSnapArchive(page, project, undefined, snaps);
  expectCutArchive(await exportedGeometry(page, project), receipt.objects);
  const references = roles.map((role, member) => {
    const skip = [original.identifyIds[1 - member]];
    const streams = lanes.map((lane) =>
      nativeMember(project, lane, info.outputPath("native-reference", lane, role), skip),
    );
    expect(difference(streams[0], streams[1]), `Native lanes agree for the ${role}`).toBeNull();
    return streams;
  });

  await open(page, fixture);
  await test.step("cut both round Snaps through PlaterSession.cut", () => call(page, "cut", 0, 0, 5, { snaps }));
  const live = await call<PublicScene>(page, "scene");
  expectFamilyScene(live, receipt.objects);
  const saved = await save(page, info.outputPath("snaps-saved.3mf"));
  expect(await call<PublicScene>(page, "scene")).toEqual(live);
  const { id, identifyIds } = await expectSnapArchive(page, saved, undefined, snaps);
  expectCutArchive(await exportedGeometry(page, saved), receipt.objects);
  const readbacks: ArchiveGeometry[] = [];
  for (const lane of lanes) {
    const archive = nativeReadback(saved, lane, info.outputPath("saved-readback", lane));
    await expectSnapArchive(page, archive, id, snaps);
    readbacks.push(await exportedGeometry(page, archive));
  }
  for (const [member, role] of roles.entries()) {
    await test.step(`reopen and slice only the ${role} on plate 1`, async () => {
      await open(page, saved);
      const scene = await call<PublicScene>(page, "scene");
      expectFamilyScene(scene, reopened);
      for (const geometry of readbacks) expectSceneGeometry(scene, geometry);
      await call(page, "deleteObject", 1 - member);
      expectFamilyScene(await call<PublicScene>(page, "scene"), [reopened[member]]);
      const gcode = await call<string>(page, "slice", 1);
      writeFileSync(info.outputPath(`${role}.gcode`), gcode);
      const actual = normalize(gcode, "Ares");
      const comparisons = lanes.map((lane, index) => {
        const native = nativeMember(saved, lane, info.outputPath("saved-sliced", lane, role), [
          identifyIds[1 - member],
        ]);
        return {
          lane,
          nativeFirstDiff: difference(references[member][index], native),
          aresFirstDiff: difference(native, actual),
        };
      });
      writeFileSync(info.outputPath(`${role}-comparison.json`), JSON.stringify(comparisons));
      expect(comparisons).toEqual(lanes.map((lane) => ({ lane, nativeFirstDiff: null, aresFirstDiff: null })));
    });
  }

  await open(page, saved);
  const scene = await call<PublicScene>(page, "scene");
  const resaved = await save(page, info.outputPath("snaps-resaved.3mf"));
  expect(await call<PublicScene>(page, "scene")).toEqual(scene);
  await expectSnapArchive(page, resaved, id, snaps);
  expectCutArchive(await exportedGeometry(page, resaved), reopened);
});

test("Save Project retains a reopened Native family with two round Snaps", async ({ page }, info) => {
  const { project, reopened } = witness(info, "two-snaps");
  const { id } = await expectSnapArchive(page, project, undefined, snaps);
  await open(page, project);
  const scene = await call<PublicScene>(page, "scene");
  expectFamilyScene(scene, reopened);
  const resaved = await test.step("resave both Native Snaps through PlaterSession.saveProject", () =>
    save(page, info.outputPath("native-snaps-resaved.3mf")));
  expect(await call<PublicScene>(page, "scene")).toEqual(scene);
  await expectSnapArchive(page, resaved, id, snaps);
  expectCutArchive(await exportedGeometry(page, resaved), reopened);
  for (const lane of lanes) {
    const archive = nativeReadback(resaved, lane, info.outputPath("native-snaps-resaved-readback", lane));
    await expectSnapArchive(page, archive, id, snaps);
    expectCutArchive(await exportedGeometry(page, archive), reopened);
  }
  await open(page, resaved);
  expectFamilyScene(await call<PublicScene>(page, "scene"), reopened);
});

test("Save Project retains distinct Snap tolerances at their volume ordinals", async ({ page }, info) => {
  const connectors = [connector, { ...second, radiusTolerance: 0.375, heightTolerance: 0.75 }];
  await open(page, fixture);
  await call(page, "cut", 0, 0, 5, { snaps: connectors });
  const saved = await save(page, info.outputPath("distinct-snaps.3mf"));
  const { id } = await expectSnapArchive(page, saved, undefined, connectors);
  await open(page, saved);
  const scene = await call<PublicScene>(page, "scene");
  const resaved = await save(page, info.outputPath("distinct-snaps-resaved.3mf"));
  expect(await call<PublicScene>(page, "scene")).toEqual(scene);
  await expectSnapArchive(page, resaved, id, connectors);
  expectSceneGeometry(scene, await exportedGeometry(page, resaved));
});

for (const { name, options, diagnostic } of [
  { name: "an empty Snap list", options: { snaps: [] }, diagnostic: /exactly two snaps/i },
  { name: "a singleton Snap list", options: { snaps: [connector] }, diagnostic: /exactly two snaps/i },
  {
    name: "a list of three Snaps",
    options: { snaps: [...snaps, { ...connector, center: [138, 139] }] },
    diagnostic: /exactly two snaps/i,
  },
  {
    name: "a Snap pair with an invalid second radius",
    options: { snaps: [connector, { ...second, radius: 0 }] },
    diagnostic: /positive radius and depth/i,
  },
  {
    name: "a Snap pair combined with a single Snap",
    options: { snap: connector, snaps },
    diagnostic: /\bsnap and snaps are mutually exclusive\b/i,
  },
]) {
  test(`Planar Cut rejects ${name} without changing the scene`, async ({ page }) => {
    await open(page, fixture);
    const before = await call<PublicScene>(page, "scene");
    const error: unknown = await call(page, "cut", 0, 0, 5, options).then(
      () => null,
      (failure: unknown) => failure,
    );
    expect(await call<PublicScene>(page, "scene")).toEqual(before);
    expect(String(error)).toMatch(diagnostic);
  });
}
