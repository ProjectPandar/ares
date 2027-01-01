import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { cube, fitObjects, meshXml, screenPoint, TEMPLATE, viewport } from "./measureFixture";

const artifacts = fileURLToPath(new URL("../../target/web-e2e/gizmo-copy/", import.meta.url));

/** One 10 mm cube with two copies on plate 1, at x = 115 and x = 140: together the box `screenPoint` is made for. */
function twoCopies(): Buffer {
  const entries = unzipSync(readFileSync(TEMPLATE));
  const { vertices, triangles } = cube();
  entries["3D/3dmodel.model"] = strToU8(`<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
 <resources>${meshXml(3, vertices, triangles)}</resources>
 <build>
  <item objectid="3" transform="1 0 0 0 1 0 0 0 1 115 110 5" printable="1" auto_drop="1"/>
  <item objectid="3" transform="1 0 0 0 1 0 0 0 1 140 110 5" printable="1" auto_drop="1"/>
 </build>
</model>`);
  const copy = (id: number) => `<model_instance>
      <metadata key="object_id" value="3"/>
      <metadata key="instance_id" value="${id}"/>
      <metadata key="identify_id" value="${20 + id}"/>
    </model_instance>`;
  const plates = strFromU8(entries["Metadata/model_settings.config"])
    .replace(/<model_instance>[\s\S]*?<\/model_instance>/gu, "")
    .replace(/<object id="2">[\s\S]*?<\/object>/u, "")
    .split("<plate>");
  plates[1] = plates[1].replace("</plate>", `${copy(0)}${copy(1)}\n  </plate>`);
  entries["Metadata/model_settings.config"] = strToU8(plates.join("<plate>"));
  return Buffer.from(zipSync(entries));
}

const mode = async (page: Page) =>
  (JSON.parse((await viewport(page).getAttribute("data-gizmo")) ?? "{}") as { mode?: string }).mode;

/** Tool, key and mode; `single` = `is_single_full_instance()` is enough (one filament, one volume). */
const TOOLS: [name: string, key: string, mode: string, enabled: boolean][] = [
  ["Move", "m", "move", true],
  ["Rotate", "r", "rotate", true],
  ["Scale", "s", "scale", true],
  ["Lay on Face", "f", "flatten", true],
  ["Cut", "c", "cut", true],
  ["Support Painting", "l", "supportPainting", true],
  ["Seam painting", "p", "seamPainting", true],
  ["Paint-on fuzzy skin", "h", "fuzzyPainting", true],
  ["Measure", "u", "measure", true],
  ["Assemble", "y", "assemble", false],
  ["Brim Ears", "e", "brimEars", true],
];

test("a clicked second copy counts as one full instance for every tool and carries the gizmo", async ({ page }) => {
  page.setDefaultTimeout(20_000);
  mkdirSync(artifacts, { recursive: true });
  const path = `${artifacts}two-copies.3mf`;
  writeFileSync(path, twoCopies());
  await page.goto("/?probes=1");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await fitObjects(page);
  const [x, y] = await screenPoint(page, [140, 110, 10]);
  await page.mouse.click(x, y);

  const bar = page.getByRole("toolbar", { name: "Gizmos" });
  for (const [name, key, _expected, enabled] of TOOLS) {
    const button = bar.getByRole("button", { name, exact: true });
    await expect(button, name)[enabled ? "toBeEnabled" : "toBeDisabled"]();
    await page.keyboard.press(key);
    if (enabled) {
      await expect(button, `${name} opens by key`).toHaveAttribute("aria-pressed", "true");
      await page.keyboard.press(key);
      await expect(button, `${name} closes by key`).toHaveAttribute("aria-pressed", "false");
    } else await expect(button, name).toHaveAttribute("aria-pressed", "false");
  }

  await page.keyboard.press("m");
  await expect.poll(() => mode(page)).toBe("move");
  await expect(page.getByRole("textbox", { name: "Position X" })).toHaveValue(/^140(\.0+)?$/);
  await page.keyboard.press("m");
  await page.keyboard.press("l");
  await expect.poll(() => mode(page)).toBe("supportPainting");
  const { corners } = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as { corners: number[][] };
  // `corners` are canvas pixels; the copies lie 25 mm apart in x.
  const left = (await viewport(page).locator("canvas").boundingBox())!.x;
  const centre = left + corners.reduce((sum, [cornerX]) => sum + cornerX / corners.length, 0);
  const [second] = await screenPoint(page, [140, 110, 5]);
  const [first] = await screenPoint(page, [115, 110, 5]);
  expect(Math.abs(centre - second), "the gizmo sits on the second copy").toBeLessThan(Math.abs(centre - first) / 4);
  await page.keyboard.press("l");
  await page.screenshot({ path: `${artifacts}second-copy.png` });
});
