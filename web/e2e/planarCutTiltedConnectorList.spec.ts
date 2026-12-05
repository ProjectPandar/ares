import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { CutDowel, CutPlug } from "@ares-slicer/wasm";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { oraclePath } from "./oracleEnv";
import { expectCutArchive, expectCutScene, exportedGeometry, nativeCut, type PublicScene } from "./planarCutOracle";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
const bedZ = 5;
const degrees = 12;
const angle = (degrees * Math.PI) / 180;
const [sin, cos] = [Math.sin(angle), Math.cos(angle)];
const plane = {
  center: [135.5, 136, bedZ],
  rotation: [cos, 0, -sin, 0, 1, 0, sin, 0, cos],
};
const dowel = {
  center: [136.75, 135],
  radius: 1.5,
  depthPerSide: 1.5,
  radiusTolerance: 0.25,
  heightTolerance: 0.5,
} satisfies CutDowel;
const plug = {
  center: [134.75, 137],
  style: "prism",
  shape: "circle",
  radius: 1.2,
  depth: 1.5,
  radiusTolerance: 0.2,
  heightTolerance: 0.4,
} satisfies CutPlug;
const onPlaneDowel = [...dowel.center, bedZ - (dowel.center[0] - plane.center[0]) * Math.tan(angle)] as [
  number,
  number,
  number,
];
const onPlanePlug = [...plug.center, bedZ - (plug.center[0] - plane.center[0]) * Math.tan(angle)] as [
  number,
  number,
  number,
];
const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(
    ([name, values]) =>
      (window as unknown as { plater: Record<string, (...args: unknown[]) => Promise<unknown>> }).plater[name](
        ...values,
      ),
    [method, args] as const,
  ) as Promise<T>;

type NativeResult = ReturnType<typeof nativeCut>;
let server: PreviewServer;
test.beforeAll(async () => {
  const options = {
    root,
    logLevel: "warn" as const,
    build: {
      outDir: join(test.info().project.outputDir, "planar-cut-tilted-connector-list"),
      emptyOutDir: true,
      target: "es2022",
    },
  };
  await build(options);
  server = await preview({ ...options, preview: { host: "127.0.0.1", port: 0 } });
});
test.afterAll(async () => server?.close());
test.beforeEach(async ({ page }) => {
  await page.goto(server.resolvedUrls!.local[0]);
  await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
});

const load = (page: Page, path: string) => call(page, "load", [...readFileSync(path)], basename(path));
const scene = (page: Page) => call<PublicScene>(page, "scene");

async function saveUnchanged(page: Page, path: string, before: PublicScene) {
  const bytes = await call<number[]>(page, "saveProject");
  expect(bytes.length).toBeGreaterThan(0);
  writeFileSync(path, Uint8Array.from(bytes));
  expect(await scene(page)).toEqual(before);
}

function nativeInput(info: TestInfo) {
  const input = info.outputPath("tilted-dowel-then-plug.json");
  mkdirSync(dirname(input), { recursive: true });
  writeFileSync(
    input,
    JSON.stringify({
      name: "tilted-dowel-then-plug",
      bed_z: bedZ,
      rotation_degrees: [0, degrees, 0],
      connectors: [
        {
          type: "Dowel",
          style: "Prism",
          shape: "Square",
          center: dowel.center,
          radius: dowel.radius,
          height: dowel.depthPerSide,
          radius_tolerance: dowel.radiusTolerance,
          height_tolerance: dowel.heightTolerance,
        },
        {
          type: "Plug",
          style: "Prism",
          shape: "Circle",
          center: plug.center,
          radius: plug.radius,
          height: plug.depth,
          radius_tolerance: plug.radiusTolerance,
          height_tolerance: plug.heightTolerance,
        },
      ],
    }),
  );
  return input;
}

async function native(info: TestInfo): Promise<NativeResult> {
  const probe = oraclePath(
    "ARES_ORCA_CUT_TILTED_DOWEL_BIN",
    "Orca tilted connector-list cut probe",
    "pinned Cut::perform_with_plane",
  );
  test.skip(probe === null, "Tilted connector-list probe was not provisioned");
  return nativeCut(probe!, fixture, "tilted-dowel-then-plug", info, nativeInput(info));
}

test("Tilted Dowel then Plug list matches Native", async ({ page }, info) => {
  const { receipt } = await native(info);
  expect(receipt).toMatchObject({
    bed_z: bedZ,
    plane_center: plane.center,
    rotation_degrees: [0, degrees, 0],
    object_count: 3,
    volume_count: 7,
  });
  await load(page, fixture);
  const before = await scene(page);
  expect(before.objects).toHaveLength(1);
  let cutError: unknown;
  try {
    await call(page, "cut", 0, 0, plane, {
      connectors: [
        { kind: "dowel", value: { ...dowel, center: onPlaneDowel } },
        { kind: "plug", value: { ...plug, center: onPlanePlug } },
      ],
    } as unknown);
  } catch (error) {
    cutError = error;
  }
  if (cutError !== undefined) {
    writeFileSync(info.outputPath("ares-live-cut-error.txt"), String(cutError));
  }
  const after = await scene(page);
  writeFileSync(info.outputPath("ares-live-scene.json"), JSON.stringify(after));
  expectCutScene(after, receipt.objects);
  expect(after.plates[0].instances).toEqual(after.objects.map(({ instances }) => instances[0].id));

  const saved = info.outputPath("ares-cut.3mf");
  await saveUnchanged(page, saved, after);
  expectCutArchive(await exportedGeometry(page, saved), receipt.objects);
  await load(page, saved);
  expectCutScene(await scene(page), receipt.reopened_objects!);
});
