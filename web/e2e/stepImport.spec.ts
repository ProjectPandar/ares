import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const coneStep = `${repositoryRoot}crates/ares-core/tests/fixtures/cad/step/cone_tilted_seam_pcurve.step`;
const boxStep = `${repositoryRoot}crates/ares-core/tests/fixtures/cad/step/security_classification.step`;
const cubeStl = `${repositoryRoot}tests/parity/cube10.stl`;

async function dropFiles(page: Page, files: { name: string; bytes: Buffer }[]) {
  const payload = files.map(({ name, bytes }) => ({ name, data: bytes.toString("base64") }));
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

async function openReady(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

test("STEP import opens StepMeshDialog with live facet count, validation, and slices cleanly", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(`${message.text()} (${message.location().url})`);
  });

  await openReady(page);

  // Import via File > Import input.
  await page.getByTestId("import-input").setInputFiles(coneStep);
  const dialog = page.getByRole("dialog", { name: "STEP file import parameters", exact: true });
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText(
    "Smaller linear and angular deflections result in higher-quality transformations but increase the processing time.",
  );

  const linearInput = dialog.getByRole("spinbutton", { name: "Linear Deflection value", exact: true });
  const angleInput = dialog.getByRole("spinbutton", { name: "Angle Deflection value", exact: true });
  const splitCheckbox = dialog.getByRole("checkbox", {
    name: "Split compound and compsolid into multiple objects",
    exact: true,
  });
  const saveDefaultCheckbox = dialog.getByRole("checkbox", { name: "Save these settings as default", exact: true });
  const facetCount = dialog.getByTestId("step-facet-count");
  const okButton = dialog.getByRole("button", { name: "OK", exact: true });

  await expect(linearInput).toHaveValue("0.003");
  await expect(angleInput).toHaveValue("0.50");
  await expect(splitCheckbox).not.toBeChecked();
  await expect(saveDefaultCheckbox).not.toBeChecked();
  await expect(dialog.getByRole("link", { name: "Wiki Guide" })).toHaveAttribute(
    "href",
    "https://www.orcaslicer.com/wiki/import_export#step",
  );

  // Live facet count preview resolves to a positive integer.
  await expect(facetCount).toHaveText(/^[1-9]\d*$/, { timeout: 30_000 });
  const defaultFacets = Number(await facetCount.textContent());
  expect(defaultFacets).toBeGreaterThan(0);

  // Invalid out-of-range input disables OK and shows validation feedback.
  await linearInput.fill("0.5");
  await expect(okButton).toBeDisabled();
  await expect(dialog.getByRole("alert")).toBeVisible();

  await linearInput.fill("0.003");
  await angleInput.fill("2.0");
  await expect(okButton).toBeDisabled();

  // Coarser deflection updates facet count strictly lower than finer deflection.
  await linearInput.fill("0.100");
  await angleInput.fill("1.00");
  await angleInput.blur();
  await expect(okButton).toBeEnabled();
  await expect
    .poll(async () => Number(await facetCount.textContent()), { timeout: 30_000 })
    .toBeLessThan(defaultFacets);

  // Confirm loads STEP onto the plater and allows slicing.
  await okButton.click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 30_000 });
  await expect(page.getByTestId("object-count")).toHaveText("1");
  await expect(page.getByTestId("object-list")).toContainText("cone_tilted_seam_pcurve.step");

  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 60_000 });
  expect(errors).toEqual([]);
});

test("STEP cancel, drag-drop, PlaterToolbar Add, saved defaults, and malformed STEP handling", async ({ page }) => {
  await openReady(page);

  // Load an existing STL so we can verify Cancel preserves it.
  await page.getByTestId("import-input").setInputFiles(cubeStl);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 30_000 });

  // Drag-and-drop a STEP file, then cancel via Escape: existing STL stays loaded without error.
  await dropFiles(page, [{ name: "dropped.step", bytes: readFileSync(boxStep) }]);
  const dialog = page.getByRole("dialog", { name: "STEP file import parameters", exact: true });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByTestId("step-facet-count")).toHaveText(/^[1-9]\d*$/, { timeout: 30_000 });
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await expect(page.getByTestId("object-list")).toContainText("cube10");

  // PlaterToolbar Add input opens StepMeshDialog, persists defaults when checked.
  await page.getByTestId("plater-toolbar").locator("input[type=file]").setInputFiles(boxStep);
  await expect(dialog).toBeVisible();
  await dialog.getByRole("spinbutton", { name: "Linear Deflection value", exact: true }).fill("0.025");
  await dialog.getByRole("spinbutton", { name: "Angle Deflection value", exact: true }).fill("0.75");
  await dialog
    .getByRole("checkbox", { name: "Split compound and compsolid into multiple objects", exact: true })
    .check();
  await dialog.getByRole("checkbox", { name: "Save these settings as default", exact: true }).check();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 30_000 });

  // Reloading preserves saved defaults on the next STEP import.
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await dropFiles(page, [{ name: "again.stp", bytes: readFileSync(boxStep) }]);
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("spinbutton", { name: "Linear Deflection value", exact: true })).toHaveValue("0.025");
  await expect(dialog.getByRole("spinbutton", { name: "Angle Deflection value", exact: true })).toHaveValue("0.75");
  await expect(
    dialog.getByRole("checkbox", { name: "Split compound and compsolid into multiple objects", exact: true }),
  ).toBeChecked();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);

  // Malformed STEP surfaces an error and blocks importing an empty scene.
  await dropFiles(page, [
    {
      name: "broken.step",
      bytes: Buffer.from("ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;"),
    },
  ]);
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole("alert")).toBeVisible({ timeout: 30_000 });
  await expect(dialog.getByRole("button", { name: "OK", exact: true })).toBeDisabled();
  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
});
