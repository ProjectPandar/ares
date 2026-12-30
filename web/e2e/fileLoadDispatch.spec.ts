import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const root = fileURLToPath(new URL("../../", import.meta.url));
const PROJECT = `${root}tests/parity/three-mf-geometry-import/bambu-modern-nonempty.3mf`;
const PRISMS = `${root}tests/parity/arachne/default-prisms.3mf`;
const STL = `${root}tests/parity/cube10.stl`;

function hugeStl(size: number) {
  const vertices = [
    [0, 0, 0],
    [size, 0, 0],
    [size, size, 0],
    [0, size, 0],
    [0, 0, size],
    [size, 0, size],
    [size, size, size],
    [0, size, size],
  ];
  const triangles = [
    [0, 2, 1],
    [0, 3, 2],
    [4, 5, 6],
    [4, 6, 7],
    [0, 1, 5],
    [0, 5, 4],
    [1, 2, 6],
    [1, 6, 5],
    [2, 3, 7],
    [2, 7, 6],
    [3, 0, 4],
    [3, 4, 7],
  ];
  const bytes = Buffer.alloc(84 + triangles.length * 50);
  triangles.forEach((triangle, index) => {
    let offset = 84 + index * 50 + 12;
    for (const vertex of triangle) {
      for (const value of vertices[vertex]) {
        bytes.writeFloatLE(value, offset);
        offset += 4;
      }
    }
  });
  bytes.writeUInt32LE(triangles.length, 80);
  return bytes;
}

const dropFiles = async (page: Page, files: { name: string; bytes: Buffer }[]) => {
  const payload = files.map(({ name, bytes }) => ({ name, data: bytes.toString("base64") }));
  const transfer = await page.evaluateHandle((entries) => {
    const data = new DataTransfer();
    for (const { name, data: base64 } of entries) {
      data.items.add(new File([Uint8Array.from(atob(base64), (char) => char.charCodeAt(0))], name));
    }
    return data;
  }, payload);
  await page.getByTestId("workspace").dispatchEvent("drop", { dataTransfer: transfer });
};

const dialog = (page: Page) => page.getByRole("dialog", { name: "Drop project file" });
const instances = async (page: Page) =>
  JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as {
    objects: { name: string; instances: { matrix: number[] }[] }[];
  };

test("Drop project file defaults to geometry and adds to the open project", async ({ page }) => {
  test.setTimeout(120_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(PRISMS);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-count")).toHaveText("3");
  await page.getByTestId("import-input").setInputFiles(PROJECT);
  const drop = dialog(page);
  await expect(drop).toBeVisible();
  await expect(drop.getByRole("radio", { name: "Import geometry only", exact: true })).toBeChecked();
  await expect(drop.getByRole("radio", { name: "Open as project", exact: true })).not.toBeChecked();
  await drop.getByRole("button", { name: "OK", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-count")).toHaveText("4");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toContainText("Snapmaker A250");
  await expect(page.getByRole("button", { name: "Process preset", exact: true })).toContainText("0.16 Optimal");
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menuitem", { name: "Undo", exact: true }).click();
  await expect(page.getByTestId("object-count")).toHaveText("3");
});

test("Drop project file Open as project replaces a changed project after the close question", async ({ page }) => {
  test.setTimeout(120_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(STL);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await page.getByTestId("import-input").setInputFiles(PRISMS);
  const drop = dialog(page);
  await drop.getByRole("radio", { name: "Open as project", exact: true }).check();
  await drop.getByRole("button", { name: "OK", exact: true }).click();
  const question = page.getByRole("alertdialog", { name: "Ares - Save" });
  await expect(question).toBeVisible();
  await question.getByRole("button", { name: "No", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("3");
  await expect(page.getByRole("button", { name: "Printer preset", exact: true })).toContainText("Snapmaker A250");
});

test("File Import named models and several dropped models add to the open project", async ({ page }) => {
  test.setTimeout(120_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(PRISMS);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-count")).toHaveText("3");
  await page.getByTestId("import-input").setInputFiles(STL);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-count")).toHaveText("4");
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menuitem", { name: "Undo", exact: true }).click();
  await expect(page.getByTestId("object-count")).toHaveText("3");

  const cube = readFileSync(STL);
  await dropFiles(page, [
    { name: "a.stl", bytes: cube },
    { name: "b.stl", bytes: cube },
  ]);
  const multiple = page.getByRole("dialog", { name: "An object with multiple parts was detected" });
  await expect(multiple).toBeVisible();
  await multiple.getByRole("button", { name: "No", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  await expect(page.getByTestId("object-count")).toHaveText("5");
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("menuitem", { name: "Undo", exact: true }).click();
  await expect(page.getByTestId("object-count")).toHaveText("3");
});

test("Object too large asks before a geometry add and scales only on Yes", async ({ page }) => {
  test.setTimeout(120_000);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(PRISMS);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  const huge = hugeStl(3000);
  await page.getByTestId("import-input").setInputFiles({ name: "huge.stl", mimeType: "model/stl", buffer: huge });
  const large = page.getByRole("dialog", { name: "Object too large" });
  await expect(large).toBeVisible();
  await large.getByRole("button", { name: "No", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  const kept = await instances(page);
  const keptHuge = kept.objects.find(({ name }) => name.includes("huge.stl"))!;
  expect(keptHuge.instances[0].matrix[0]).toBeCloseTo(1, 3);

  await page.getByTestId("import-input").setInputFiles({ name: "huge.stl", mimeType: "model/stl", buffer: huge });
  await expect(large).toBeVisible();
  await large.getByRole("button", { name: "Yes", exact: true }).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  const scaled = await instances(page);
  const scaledHuge = scaled.objects.filter(({ name }) => name.includes("huge.stl")).at(-1)!;
  expect(scaledHuge.instances[0].matrix[0]).toBeLessThan(0.5);
});
