import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { expectFits, misfits } from "./touch";
import { shownTab } from "./shownTab";
import { openProject } from "./phoneProject";

const DIR = fileURLToPath(new URL("../../target/web-e2e/tool-windows/", import.meta.url));

test("a tool's window leaves the model to the finger", async ({ page }) => {
  mkdirSync(DIR, { recursive: true });
  await openProject(page);
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "cube10" }).first().click();
  await page.getByRole("button", { name: "Settings panel", exact: true }).click();
  const tools = page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button");
  const covered: string[] = [];
  for (let index = 0; index < (await tools.count()); index++) {
    const tool = tools.nth(index);
    if (!(await tool.isEnabled())) continue;
    const name = (await tool.getAttribute("aria-label")) ?? (await tool.textContent()) ?? String(index);
    await tool.click();
    await expect(tool).toHaveAttribute("aria-pressed", "true");
    const windowOf = shownTab(page).locator(".popup");
    if (await windowOf.isVisible()) {
      expect(await misfits(windowOf), name).toEqual([]);
      const canvas = (await page.getByTestId("viewport").first().locator("canvas").boundingBox())!;
      const top = await page.evaluate(
        ([x, y]) => document.elementFromPoint(x, y)?.tagName,
        [canvas.x + canvas.width / 2, canvas.y + canvas.height / 2],
      );
      if (top !== "CANVAS") covered.push(name);
      await page.screenshot({ path: `${DIR}tool-${index}.png` });
      if (name === "Cut") {
        const cut = page.locator("section.popup.cut-panel");
        await cut.evaluate((element) => element.scrollTo(0, 0));
        await expectFits(page, [cut.getByRole("button", { name: "Perform cut", exact: true })]);
      }
    }
    await page.keyboard.press("Escape");
  }
  expect(covered).toEqual([]);
});
