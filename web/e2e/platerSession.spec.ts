import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { build, preview } from "vite";
import { test } from "./failureDiagnostics";
import { normalize, WINDOW_AMS_COUNTS } from "./orcaGcode";
import { prismProject } from "./prismProject";
import { systemPresetCatalog } from "./systemPresetCatalog";
import { aboutZ, guiExport, matrix, oracleRun, orcaPlate, type OraclePlate } from "./platerOracle";
import { setConfigLine } from "./selectedPresetLines";

const web = fileURLToPath(new URL("../", import.meta.url));
const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const artifacts = fileURLToPath(new URL("../../target/web-e2e/plater-session/", import.meta.url));
// Ender-3 (220 mm bed), cube10 objects 2 and 3 on plates 1 and 2, per-plate custom G-codes.
const FIXTURE = "tests/parity/custom-gcode-overview/two-plates.3mf";
const CUBE = "tests/parity/orca_cli_ender3.3mf";
/** `PartPlateList::plate_stride_x`: the bed width and its 1/5 gap (`PartPlate.cpp:4836-4842`). */
const STRIDE = 220 * 1.2;

type Instance = { id: [number, number, number]; printable: boolean; matrix: number[] };
type Layout = {
  objects: { instances: Instance[] }[];
  plates: { id: number; origin: [number, number]; instances: [number, number, number][] }[];
  wipeTower: [number[], number[]];
  plateInfoNotices?: string[];
};
type Plater = Record<string, (...args: unknown[]) => Promise<unknown>>;

const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(
    ([name, values]) => (window as unknown as { plater: Plater }).plater[name as string](...(values as unknown[])),
    [method, args] as const,
  ) as Promise<T>;

/** Plates with `-0` origin coordinates (row 0 of `compute_origin`'s `-row * stride`) as `0`. */
const platesOf = ({ plates: list }: Layout) =>
  list.map(({ origin, ...plate }) => ({ ...plate, origin: origin.map((value) => value + 0) }));

/** `orcaPlate` of the first plate with the empty AMS tables the window holds for a project without counts. */
function windowPlate(project: string, leg: "official" | "seeded") {
  const lines = orcaPlate(project, 1, leg)?.split("\n");
  if (!lines) return null;
  setConfigLine(lines, "extruder_ams_count", WINDOW_AMS_COUNTS);
  return lines.join("\n");
}

function expectMatrix(actual: readonly number[], expected: readonly number[]) {
  expect(actual.length).toBe(16);
  actual.forEach((value, index) =>
    expect(Math.abs(value - expected[index]), `matrix[${index}] ${value} vs ${expected[index]}`).toBeLessThan(1e-9),
  );
}

test("a plater session moves, rotates and replans plates, and slices the edited plate like OrcaSlicer on both legs", async ({
  page,
}) => {
  test.setTimeout(400_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  const root = `${web}e2e/plater-session-page`;
  await build({
    root,
    logLevel: "warn",
    build: { outDir: `${artifacts}page`, emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 16_000 },
  });
  const server = await preview({
    root,
    logLevel: "warn",
    build: { outDir: `${artifacts}page` },
    preview: { host: "127.0.0.1", port: 0, strictPort: true },
  });
  try {
    await page.goto(server.resolvedUrls!.local[0]);
    await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });

    const loaded = await call<Layout>(page, "load", [...readFileSync(`${repositoryRoot}${FIXTURE}`)], "two-plates.3mf");
    expect(platesOf(loaded)).toEqual([
      { id: 1, name: "", origin: [0, 0], instances: [[2, 0, 14]], locked: false },
      { id: 2, name: "", origin: [STRIDE, 0], instances: [[3, 0, 15]], locked: false },
    ]);

    // Selection::translate + do_move: object 2 onto plate 2 (notify_instance_update reassigns it).
    let layout = await call<Layout>(page, "translate", 0, 0, [STRIDE + 50 - 110, 60 - 110, 0]);
    expectMatrix(layout.objects[0].instances[0].matrix, matrix([], [STRIDE + 50, 60, 5]));
    expect(layout.plates.map(({ instances }) => instances)).toEqual([
      [],
      [
        [2, 0, 14],
        [3, 0, 15],
      ],
    ]);
    // change_position_value: world Y of object 3.
    layout = await call<Layout>(page, "setPosition", 1, 0, 1, 95.5);
    expectMatrix(layout.objects[1].instances[0].matrix, matrix([], [STRIDE + 110, 95.5, 5]));
    // Selection::rotate about the instance's bounding-sphere centre, then do_rotate.
    layout = await call<Layout>(page, "rotate", 1, 0, [0, 0, Math.PI / 4]);
    expectMatrix(layout.objects[1].instances[0].matrix, matrix([aboutZ(45)], [STRIDE + 110, 95.5, 5]));
    const rotation = await call<number[]>(page, "absoluteRotation", 1, 0);
    rotation.forEach((value, axis) => expect(Math.abs(value - [0, 0, 45][axis])).toBeLessThan(1e-9));

    // create_plate: a third plate in the second row of the 2-column grid.
    layout = await call<Layout>(page, "addPlate");
    expect(platesOf(layout).map(({ origin }) => origin)).toEqual([
      [0, 0],
      [STRIDE, 0],
      [0, -STRIDE],
    ]);
    // delete_plate: later plates and their instances move up one place.
    layout = await call<Layout>(page, "deletePlate", 0);
    expect(platesOf(layout)).toEqual([
      {
        id: 1,
        name: "",
        origin: [0, 0],
        instances: [
          [2, 0, 14],
          [3, 0, 15],
        ],
        locked: false,
      },
      { id: 2, name: "", origin: [STRIDE, 0], instances: [], locked: false },
    ]);
    const moved = matrix([], [50, 60, 5]);
    const rotated = matrix([aboutZ(45)], [110, 95.5, 5]);
    expectMatrix(layout.objects[0].instances[0].matrix, moved);
    expectMatrix(layout.objects[1].instances[0].matrix, rotated);

    const gcode = await call<string>(page, "slice", 1);
    writeFileSync(`${artifacts}browser-plate_1.gcode`, gcode);
    const plates: OraclePlate[] = [
      {
        source: 1,
        items: [
          { objectId: 2, instanceId: 0, identifyId: 14, matrix: moved },
          { objectId: 3, instanceId: 0, identifyId: 15, matrix: rotated },
        ],
      },
      { source: null, items: [] },
    ];
    const project = `${artifacts}oracle.3mf`;
    writeFileSync(project, guiExport(FIXTURE, plates, layout.wipeTower));
    const legs = { official: windowPlate(project, "official"), seeded: windowPlate(project, "seeded") };
    writeFileSync(
      `${artifacts}result.json`,
      `${JSON.stringify(
        {
          fixture: FIXTURE,
          edits: [
            "translate object 2 onto plate 2",
            "position object 3 Y 95.5",
            "rotate object 3 Z 45",
            "add plate",
            "delete plate 1",
          ],
          oracle: {
            command: "--slice 1 of the GUI-exported project (official and seed-replay seed 0)",
            official: oracleRun(project, 1, "official", legs.official),
            seeded: oracleRun(project, 1, "seeded", legs.seeded),
          },
          evidence: "ordered_bytes_generator_only",
          plates: platesOf(layout),
          bytes: gcode.length,
          legs: Object.fromEntries(
            Object.entries(legs).map(([leg, native]) => [
              leg,
              native === null ? "skipped" : native === normalize(gcode, "Ares") ? "PASS" : "FAIL",
            ]),
          ),
        },
        null,
        2,
      )}\n`,
    );
    for (const [leg, native] of Object.entries(legs)) {
      if (native !== null)
        expect(normalize(gcode, "Ares") === native, `browser plate 1 equals ${leg} OrcaSlicer`).toBe(true);
    }
  } finally {
    // PreviewServer.close destroys open sockets; httpServer.close waits on a browser preconnect forever.
    await server.close();
  }
});

test("Lay on Face exposes ordered candidates and places the selected face", async ({ page }) => {
  test.setTimeout(180_000);
  const root = `${web}e2e/plater-session-page`;
  const directory = `${artifacts}lay-on-face/`;
  mkdirSync(directory, { recursive: true });
  await build({
    root,
    logLevel: "warn",
    build: { outDir: `${directory}page`, emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 16_000 },
  });
  const server = await preview({
    root,
    logLevel: "warn",
    build: { outDir: `${directory}page` },
    preview: { host: "127.0.0.1", port: 0, strictPort: true },
  });
  try {
    await page.goto(server.resolvedUrls!.local[0]);
    await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
    const before = await call<Layout>(page, "load", [...readFileSync(`${repositoryRoot}${CUBE}`)], "cube.3mf");
    const planes = await call<{ area: number; normal: [number, number, number] }[]>(page, "layOnFacePlanes", 0, 0);
    expect(planes.length).toBe(6);
    expect(planes.map(({ area }) => area)).toEqual([100, 100, 100, 100, 100, 100]);
    const after = await call<Layout>(page, "layOnFace", 0, 0, planes[0].normal);
    expect(after.objects[0].instances[0].matrix).not.toEqual(before.objects[0].instances[0].matrix);
    expect(after.objects[0].instances[0].matrix[14]).toBeGreaterThanOrEqual(0);
  } finally {
    await server.close();
  }
});

test("Auto Orient refuses a locked current plate", async ({ page }) => {
  test.setTimeout(180_000);
  const root = `${web}e2e/plater-session-page`;
  const directory = `${artifacts}auto-orient-locked/`;
  mkdirSync(directory, { recursive: true });
  await build({
    root,
    logLevel: "warn",
    build: { outDir: `${directory}page`, emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 16_000 },
  });
  const server = await preview({
    root,
    logLevel: "warn",
    build: { outDir: `${directory}page` },
    preview: { host: "127.0.0.1", port: 0, strictPort: true },
  });
  try {
    await page.goto(server.resolvedUrls!.local[0]);
    await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
    const project = `${directory}tilted-prism.3mf`;
    writeFileSync(project, prismProject("1 0 0 0 0.8660254 -0.5 0 0.5 0.8660254 100 100 0"));
    await call<Layout>(page, "load", [...readFileSync(project)], "tilted-prism.3mf");
    await call(page, "lockPlate", 0, true);
    const locked = await call<Layout>(page, "autoOrient", null, 0);
    expect(locked.plateInfoNotices).toEqual(["This plate is locked.\nCannot auto-orient on this plate."]);
  } finally {
    await server.close();
  }
});

test("Auto Orient exposes the project action through the Plater session", async ({ page }) => {
  test.setTimeout(180_000);
  const root = `${web}e2e/plater-session-page`;
  const directory = `${artifacts}auto-orient/`;
  mkdirSync(directory, { recursive: true });
  await build({
    root,
    logLevel: "warn",
    build: { outDir: `${directory}page`, emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 16_000 },
  });
  const server = await preview({
    root,
    logLevel: "warn",
    build: { outDir: `${directory}page` },
    preview: { host: "127.0.0.1", port: 0, strictPort: true },
  });
  try {
    await page.goto(server.resolvedUrls!.local[0]);
    await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
    const project = `${directory}tilted-prism.3mf`;
    writeFileSync(project, prismProject("1 0 0 0 0.8660254 -0.5 0 0.5 0.8660254 100 100 0"));
    const before = await call<Layout>(page, "load", [...readFileSync(project)], "tilted-prism.3mf");
    const after = await call<Layout>(page, "autoOrient", 0, null);
    expect(after.objects[0].instances[0].matrix).not.toEqual(before.objects[0].instances[0].matrix);
  } finally {
    await server.close();
  }
});

test("a plater session backs up changed split members and merges them back into a project", async ({ page }) => {
  test.setTimeout(240_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  const root = `${web}e2e/plater-session-page`;
  await build({
    root,
    logLevel: "warn",
    build: { outDir: `${artifacts}page`, emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 16_000 },
  });
  const server = await preview({
    root,
    logLevel: "warn",
    build: { outDir: `${artifacts}page` },
    preview: { host: "127.0.0.1", port: 0, strictPort: true },
  });
  try {
    await page.goto(server.resolvedUrls!.local[0]);
    await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
    await call(page, "load", [...readFileSync(`${repositoryRoot}${FIXTURE}`)], "two-plates.3mf");
    type Patch = { manifest: number[]; written: { name: string; bytes: number[] }[]; removed: string[] };
    const first = await call<Patch>(page, "backup");
    expect(first.written).toHaveLength(2);
    const second = await call<Patch>(page, "backup");
    expect(second.written).toEqual([]);
    expect(second.removed).toEqual([]);
    await call(page, "addPart", 0, 0, "Cube", [2, 2, 2]);
    const third = await call<Patch>(page, "backup");
    expect(third.written).toHaveLength(1);
    const members = new Map<string, number[]>();
    for (const member of [...first.written, ...third.written]) members.set(member.name, member.bytes);
    const merged = await call<{ archive: number[]; detached: boolean }>(
      page,
      "backupArchive",
      third.manifest,
      [...members.entries()].map(([name, bytes]) => ({ name, bytes })),
    );
    expect(merged.detached).toBe(true);
    await call(page, "load", merged.archive, "backup.3mf");
    const scene = await call<{ objects: { volumes?: unknown[] }[] }>(page, "scene");
    expect(scene.objects).toHaveLength(2);
    expect(scene.objects[0].volumes).toHaveLength(2);
    const catalog = await systemPresetCatalog();
    const profiled = await call<Patch>(
      page,
      "backupWithProfiles",
      catalog,
      { from_project: true, load_and_select: "always" },
      { seed: 0 },
    );
    expect(profiled.written.length).toBeGreaterThan(0);
    await call(page, "forgetBackup");
    const forgotten = await call<Patch>(page, "backup");
    expect(forgotten.written).toHaveLength(2);
  } finally {
    await server.close();
  }
});
