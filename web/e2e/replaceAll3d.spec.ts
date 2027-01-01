import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";

const root = fileURLToPath(new URL("../../", import.meta.url));
const PAINTED = "tests/parity/painted-beam/painted-split-beam-on.3mf";
const TETRA = `${root}tests/parity/irregular-tetrahedron.stl`;
const list = (page: Page) => page.getByTestId("object-list");
const objectMenu = (page: Page) => page.getByRole("menu", { name: "Object menu", exact: true });
const more = (page: Page) => page.getByRole("menu", { name: "More", exact: true });

async function openMore(page: Page) {
  const row = list(page).locator(".object-row[data-object-id]").first();
  if ((await list(page).locator(".object-row.object-part").count()) === 0)
    await row.getByRole("button", { name: "Toggle parts" }).click();
  const parts = list(page)
    .locator(".object-row.object-part")
    .filter({ hasText: /base-box\.stl|overlay-box\.stl/ });
  await expect(parts).toHaveCount(2);
  await parts.nth(0).click();
  await parts.nth(1).click({ modifiers: ["Control"] });
  await parts.nth(1).click({ button: "right" });
  await objectMenu(page).getByRole("menuitem", { name: "More", exact: true }).click();
  return more(page);
}

test("Replace all with 3D files matches the chosen files by source name and shows the status", async ({ page }) => {
  test.setTimeout(300_000);
  await openApp(page);
  await importAppFixture(page, "painted-split-beam-on.3mf", new Uint8Array(readFileSync(`${root}${PAINTED}`)));
  const before = await uiProbe(page);
  const menu = await openMore(page);
  const entry = menu.getByRole("menuitem", { name: "Replace all with 3D files...", exact: true });
  await expect(entry).toBeEnabled();
  const [chooser] = await Promise.all([page.waitForEvent("filechooser"), entry.click()]);
  await chooser.setFiles([
    { name: "base-box.stl", mimeType: "model/stl", buffer: readFileSync(TETRA) },
    { name: "overlay-box.stl", mimeType: "model/stl", buffer: readFileSync(TETRA) },
  ]);
  const dialog = page.getByRole("dialog", { name: "Replaced volumes" });
  await expect(dialog).toContainText("✔ Replaced base-box.stl.");
  await expect(dialog).toContainText("✔ Replaced overlay-box.stl.");
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect
    .poll(async () => (await uiProbe(page)).objects[0]!.volumes.map((volume) => volume.indexCount))
    .toEqual([12, 12]);
  expect((await uiProbe(page)).objects[0]!.volumes.map((volume) => volume.name)).toEqual(
    before.objects[0]!.volumes.map((volume) => volume.name),
  );
});
