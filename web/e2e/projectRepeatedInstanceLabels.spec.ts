import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { FIRST_RUN_CONFIG, test } from "./failureDiagnostics";
import { downloadProjectFile } from "./projectDownload";

test.use({ firstRunConfig: false });

const root = fileURLToPath(new URL("../../", import.meta.url));
const BRIM_EARS = `${root}tests/parity/per-object-skirt-brim-types/brim-ears.3mf`;
const X1C_TWO_SLOTS = `${root}tests/parity/type1-compacted-exit/x1c-two-slots.3mf`;

const x1cConfig = {
  ...FIRST_RUN_CONFIG,
  installedPrinters: { BBL: { "Bambu Lab X1 Carbon": ["0.4"] } },
  installedFilaments: ["Bambu PLA Basic @BBL X1C"],
  printer: "Bambu Lab X1 Carbon 0.4 nozzle",
  printers: {
    "Bambu Lab X1 Carbon 0.4 nozzle": {
      filaments: ["Bambu PLA Basic @BBL X1C"],
      process: "0.20mm Standard @BBL X1C",
    },
  },
};

async function seed(page: Page, config: object) {
  await page.addInitScript((record) => {
    if (localStorage.getItem("ares.config") === null) localStorage.setItem("ares.config", JSON.stringify(record));
  }, config);
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
}

function identifyIds(archive: Uint8Array): string[] {
  const text = strFromU8(unzipSync(archive)["Metadata/model_settings.config"]);
  return [...text.matchAll(/key="identify_id" value="(\d+)"/g)].map((match) => match[1]);
}

test("repeated saved labels are unique in the window's G-code and saved project", async ({ page }, info) => {
  const entries = unzipSync(readFileSync(X1C_TWO_SLOTS));
  const settings = strFromU8(entries["Metadata/model_settings.config"]).replace(
    'key="identify_id" value="69"',
    'key="identify_id" value="88"',
  );
  entries["Metadata/model_settings.config"] = strToU8(settings);
  const project = info.outputPath("repeated.3mf");
  writeFileSync(project, zipSync(entries));
  await seed(page, x1cConfig);
  await page.getByTestId("project-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const savedPath = info.outputPath("saved.3mf");
  await downloadProjectFile(page, savedPath);
  expect(identifyIds(readFileSync(savedPath))).toEqual(["88", "89"]);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 240_000 });
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("button", { name: "Export G-code file", exact: true }).click(),
  ]);
  const gcodePath = info.outputPath("out.gcode");
  await download.saveAs(gcodePath);
  const gcode = readFileSync(gcodePath, "utf8");
  expect(gcode.match(/^; model label id: (.*)$/m)?.[1]).toBe("88,89");
});

test("brim-ears keeps the first saved label and allocates the repeated one", async ({ page }, info) => {
  await seed(page, FIRST_RUN_CONFIG);
  await page.getByTestId("project-input").setInputFiles(BRIM_EARS);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const savedPath = info.outputPath("brim-ears.3mf");
  await downloadProjectFile(page, savedPath);
  expect(identifyIds(readFileSync(savedPath))).toEqual(["14", "15"]);
});
