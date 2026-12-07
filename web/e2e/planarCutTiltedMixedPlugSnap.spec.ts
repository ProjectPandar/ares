import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { expectTiltedCutFamily, type TiltedConnector } from "./planarCutTiltedFamily";

const root = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const plug = {
  kind: "plug",
  value: {
    center: [136.75, 135],
    shape: "circle",
    style: "prism",
    radius: 1.5,
    depth: 1.5,
    radiusTolerance: 0.25,
    heightTolerance: 0.5,
  },
} satisfies TiltedConnector;
const snap = {
  kind: "snap",
  value: { center: [133.75, 138], radius: 1.5, depth: 1.5, radiusTolerance: 0.125, heightTolerance: 0.375 },
} satisfies TiltedConnector;
const dowel = {
  kind: "dowel",
  value: { center: [138, 138], radius: 0.8, depthPerSide: 1, radiusTolerance: 0.15, heightTolerance: 0.3 },
} satisfies TiltedConnector;
const cases = [
  { name: "Plug then Snap", mode: "tilted-plug-then-snap", order: [plug, snap] },
  { name: "Snap then Plug", mode: "tilted-snap-then-plug", order: [snap, plug] },
  { name: "Plug then Snap then Dowel", mode: "tilted-plug-snap-dowel", order: [plug, snap, dowel] },
  { name: "Dowel then Snap then Plug", mode: "tilted-dowel-snap-plug", order: [dowel, snap, plug] },
];

let server: PreviewServer;
test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "planar-cut-tilted-mixed-plug-snap");
  const options = {
    root,
    logLevel: "warn" as const,
    build: {
      outDir,
      emptyOutDir: true,
      target: "es2022",
      chunkSizeWarningLimit: 16_000,
    },
  };
  await build(options);
  server = await preview({ ...options, preview: { host: "127.0.0.1", port: 0 } });
});
test.afterAll(async () => server?.close());

for (const scenario of cases) {
  test(`Tilted ${scenario.name} list matches Native through reopen and slicing`, async ({ page }, info) => {
    await expectTiltedCutFamily(page, server.resolvedUrls!.local[0], info, scenario);
  });
}

test("Tilted two-Snap list matches Native through reopen and slicing", async ({ page }, info) => {
  await expectTiltedCutFamily(page, server.resolvedUrls!.local[0], info, {
    mode: "two-snap-mixed-spec",
    order: [snap, { kind: "snap", value: { ...snap.value, center: [137.25, 137.75] } }],
  });
});
