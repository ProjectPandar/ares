import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { openProject, openWizard } from "./createPrinterPage";

const stl = (name: string, size: number) => ({ name, mimeType: "model/stl", buffer: Buffer.alloc(size, 1) });

test("Create Printer names the chosen bed files and drops the old choice for a wrong ending", async ({ page }) => {
  await openProject(page);
  const dialog = await openWizard(page, "Create Printer");
  const model = dialog.locator(".field").filter({ hasText: "Hot Bed STL" });
  const texture = dialog.locator(".field").filter({ hasText: "Hot Bed SVG" });
  await expect(model).toContainText("Empty");
  await dialog.getByLabel("Hot Bed STL", { exact: true }).setInputFiles(stl("My Bed.STL", 200));
  await expect(model).toContainText("My Bed.STL");
  await dialog.getByLabel("Hot Bed SVG", { exact: true }).setInputFiles({
    name: "logo.png",
    mimeType: "image/png",
    buffer: Buffer.alloc(50, 1),
  });
  await expect(texture).toContainText("logo.png");
  await dialog.getByLabel("Hot Bed STL", { exact: true }).setInputFiles(stl("bed.obj", 200));
  await expect(dialog.getByRole("alert")).toContainText("Invalid file format.");
  await expect(model).toContainText("Empty");
  await expect(texture).toContainText("logo.png");
});

test("Create Printer accepts exactly 3 MB and refuses one byte more", async ({ page }) => {
  await openProject(page);
  const dialog = await openWizard(page, "Create Printer");
  const model = dialog.locator(".field").filter({ hasText: "Hot Bed STL" });
  await dialog.getByLabel("Hot Bed STL", { exact: true }).setInputFiles(stl("Exactly.STL", 3 * 1024 * 1024));
  await expect(model).toContainText("Exactly.STL");
  await dialog.getByLabel("Hot Bed STL", { exact: true }).setInputFiles(stl("TooBig.STL", 3 * 1024 * 1024 + 1));
  await expect(model).toContainText("The file exceeds 3 MB, please import again.");
  await expect(model).not.toContainText("TooBig.STL");
});
