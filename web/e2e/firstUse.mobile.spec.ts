import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { openProject } from "./phoneProject";
import { swipe } from "./touch";
import { downloadProjectFile } from "./projectDownload";

const DIR = fileURLToPath(new URL("../../target/web-e2e/first-use/", import.meta.url));

/** What a finger cannot use in the shown part of the page: outside the screen, covered, or smaller than 44 px. */
async function unusable(page: Page, mode: "now" | "reachable" = "now") {
  return page.evaluate((checkMode) => {
    const found: string[] = [];
    const sidebarOpen = document.querySelector('.sidebar[data-open="true"]') !== null;
    for (const node of document.querySelectorAll<HTMLElement>(
      "button, a[href], input, select, [role=slider], [role=treeitem]",
    )) {
      if (getComputedStyle(node).visibility === "hidden") continue;
      if (checkMode === "reachable") node.scrollIntoView({ block: "nearest", inline: "nearest" });
      const box = node.getBoundingClientRect();
      if (box.width === 0 || box.height === 0) continue;
      if (checkMode === "now" && (box.bottom <= 0 || box.top >= innerHeight)) continue;
      if (sidebarOpen && !node.closest(".sidebar, .titlebar")) continue;
      const named = node.getAttribute("aria-label") ?? node.title ?? node.textContent?.trim().slice(0, 40);
      const name = named || node.outerHTML.slice(0, 200);
      const x = box.left + box.width / 2;
      const y = box.top + box.height / 2;
      if (box.left < -1 || box.right > innerWidth + 1) found.push(`outside: ${name}`);
      else if (!node.contains(document.elementFromPoint(x, y)) && document.elementFromPoint(x, y) !== node)
        found.push(`covered: ${name}`);
      if (
        Math.min(box.width, box.height) < 44 &&
        !(node instanceof HTMLInputElement && node.type === "checkbox") &&
        !node.closest(".view-cube")
      )
        found.push(`small ${Math.round(box.width)}x${Math.round(box.height)}: ${name}`);
    }
    return [...new Set(found)];
  }, mode);
}

test("the first use on a phone", async ({ page }) => {
  test.setTimeout(300_000);
  mkdirSync(DIR, { recursive: true });
  const report: Record<string, string[]> = {};
  const step = async (name: string) => {
    await page.screenshot({ path: `${DIR}${Object.keys(report).length + 1}-${name}.png` });
    report[name] = await unusable(page, "reachable");
    console.log("STEP", name, JSON.stringify(report[name]));
  };
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await step("opened");
  await openProject(page);
  await step("imported");
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "cube10" }).first().click();
  const sidebar = page.getByTestId("sidebar");
  if ((await sidebar.getAttribute("data-open")) === "true")
    await page.getByRole("button", { name: "Settings panel", exact: true }).click();
  await expect(sidebar).toHaveAttribute("data-open", "false");
  await step("sidebar-closed");
  const canvas = (await page.getByTestId("viewport").first().locator("canvas").boundingBox())!;
  const c = { x: canvas.x + canvas.width / 2, y: canvas.y + canvas.height / 2 };
  await swipe(page, { x: c.x - 20, y: c.y }, { x: c.x + 20, y: c.y });
  await swipe(page, { x: c.x, y: c.y - 20 }, { x: c.x + 30, y: c.y });
  await step("moved");
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  await step("sliced");
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page.getByTestId("toolpaths-pending")).toHaveCount(0);
  await step("preview");
  const thumb = page.getByRole("slider", { name: "Top layer", exact: true });
  const box = (await thumb.boundingBox())!;
  await swipe(
    page,
    { x: box.x + box.width / 2, y: box.y + box.height / 2 },
    { x: box.x + box.width / 2, y: box.y - 20 },
  );
  await page.waitForTimeout(200);
  await step("layer-slider");
  const gcode = page.waitForEvent("download");
  await page.getByRole("button", { name: "Export G-code file", exact: true }).click();
  await (await gcode).saveAs(`${DIR}first-use.gcode`);
  await step("exported");
  await downloadProjectFile(page, `${DIR}first-use.3mf`);
  await step("saved");
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await step("reloaded");
  const restore = page.getByRole("button", { name: /Restore/i }).first();
  if ((await restore.count()) > 0) await restore.click();
  else {
    await page.getByTestId("import-input").setInputFiles(`${DIR}first-use.3mf`);
    await expect(page.getByTestId("status")).toContainText("Ready to slice", { timeout: 60_000 });
  }
  await step("reopened");
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  await step("sliced-again");
  console.log(JSON.stringify(report, null, 1));
  expect(Object.values(report).flat(), JSON.stringify(report, null, 1)).toEqual([]);
});
