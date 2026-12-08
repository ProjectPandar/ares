import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { zipSync } from "fflate";
import { test } from "./failureDiagnostics";

const artifacts = fileURLToPath(new URL("../../target/web-e2e/scad-import/", import.meta.url));
const enc = (text: string) => Buffer.from(text, "utf8");

async function dropFiles(page: Page, files: { name: string; bytes: Buffer | Uint8Array }[]) {
  const payload = files.map(({ name, bytes }) => ({ name, data: Buffer.from(bytes).toString("base64") }));
  const transfer = await page.evaluateHandle((entries) => {
    const data = new DataTransfer();
    for (const { name, data: base64 } of entries) {
      data.items.add(new File([Uint8Array.from(atob(base64), (char) => char.charCodeAt(0))], name));
    }
    return data;
  }, payload);
  const target = page.getByTestId("workspace");
  await target.dispatchEvent("dragenter", { dataTransfer: transfer });
  await target.dispatchEvent("dragover", { dataTransfer: transfer });
  await expect(page.getByTestId("drop-overlay")).toBeVisible();
  await target.dispatchEvent("drop", { dataTransfer: transfer });
  await expect(page.getByTestId("drop-overlay")).toHaveCount(0);
}

test("OpenSCAD import compiles BOSL2/MCAD and multi-file include trees into sliceable STLs", async ({ page }) => {
  test.setTimeout(180_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });

  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));

  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  const status = page.getByTestId("status");
  const objectList = page.getByTestId("object-list");

  // 1. Invalid OpenSCAD syntax surfaces a load failure without crashing the app.
  await dropFiles(page, [{ name: "broken.scad", bytes: enc("cube([10, 10, );") }]);
  await expect(status).toContainText("Import failed:", { timeout: 60_000 });

  // 2. Single .scad referencing BOSL2 and MCAD compiles in the lazy worker and loads onto the plate.
  const boslMcadScad = `
    include <BOSL2/std.scad>
    use <MCAD/boxes.scad>
    union() {
      cuboid([14, 14, 6], chamfer = 1);
      translate([0, 0, 5]) roundedBox([8, 8, 4], 1, true);
    }
  `;
  await dropFiles(page, [{ name: "bosl_mcad_part.scad", bytes: enc(boslMcadScad) }]);
  await expect(status).toHaveText("Ready to slice", { timeout: 90_000 });
  await expect(objectList).toContainText("bosl_mcad_part");

  // 3. Multi-file nested ZIP project resolves only the in-degree-0 entrypoint (main.scad).
  const multiZip = zipSync({
    "project/main.scad": new Uint8Array(
      enc("include <config/dims.scad>\nuse <lib/pillar.scad>\npillar(box_w, box_h);"),
    ),
    "project/config/dims.scad": new Uint8Array(enc("box_w = 12;\nbox_h = 8;")),
    "project/lib/pillar.scad": new Uint8Array(enc("module pillar(w, h) { cube([w, w, h]); }")),
  });
  await dropFiles(page, [{ name: "multi-scad.zip", bytes: multiZip }]);
  await expect(status).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(objectList).toContainText("main");

  // Slice the compiled OpenSCAD model end-to-end.
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(status).toContainText("Slice complete", { timeout: 120_000 });

  // 4. Two top-level .scad parts sharing one helper file open MultipartDialog.
  await page.getByRole("link", { name: "Prepare" }).click();
  await dropFiles(page, [
    { name: "base.scad", bytes: enc("include <shared.scad>\ncube([span, span, 4]);") },
    { name: "cap.scad", bytes: enc("include <shared.scad>\ncube([span, span, 2]);") },
    { name: "shared.scad", bytes: enc("span = 10;") },
  ]);
  const multipart = page.getByRole("dialog", { name: "An object with multiple parts was detected", exact: true });
  await expect(multipart).toBeVisible({ timeout: 60_000 });
  await multipart.getByRole("button", { name: "No", exact: true }).click();
  await expect(status).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(objectList).toContainText("base");
  await expect(objectList).toContainText("cap");

  writeFileSync(
    `${artifacts}result.json`,
    `${JSON.stringify(
      {
        objects: await objectList.getByRole("treeitem").allTextContents(),
        errors,
      },
      null,
      2,
    )}\n`,
  );
  expect(errors).toEqual([]);
});
