import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, unzipSync } from "fflate";
import { heldReplies, holdReplies, installReplyHold, releaseReplies } from "./replyHold";
import { downloadProjectFile } from "./projectDownload";

export const root = fileURLToPath(new URL("../../", import.meta.url));
export const fixture = (name: string) => `${root}tests/parity/texture-import/${name}`;
export const artifacts = fileURLToPath(new URL("../../target/web-e2e/colour-import/", import.meta.url));

export const file = (name: string) => ({
  name,
  mimeType: "application/octet-stream",
  buffer: readFileSync(fixture(name)),
});

export async function openPage(page: Page) {
  await page.addInitScript(installReplyHold, "textureImportCompute");
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
}

export const importDialog = (page: Page) => page.getByRole("dialog", { name: "Import Model", exact: true });

export async function waitReady(dialog: ReturnType<typeof importDialog>) {
  await expect(dialog).toBeVisible({ timeout: 120_000 });
  const repair = dialog.getByRole("dialog", { name: "Mesh repair", exact: true });
  await expect
    .poll(
      async () =>
        (await dialog.getByRole("button", { name: "Confirm", exact: true }).isEnabled()) || (await repair.isVisible()),
      { timeout: 120_000 },
    )
    .toBe(true);
  if (await repair.isVisible()) {
    await repair.getByRole("button", { name: "Repair and import", exact: true }).click();
  }
  await expect(dialog.getByRole("button", { name: "Confirm", exact: true })).toBeEnabled({
    timeout: 120_000,
  });
  await expect(dialog.getByRole("dialog", { name: "Processing" })).toHaveCount(0);
}

export async function importCase(page: Page, files: { name: string; buffer: Buffer }[]) {
  await holdReplies(page);
  await page
    .getByTestId("import-input")
    .setInputFiles(files.map(({ name, buffer }) => ({ name, mimeType: "application/octet-stream", buffer })));
  const dialog = importDialog(page);
  const progress = dialog.getByRole("dialog", { name: "Processing", exact: true });
  await expect(progress).toBeVisible({ timeout: 30_000 });
  await expect(progress.getByRole("button", { name: "Cancel", exact: true })).toBeVisible();
  await expect.poll(() => heldReplies(page), { timeout: 1000 }).toBeGreaterThan(0);
  await releaseReplies(page);
  await waitReady(dialog);
  return dialog;
}

export function summary(path: string) {
  const entries = unzipSync(readFileSync(path));
  const settings = JSON.parse(strFromU8(entries["Metadata/project_settings.config"])) as {
    filament_colour: string[];
    filament_colour_type: string[];
    filament_type: string[];
  };
  const xml = strFromU8(entries["Metadata/model_settings.config"]);
  const models = Object.keys(entries).filter((name) => name.startsWith("3D/Objects/"));
  const modelName = models.find((name) => strFromU8(entries[name]).includes("paint_color=")) ?? models[0];
  const model = strFromU8(entries[modelName]);
  const triangles = [...model.matchAll(/<triangle [^>]*>/g)].map((match) => match[0]);
  const paint = triangles.map((triangle) => /paint_color="([^"]*)"/.exec(triangle)?.[1] ?? null);
  const extruders = [...xml.matchAll(/key="extruder" value="([^"]*)"/g)].map((match) => match[1]);
  return {
    colors: settings.filament_colour,
    colorTypes: settings.filament_colour_type,
    types: settings.filament_type,
    paint,
    extruders,
  };
}

export async function save(page: Page, name: string) {
  const path = `${artifacts}${name}.3mf`;
  await downloadProjectFile(page, path);
  return path;
}

export const CASES = [
  {
    name: "mtl3",
    files: ["test_two_color_sphere.obj", "test_two_color_sphere.mtl"],
    sources: ["# 1135B2", "# BF3F3F"],
  },
  { name: "glb", files: ["two_color_png.glb"], sources: ["# 6000BF", "# E7001F"] },
  { name: "vertex2", files: ["vertex_colors.obj"], sources: ["# 0000FF", "# FF0000"] },
] as const;
