import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { CutDowel, CutPlug, CutSnap } from "@ares-slicer/wasm";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { build, preview, type PreviewServer } from "vite";
import { test } from "./failureDiagnostics";
import { downloadProject } from "./saveProjectSupport";

const harnessRoot = fileURLToPath(new URL("./plater-session-page", import.meta.url));
const fixture = fileURLToPath(new URL("../../tests/parity/planar-cut/cut-frustum.3mf", import.meta.url));
const bedZ = 5;
const connectors = [
  {
    kind: "plug",
    value: {
      center: [136.75, 135],
      radius: 1.5,
      depth: 1.5,
      style: "prism",
      shape: "circle",
      radiusTolerance: 0.25,
      heightTolerance: 0.5,
    } satisfies CutPlug,
  },
  {
    kind: "dowel",
    value: {
      center: [133.5, 134],
      radius: 1,
      depthPerSide: 1,
      radiusTolerance: 0.125,
      heightTolerance: 0.25,
    } satisfies CutDowel,
  },
  {
    kind: "snap",
    value: {
      center: [133.75, 138],
      radius: 1.5,
      depth: 1.5,
      radiusTolerance: 0.125,
      heightTolerance: 0.375,
    } satisfies CutSnap,
  },
];
type Harness = Record<string, (...args: unknown[]) => Promise<unknown>>;
const call = <T>(page: Page, method: string, ...args: unknown[]) =>
  page.evaluate(([name, payload]) => (window as unknown as { plater: Harness }).plater[name](...payload), [
    method,
    args,
  ] as const) as Promise<T>;

let server: PreviewServer;
test.beforeAll(async () => {
  const outDir = join(test.info().project.outputDir, "delete-cut-connectors-harness");
  const options = {
    root: harnessRoot,
    logLevel: "warn" as const,
    build: { outDir, emptyOutDir: true, target: "es2022" },
  };
  await build(options);
  server = await preview({ ...options, preview: { host: "127.0.0.1", port: 0 } });
});
test.afterAll(async () => server?.close());

function configWithoutThumbnails(bytes: Uint8Array) {
  return strFromU8(unzipSync(bytes)["Metadata/model_settings.config"])
    .split("\n")
    .filter((line) => !/key="(thumbnail_file|thumbnail_no_light_file|top_file|pick_file)"/.test(line))
    .join("\n");
}

function partCounts(bytes: Uint8Array) {
  const settings = strFromU8(unzipSync(bytes)["Metadata/model_settings.config"]);
  return [...settings.matchAll(/<object id="[^"]+"[^>]*>([\s\S]*?)<\/object>/g)].map(
    ([, body]) => [...body.matchAll(/<part /g)].length,
  );
}

test("Delete all connectors removes every related connector, keeps cut info, resolves the refusal, and one undo restores all", async ({
  page,
}, info: TestInfo) => {
  test.setTimeout(300_000);
  await page.goto(server.resolvedUrls!.local[0]);
  await expect(page.getByTestId("ready")).toHaveText("ready", { timeout: 60_000 });
  await call(page, "load", [...readFileSync(fixture)], "cut-frustum.3mf");
  await call(page, "cut", 0, 0, bedZ, { connectors });
  const cutBytes = Uint8Array.from(await call<number[]>(page, "saveProject"));
  const cutPath = info.outputPath("cut-connectors.3mf");
  mkdirSync(join(cutPath, ".."), { recursive: true });
  writeFileSync(cutPath, cutBytes);
  await call(page, "load", [...cutBytes], "cut-connectors.3mf");
  await call(page, "deleteAllConnectors", 0);
  const referenceBytes = Uint8Array.from(await call<number[]>(page, "saveProject"));
  const referencePath = info.outputPath("core-after.3mf");
  writeFileSync(referencePath, referenceBytes);
  expect(partCounts(cutBytes)).toEqual([4, 4, 1]);
  expect(partCounts(referenceBytes)).toEqual([1, 1]);

  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(cutPath);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const tree = page.getByTestId("object-list");
  await tree.getByRole("button", { name: "Toggle parts" }).first().click();
  await tree.locator('.object-part[title="NegativeVolume"]').first().click();
  await page.keyboard.press("Delete");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Delete connector from object which is a part of cut");
  await expect(dialog).toContainText("This action will break a cut correspondence.");
  await expect(dialog.getByRole("button", { name: "Delete all connectors", exact: true })).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Invalidate cut info", exact: true })).toBeVisible();
  await dialog.getByRole("button", { name: "Delete all connectors", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const afterPath = info.outputPath("browser-after.3mf");
  await downloadProject(page, "Save Project as…", afterPath, basename(afterPath));
  const afterBytes = readFileSync(afterPath);
  expect(partCounts(afterBytes)).toEqual([1, 1]);
  const cutInfo = strFromU8(unzipSync(afterBytes)["Metadata/cut_information.xml"]);
  expect(cutInfo).toContain("<cut_id ");
  expect(configWithoutThumbnails(afterBytes)).toBe(configWithoutThumbnails(referenceBytes));
  expect(unzipSync(afterBytes)["Metadata/cut_information.xml"]).toEqual(
    unzipSync(referenceBytes)["Metadata/cut_information.xml"],
  );

  await page.keyboard.press("ControlOrMeta+z");
  await expect(tree.getByRole("button", { name: "Toggle parts" })).toHaveCount(2);
  for (const expander of await tree.getByRole("button", { name: "Toggle parts" }).all()) await expander.click();
  await expect(tree.locator('.object-part[title="ModelPart"]')).toHaveCount(3);
  const undonePath = info.outputPath("browser-undone.3mf");
  await downloadProject(page, "Save Project as…", undonePath, basename(undonePath));
  const undoneBytes = readFileSync(undonePath);
  expect(partCounts(undoneBytes)).toEqual([4, 4, 1]);
  expect(unzipSync(undoneBytes)["Metadata/cut_information.xml"]).toEqual(
    unzipSync(cutBytes)["Metadata/cut_information.xml"],
  );
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
});
