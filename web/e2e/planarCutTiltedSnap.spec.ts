import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { CutSnap } from "@ares-slicer/wasm";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { firstDifferentLine, normalize } from "./orcaGcode";
import { familyArchive, lanes, nativeMember } from "./planarCutDowelArchive";
import { expectCutArchive, expectCutScene, exportedGeometry, type PublicScene } from "./planarCutOracle";
import { connectorAt, cutPlane, planeRequest, runCut, type CutRequest } from "./cutProbe";
import { expectTiltedCutFamily, type TiltedConnector } from "./planarCutTiltedFamily";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
const bedZ = 5;
const degrees = 12;
const angle = (degrees * Math.PI) / 180;
const [sin, cos] = [Math.sin(angle), Math.cos(angle)];
const center = [135.5, 136, bedZ] as const;
const plane = { center, rotation: [cos, 0, -sin, 0, 1, 0, sin, 0, cos] };
const snap = {
  center: [136.75, 135],
  radius: 1.5,
  depth: 1.5,
  radiusTolerance: 0.25,
  heightTolerance: 0.5,
} satisfies CutSnap;
const onPlane = ([x, y]: [number, number]): [number, number, number] => [
  x,
  y,
  bedZ - (x - center[0]) * Math.tan(angle),
];
const snapEntry = (point: [number, number] | [number, number, number]) => ({
  kind: "snap",
  value: { ...snap, center: point },
});

const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(
    ([name, values]) =>
      (
        window as unknown as {
          plater: Record<string, (...args: unknown[]) => Promise<unknown>>;
        }
      ).plater[name](...values),
    [method, args] as const,
  ) as Promise<T>;
const load = (page: Page, path: string) => call(page, "load", [...readFileSync(path)], basename(path));
const scene = (page: Page) => call<PublicScene>(page, "scene");

let server: PreviewServer;
test.beforeAll(async () => {
  const options = {
    root,
    logLevel: "warn" as const,
    build: {
      outDir: join(test.info().project.outputDir, "planar-cut-tilted-snap"),
      emptyOutDir: true,
      target: "es2022",
    },
  };
  await build(options);
  server = await preview({
    ...options,
    preview: { host: "127.0.0.1", port: 0 },
  });
});
test.afterAll(async () => server?.close());
test.beforeEach(async ({ page }) => {
  await page.goto(server.resolvedUrls!.local[0]);
  await expect(page.getByTestId("ready")).toHaveText("ready", {
    timeout: 60_000,
  });
});

type SnapProportions = { spaceProportion?: number; bulgeProportion?: number };

function native(info: TestInfo, tilt: number, variant?: { name: string; proportions: SnapProportions }) {
  const probe = oraclePath(
    "ARES_ORCA_CUT_PLANE_BIN",
    "Orca frame-scoped connector cut probe",
    "tools/chain-probe/cut-plane.nix",
  );
  test.skip(probe === null, "The frame-scoped connector cut probe is required");
  mkdirSync(info.outputDir, { recursive: true });
  const value = variant ? horizontalSnap.value : snap;
  const input = info.outputPath("native-request.json");
  const planeSpec = cutPlane(bedZ, [0, tilt, 0]);
  const request: CutRequest = planeRequest({
    plane: planeSpec,
    snap: {
      space: variant?.proportions.spaceProportion ?? 0.3,
      bulge: variant?.proportions.bulgeProportion ?? 0.15,
    },
    connectors: [
      connectorAt(planeSpec, {
        type: "snap",
        style: "prism",
        shape: "circle",
        center: value.center as [number, number] | [number, number, number],
        radius: value.radius,
        height: value.depth,
        radius_tolerance: value.radiusTolerance,
        height_tolerance: value.heightTolerance,
      }),
    ],
    slice: false,
  });
  void input;
  return runCut(probe!, fixture, request, info);
}

async function archive(page: Page, path: string) {
  const { kinds, records, build: buildIds, instances } = await familyArchive(page, path);
  expect(kinds).toEqual([
    ["normal_part", "negative_part"],
    ["normal_part", "normal_part"],
  ]);
  const id = records[0].identity.id;
  expect(id).toMatch(/^[1-9]\d*$/);
  expect(records).toEqual(
    ["1", "2"].map((ordinal) => ({
      ordinal,
      identity: { id, check_sum: "2", connectors_cnt: "1" },
      connectors: [
        {
          volume_id: "1",
          type: "2",
          r_tolerance: String(snap.radiusTolerance),
          h_tolerance: String(snap.heightTolerance),
        },
      ],
    })),
  );
  expect(instances).toHaveLength(2);
  const identifyIds = buildIds.map(
    (objectId) => instances.find((item) => item.objectId === objectId && item.instanceId === "0")?.identifyId,
  );
  expect(identifyIds).toEqual([expect.stringMatching(/^\d+$/), expect.stringMatching(/^\d+$/)]);
  expect(new Set(identifyIds).size).toBe(2);
  return identifyIds as [string, string];
}

for (const tilted of [true, false]) {
  const title = tilted ? "Tilted round Snap" : "Horizontal round Snap control";
  test(`${title} matches Native live and through Save Project`, async ({ page }, info) => {
    const tilt = tilted ? degrees : 0;
    const reference = native(info, tilt);
    expect(reference.receipt).toMatchObject({
      bed_z: bedZ,
      plane_center: center,
      rotation_degrees: [0, tilt, 0],
      object_count: 2,
      volume_count: 4,
    });
    const identifyIds = await archive(page, reference.project);
    expect(reference.receipt.reopened_objects).toHaveLength(2);

    await load(page, fixture);
    const point = tilted ? onPlane(snap.center) : snap.center;
    await test.step("cut through PlaterSession.cut", () =>
      call(page, "cut", 0, 0, tilted ? plane : bedZ, {
        connectors: [snapEntry(point)],
      }));
    const live = await scene(page);
    writeFileSync(info.outputPath("ares-live-scene.json"), JSON.stringify(live));
    expectCutScene(live, reference.receipt.objects);

    const saved = info.outputPath("ares-cut.3mf");
    const bytes = await call<number[]>(page, "saveProject");
    expect(bytes.length).toBeGreaterThan(0);
    writeFileSync(saved, Uint8Array.from(bytes));
    expect(await scene(page)).toEqual(live);
    await archive(page, saved);
    expectCutArchive(await exportedGeometry(page, saved), reference.receipt.objects);
    await load(page, saved);
    expectCutScene(await scene(page), reference.receipt.reopened_objects!);

    for (const [side, name] of ["upper", "lower"].entries()) {
      await load(page, saved);
      await call(page, "deleteObject", 1 - side);
      expectCutScene(await scene(page), [reference.receipt.reopened_objects![side]]);
      const gcode = await call<string>(page, "slice", 1);
      writeFileSync(info.outputPath(`${name}.gcode`), gcode);
      for (const lane of lanes) {
        const expected = nativeMember(reference.project, lane, info.outputPath("slice-reference", lane, name), [
          identifyIds[1 - side],
        ]);
        expect(firstDifferentLine(expected, normalize(gcode, "Ares")), `${name}: ${lane} Native`).toBeNull();
      }
    }
  });
}

test("Frame-scoped two-Snap entries match Native through reopen and slicing", async ({ page }, info) => {
  await expectTiltedCutFamily(page, server.resolvedUrls!.local[0], info, {
    mode: "two-snap-singleton-spec",
    order: [
      { kind: "snap", value: snap },
      { kind: "snap", value: { ...snap, center: [133.75, 138] } },
    ],
  });
});

const horizontalPlug = {
  kind: "plug",
  value: { ...snap, center: [133.75, 137.75], shape: "circle", style: "prism" },
} satisfies TiltedConnector;
const horizontalSnap = {
  kind: "snap",
  value: { ...snap, center: [137.25, 134.25], depth: 3 },
} satisfies TiltedConnector;

for (const [label, mode, rotationDegrees] of [
  ["Identity", "identity-plug-snap", [0, 0, 0]],
  ["Yawed", "yawed-plug-snap", [0, 0, 12]],
] as const) {
  test(`${label} horizontal Plug then Snap matches Native through reopen and slicing`, async ({ page }, info) => {
    await expectTiltedCutFamily(page, server.resolvedUrls!.local[0], info, {
      mode,
      order: [horizontalPlug, horizontalSnap],
      rotationDegrees,
    });
  });
}

test("Yawed horizontal frame with one Snap matches Native through reopen and slicing", async ({ page }, info) => {
  await expectTiltedCutFamily(page, server.resolvedUrls!.local[0], info, {
    mode: "yawed-single-snap",
    order: [horizontalSnap],
    rotationDegrees: [0, 0, 12],
  });
});

const horizontalFrame = { center, rotation: [1, 0, 0, 0, 1, 0, 0, 0, 1] };
const cutRoundSnap = (page: Page, proportions: SnapProportions) =>
  call(page, "cut", 0, 0, horizontalFrame, {
    connectors: [{ kind: "snap", value: { ...horizontalSnap.value, center: [137.25, 134.25, bedZ], ...proportions } }],
  });

const snapProportionCases: readonly (readonly [string, SnapProportions])[] = [
  ["default", {}],
  ["bulge at 25 percent", { bulgeProportion: 0.25 }],
  ["space at 40 percent", { spaceProportion: 0.4 }],
  ["bulge equal to default space", { bulgeProportion: 0.3 }],
  ["space at 50 percent", { spaceProportion: 0.5 }],
];

for (const [label, proportions] of snapProportionCases) {
  test(`Round Snap proportions: ${label} matches both Native halves`, async ({ page }, info) => {
    const reference = native(info, 0, { name: label, proportions });
    const identifyIds = await archive(page, reference.project);
    const memberNames = ["upper", "lower"];
    const expected = memberNames.map((name, side) =>
      lanes.map((lane) =>
        nativeMember(reference.project, lane, info.outputPath("slice-reference", lane, name), [identifyIds[1 - side]]),
      ),
    );

    await load(page, fixture);
    await cutRoundSnap(page, proportions);
    const saved = info.outputPath("ares-cut.3mf");
    writeFileSync(saved, Uint8Array.from(await call<number[]>(page, "saveProject")));
    await archive(page, saved);
    for (const [side, name] of memberNames.entries()) {
      await load(page, saved);
      await call(page, "deleteObject", 1 - side);
      const gcode = await call<string>(page, "slice", 1);
      writeFileSync(info.outputPath(`${name}.gcode`), gcode);
      const normalized = normalize(gcode, "Ares");
      expect(lanes.map((lane, index) => [lane, firstDifferentLine(expected[side][index], normalized)])).toEqual(
        lanes.map((lane) => [lane, null]),
      );
    }
  });
}

const snapProportionRejections: readonly (readonly [string, SnapProportions, RegExp])[] = [
  ["space below 10 percent", { spaceProportion: 0.09, bulgeProportion: 0.05 }, /space proportion.*0\.10.*0\.50/i],
  ["space above 50 percent", { spaceProportion: 0.51 }, /space proportion.*0\.10.*0\.50/i],
  ["bulge below 5 percent", { bulgeProportion: 0.04 }, /bulge proportion.*0\.05.*space/i],
  ["bulge above default space", { bulgeProportion: 0.31 }, /bulge proportion.*0\.05.*space/i],
  ["bulge above supplied space", { spaceProportion: 0.2, bulgeProportion: 0.21 }, /bulge proportion.*0\.05.*space/i],
];

for (const [label, proportions, diagnostic] of snapProportionRejections) {
  test(`Round Snap proportions: rejects ${label} without clamping`, async ({ page }) => {
    await load(page, fixture);
    const before = await scene(page);
    const archiveBefore = await call<number[]>(page, "saveProject");
    const failure = await cutRoundSnap(page, proportions).then(
      () => "",
      (error: Error) => error.message,
    );
    expect(await scene(page)).toEqual(before);
    expect(Buffer.from(await call<number[]>(page, "saveProject"))).toEqual(Buffer.from(archiveBefore));
    expect(failure).toMatch(diagnostic);
  });
}

const validSnap = onPlane(snap.center);
const rejections = [
  {
    name: "a Snap with an XY center",
    frame: plane,
    connectors: [snapEntry(snap.center)],
  },
  {
    name: "a Snap with an off-plane center",
    frame: plane,
    connectors: [snapEntry([validSnap[0], validSnap[1], validSnap[2] + 0.25])],
  },
];
for (const { name, frame, connectors } of rejections) {
  test(`Frame-scoped cut rejects ${name} without changing the scene`, async ({ page }) => {
    await load(page, fixture);
    const before = await scene(page);
    await expect(call(page, "cut", 0, 0, frame, { connectors })).rejects.toThrow();
    expect(await scene(page)).toEqual(before);
  });
}
