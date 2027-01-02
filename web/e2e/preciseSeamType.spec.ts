import { mkdirSync, readFileSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { saveProject } from "./colourPaintingProject";
import { importAppFixture, openApp, uiProbe } from "./platerOpsOracle";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const NEGATIVE = "tests/parity/saved-nonordinary-volumes/negative.3mf";
const artifacts = fileURLToPath(new URL("../../target/web-e2e/precise-seam-type/", import.meta.url));
const list = (page: Page) => page.getByTestId("object-list");
const objectMenu = (page: Page) => page.getByRole("menu", { name: "Object menu", exact: true });

async function openPartMenu(page: Page, name: string) {
  const part = list(page).locator(".object-row.object-part").filter({ hasText: name }).first();
  await part.click({ button: "right" });
  return part;
}

async function openSubmenu(page: Page, name: string) {
  await objectMenu(page).getByRole("menuitem", { name, exact: true }).click();
  return page.getByRole("menu", { name, exact: true });
}

const seamOf = async (page: Page, name: string) =>
  (await uiProbe(page)).objects[0].volumes.find((volume) => volume.name === name)?.preciseSeam ?? null;

const LABELS = [
  ["Seam Center", "precise_seam_center"],
  ["Seam Left", "precise_seam_left"],
  ["Seam Right", "precise_seam_right"],
  ["Seam Enforced", "precise_seam_enforced"],
  ["Seam Blocked", "precise_seam_blocked"],
  ["Seam Neutral", "precise_seam_neutral"],
] as const;

test("Precise Seam Type submenu switches all six subtypes, ticks current ones and undoes as Change part type", async ({
  page,
}) => {
  test.setTimeout(300_000);
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  await openApp(page);
  await importAppFixture(page, "negative.3mf", new Uint8Array(readFileSync(`${repositoryRoot}${NEGATIVE}`)));
  const toggle = list(page).getByRole("button", { name: "Toggle parts" }).first();
  if ((await list(page).locator(".object-row.object-part").count()) === 0) await toggle.click();
  await openPartMenu(page, "base-box.stl");
  const change = await openSubmenu(page, "Change Type");
  await change.getByRole("menuitemcheckbox", { name: "Precise Seam", exact: true }).click();
  await expect(change).toHaveCount(0);
  await expect.poll(() => seamOf(page, "base-box.stl")).toBe("precise_seam_center");

  // A non-Precise-Seam part has no subtype submenu.
  await openPartMenu(page, "overlay-box.stl");
  await expect(objectMenu(page).getByRole("menuitem", { name: "Precise Seam Type", exact: true })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(objectMenu(page)).toHaveCount(0);

  for (const [index, [label, wire]] of LABELS.entries()) {
    await openPartMenu(page, "base-box.stl");
    const submenu = await openSubmenu(page, "Precise Seam Type");
    await expect(submenu.getByRole("menuitemcheckbox")).toHaveText(LABELS.map(([item]) => item));
    const current = LABELS[index === 0 ? 0 : index - 1]![1];
    for (const [itemLabel, itemWire] of LABELS) {
      await expect(submenu.getByRole("menuitemcheckbox", { name: itemLabel, exact: true })).toHaveAttribute(
        "aria-checked",
        String(itemWire === current),
      );
    }
    if (index > 0) {
      await submenu.getByRole("menuitemcheckbox", { name: label, exact: true }).click();
      await expect(submenu).toHaveCount(0);
      await expect.poll(() => seamOf(page, "base-box.stl")).toBe(wire);
    } else {
      await page.keyboard.press("Escape");
    }
  }

  // Undo and redo restore the previous subtype; the next undo removes the Change Type step.
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(() => seamOf(page, "base-box.stl")).toBe("precise_seam_blocked");
  await page.keyboard.press("ControlOrMeta+Shift+z");
  await expect.poll(() => seamOf(page, "base-box.stl")).toBe("precise_seam_neutral");

  // Save and reopen keeps the chosen subtype.
  const saved = `${artifacts}neutral.3mf`;
  await saveProject(page, saved);
  await page.getByTestId("project-input").setInputFiles(saved);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const toggleAgain = list(page).getByRole("button", { name: "Toggle parts" }).first();
  if ((await list(page).locator(".object-row.object-part").count()) === 0) await toggleAgain.click();
  await expect.poll(() => seamOf(page, "base-box.stl")).toBe("precise_seam_neutral");
});
