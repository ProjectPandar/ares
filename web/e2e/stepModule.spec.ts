import { mkdirSync, readFileSync } from "node:fs";
import { dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { unzipSync, strFromU8 } from "fflate";
import { isolationHeaders, test } from "./failureDiagnostics";
import { downloadProjectFile } from "./projectDownload";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const cubeStl = `${repositoryRoot}tests/parity/cube10.stl`;
const coneStep = `${repositoryRoot}crates/ares-core/tests/fixtures/cad/step/cone_tilted_seam_pcurve.step`;
const boxStep = `${repositoryRoot}crates/ares-core/tests/fixtures/cad/step/security_classification.step`;
const utf8Step = `${repositoryRoot}crates/ares-core/tests/fixtures/cad/step/utf8_part_names.step`;
const threeMf = `${repositoryRoot}tests/parity/object-layer-profiles/dome.3mf`;
const probeStep = `${repositoryRoot}target/web-e2e/panic-probe/ares_step_bg.wasm`;
const shippedStep = `${repositoryRoot}web/packages/ares-wasm-js/src/wasm/ares_step_bg.wasm`;
const trapProbe = Buffer.from("ISO-10303-21;\n/* ARES_STEP_TRAP_PROBE */\nENDSEC;\n");

const stepRequests = (page: Page) => {
  const urls: string[] = [];
  page.on("request", (request) => {
    if (/ares_step_bg[^/]*\.wasm/.test(request.url())) urls.push(request.url());
  });
  return urls;
};

const openReady = async (page: Page) => {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({
    timeout: 30_000,
  });
};

const dialog = (page: Page) =>
  page.getByRole("dialog", {
    name: "STEP file import parameters",
    exact: true,
  });
const facetCount = (page: Page) => dialog(page).getByTestId("step-facet-count");
const okButton = (page: Page) => dialog(page).getByRole("button", { name: "OK", exact: true });

async function loadStl(page: Page) {
  await page.getByTestId("import-input").setInputFiles(cubeStl);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 30_000,
  });
}

async function dropStep(page: Page, name: string, bytes: Buffer) {
  const transfer = await page.evaluateHandle(
    ({ fileName, base64 }) => {
      const data = new DataTransfer();
      data.items.add(new File([Uint8Array.from(atob(base64), (char) => char.charCodeAt(0))], fileName));
      return data;
    },
    { fileName: name, base64: bytes.toString("base64") },
  );
  const target = page.getByTestId("workspace");
  await target.dispatchEvent("dragenter", { dataTransfer: transfer });
  await target.dispatchEvent("dragover", { dataTransfer: transfer });
  await expect(page.getByTestId("drop-overlay")).toBeVisible();
  await target.dispatchEvent("drop", { dataTransfer: transfer });
  await expect(page.getByTestId("drop-overlay")).toHaveCount(0);
}

test("STL, 3MF and slicing never load the STEP module; STEP actions load it once", async ({ page }) => {
  const requests = stepRequests(page);
  await openReady(page);
  await loadStl(page);
  await page.getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", {
    timeout: 60_000,
  });
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(threeMf);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 30_000,
  });
  expect(requests).toEqual([]);

  await page.getByTestId("import-input").setInputFiles(coneStep);
  await expect(dialog(page)).toBeVisible();
  await expect(facetCount(page)).toHaveText(/^[1-9]\d*$/, { timeout: 30_000 });
  expect(requests).toHaveLength(1);
  await dialog(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog(page)).toHaveCount(0);

  await page.getByTestId("import-input").setInputFiles(boxStep);
  await expect(dialog(page)).toBeVisible();
  await expect(facetCount(page)).toHaveText(/^[1-9]\d*$/, { timeout: 30_000 });
  expect(requests).toHaveLength(1);
});

test("a blocked STEP module shows one error line, keeps the project, and retries without reload", async ({ page }) => {
  const requests = stepRequests(page);
  let release!: () => void;
  const gate = new Promise<void>((resolve) => (release = resolve));
  let intercepted = false;
  await page.route(/ares_step_bg[^/]*\.wasm/, async (route) => {
    intercepted = true;
    await gate;
    await route.abort();
  });
  await openReady(page);
  await loadStl(page);
  await page.getByTestId("import-input").setInputFiles(coneStep);
  await expect(dialog(page)).toBeVisible();
  await expect(facetCount(page)).toHaveText("Loading STEP reader…");
  await expect(okButton(page)).toBeDisabled();
  await expect.poll(() => intercepted).toBe(true);
  release();
  await expect(dialog(page).getByRole("alert")).toHaveText(/^STEP file reader could not be loaded: /, {
    timeout: 30_000,
  });
  await expect(dialog(page).getByRole("alert")).toHaveCount(1);
  await expect(okButton(page)).toBeDisabled();
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  await expect(page.getByTestId("object-list")).toContainText("cube10");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await dialog(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog(page)).toHaveCount(0);

  await page.unroute(/ares_step_bg[^/]*\.wasm/);
  await page.getByTestId("import-input").setInputFiles(coneStep);
  await expect(dialog(page)).toBeVisible();
  await expect(facetCount(page)).toHaveText(/^[1-9]\d*$/, { timeout: 30_000 });
  await expect(okButton(page)).toBeEnabled();
  await okButton(page).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 30_000,
  });
  await expect(page.getByTestId("object-list")).toContainText("cone_tilted_seam_pcurve.step");
  expect(requests).toHaveLength(2);
});

test("a STEP module trap shows one error line, keeps the project, and the next STEP works", async ({ page }) => {
  expect(readFileSync(shippedStep).includes("STEP reader probe trap")).toBe(false);
  expect(readFileSync(probeStep).includes("STEP reader probe trap")).toBe(true);
  await page.route(/ares_step_bg[^/]*\.wasm/, (route) =>
    route.fulfill({
      body: readFileSync(probeStep),
      contentType: "application/wasm",
      headers: isolationHeaders,
    }),
  );
  await openReady(page);
  await loadStl(page);
  await dropStep(page, "trap-probe.step", trapProbe);
  await expect(dialog(page)).toBeVisible();
  await expect(dialog(page).getByRole("alert")).toHaveText(/^STEP reader failed: /, { timeout: 30_000 });
  await expect(dialog(page).getByRole("alert")).toHaveCount(1);
  await expect(okButton(page)).toBeDisabled();
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  await expect(page.getByTestId("object-list")).toContainText("cube10");
  await expect(page.getByTestId("status")).toHaveText("Ready to slice");
  await dialog(page).getByRole("button", { name: "Cancel", exact: true }).click();

  await page.getByTestId("import-input").setInputFiles(coneStep);
  await expect(dialog(page)).toBeVisible();
  await expect(facetCount(page)).toHaveText(/^[1-9]\d*$/, { timeout: 30_000 });
  await okButton(page).click();
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 30_000,
  });
  await expect(page.getByTestId("object-list")).toContainText("cone_tilted_seam_pcurve.step");
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
});

test("a STEP import shows its part names and saves the dialog facet count", async ({ page }, info) => {
  await openReady(page);
  await page.getByTestId("import-input").setInputFiles(utf8Step);
  await expect(dialog(page)).toBeVisible();
  await expect(facetCount(page)).toHaveText(/^[1-9]\d*$/, { timeout: 30_000 });
  const facets = Number(await facetCount(page).textContent());
  await okButton(page).click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", {
    timeout: 30_000,
  });
  const parts = ["pièce", "Gehäuse", "bracket"];
  const list = page.getByTestId("object-list");
  if (!(await list.textContent())?.includes("pièce")) {
    await list.getByRole("button", { name: "Toggle parts" }).first().click();
  }
  for (const part of parts) await expect(list).toContainText(part);

  const saved = info.outputPath("utf8_part_names.3mf");
  mkdirSync(dirname(saved), { recursive: true });
  await downloadProjectFile(page, saved);
  const archive = unzipSync(readFileSync(saved));
  const models = Object.entries(archive)
    .filter(([member]) => member.startsWith("3D/Objects/") && member.endsWith(".model"))
    .map(([, bytes]) => strFromU8(bytes))
    .join("\n");
  const settings = strFromU8(archive["Metadata/model_settings.config"]);
  for (const part of parts) expect(settings).toContain(part);
  const triangles = [...models.matchAll(/<triangle /g)].length;
  expect(triangles).toBe(facets);
});
