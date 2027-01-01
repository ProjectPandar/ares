import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { seedFirstRun, test } from "./failureDiagnostics";
import { importAppFixture, openApp } from "./platerOpsOracle";
import {
  artifacts,
  closeSpace,
  dialog,
  input,
  openReference,
  openSpace,
  rowTexts,
  rows,
  speedDialProbe,
} from "./speedDialSupport";

const fixture = (path: string) => fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url));

async function runCommand(page: import("@playwright/test").Page, query: string) {
  await openSpace(page);
  await input(page).fill(query);
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
}

test("original page and Ares agree on the dynamic pool for empty and 30+ queries", async ({ browser }) => {
  test.setTimeout(240_000);
  mkdirSync(artifacts, { recursive: true });
  const app = await browser.newPage({ viewport: { width: 1600, height: 900 } });
  await seedFirstRun(app);
  await openApp(app);
  await importAppFixture(app, "clone-single.3mf", new Uint8Array(readFileSync(fixture("planar-cut/clone-single.3mf"))));
  await runCommand(app, "Add Plate");
  await runCommand(app, "Rename Plate");
  const rename = app.getByRole("dialog", { name: "Edit Plate Name" });
  await rename.getByRole("textbox", { name: "Plate name" }).fill("Side & <B>");
  await rename.getByRole("button", { name: "OK", exact: true }).click();
  await expect(app.locator(".object-row.plate-row").nth(1)).toContainText("Side & <B>");
  await app.getByRole("button", { name: "File", exact: true }).click();
  await app.getByRole("menuitem", { name: "Save Project as…", exact: true }).click();
  const saveAs = app.getByRole("dialog", { name: "Save file as" });
  await saveAs.getByRole("textbox", { name: "Project name" }).fill("Recent & 1");
  await Promise.all([app.waitForEvent("download"), saveAs.getByRole("button", { name: "Save", exact: true }).click()]);
  await expect(app.locator(".titlebar-title")).toContainText("Recent & 1");

  await openSpace(app);
  await expect(dialog(app)).toHaveAttribute("data-settings-ready", "true");
  const probe = await speedDialProbe(app);

  const reference = await browser.newPage({
    viewport: { width: 540, height: 700 },
    userAgent: "Mozilla/5.0 BBL-Slicer",
  });
  await openReference(reference, "", {
    pool: probe.actions,
    favourites: probe.favourites,
    recent: probe.recent,
    userMode: probe.userMode,
    tooltipExpanded: probe.tooltipExpanded,
  });

  const queries = [
    "",
    "l",
    "la",
    "layer",
    "la he",
    "plate 2",
    "Prune angle",
    "Side & <B>",
    "Recent & 1",
    "layer height",
    "plate",
    "go to",
    "export",
    "mode",
    "split",
    "mirror",
    "preferences",
    "prepare",
    "preview",
    "view",
    "quality",
    "speed",
    "infill",
    "support",
    "temperature",
    "nozzle",
    "filament",
    "process",
    "printer",
    "recent",
    "width",
    "height",
    "flow",
    "retract",
    "fan",
    "seam",
    "brim",
    "raft",
    "ironing",
    "overhang",
    "wall",
  ];

  for (const query of queries) {
    await reference.locator("#q").fill(query);
    const referenceRows = await rowTexts(reference, ".row");
    const referenceSections = query.trim() ? [] : await rowTexts(reference, ".dial-section");
    await input(app).fill(query);
    await expect
      .poll(async () => JSON.stringify({ rows: await rowTexts(app, '[data-testid="speed-dial-row"]') }), {
        timeout: 10_000,
      })
      .toBe(JSON.stringify({ rows: referenceRows }));
    if (!query.trim()) {
      expect(await rowTexts(app, ".sd-section")).toEqual(referenceSections);
    }
  }

  await reference.locator("#q").fill("Prune angle");
  await input(app).fill("Prune angle");
  await expect(rows(app).first()).toContainText("Prune angle");
  await expect(reference.locator(".row").first()).toContainText("Prune angle");
  const referenceBox = (await reference.locator(".launcher").boundingBox())!;
  const appBox = (await dialog(app).boundingBox())!;
  await reference.locator(".launcher").screenshot({ path: `${artifacts}original-s3.png` });
  await dialog(app).screenshot({ path: `${artifacts}ares-s3.png` });
  writeFileSync(
    `${artifacts}s3-result.json`,
    `${JSON.stringify(
      {
        queries: queries.length,
        poolSize: probe.actions.length,
        referenceBox,
        appBox,
        row: await rowTexts(reference, ".row"),
      },
      null,
      2,
    )}\n`,
  );
  await closeSpace(app);
  await reference.close();
  await app.close();
});
