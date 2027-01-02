import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { openPainted, panel as colourPanel } from "./colourPaintingProject";
import { importAppFixture, openApp } from "./platerOpsOracle";
import { shownTab } from "./shownTab";

const fixture = (path: string) => readFileSync(fileURLToPath(new URL(`../../tests/parity/${path}`, import.meta.url)));

async function ready(page: Page) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

async function bindShortcuts(page: Page, shortcuts: Record<string, string>, cloud = false) {
  await page.evaluate(
    ({ overrides, withCloud }) => {
      const config = JSON.parse(localStorage.getItem("ares.config")!);
      config.shortcuts = overrides;
      if (withCloud)
        config.cloud = {
          hubUrl: "http://127.0.0.1:9",
          session: {
            token: "token",
            expiresAt: "2099-01-01T00:00:00Z",
            tenantId: "t1",
            tenantName: "Workshop",
            userName: "Ada",
          },
        };
      localStorage.setItem("ares.config", JSON.stringify(config));
    },
    { overrides: shortcuts, withCloud: cloud },
  );
  await page.route("http://127.0.0.1:9/**", (route) => route.abort());
  await page.reload();
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
}

test("shortcut editor lists the wired rows, leaves unimplemented rows out, and notes browser-owned Ctrl+N", async ({
  page,
}) => {
  await ready(page);
  await page.keyboard.press("?");
  const dialog = page.getByRole("dialog", { name: "Keyboard Shortcuts", exact: true });
  const row = (id: string) => dialog.locator(`[data-shortcut="${id}"]`);
  await dialog.getByRole("tab", { name: "Global", exact: true }).click();
  for (const id of ["NewProject", "GoToPrepare", "GoToPreview", "GoToDevice", "TabNext", "TabPrevious"])
    await expect(row(id)).toBeVisible();
  await expect(row("NewProject").locator("kbd")).toHaveText("Ctrl+N");
  await expect(row("NewProject")).toContainText("The browser may use this key itself");
  await expect(row("GoToPrepare").locator("kbd")).toHaveText("Unbound");
  for (const id of [
    "GoToHome",
    "GoToDesign",
    "GoToMultiDevice",
    "GoToProject",
    "GoToCalibration",
    "ShowCollisionVolumes",
    "ToggleBeltRawGcode",
    "ReloadFromDisk",
  ])
    await expect(row(id)).toHaveCount(0);
  await dialog.getByRole("tab", { name: "Prepare", exact: true }).click();
  await expect(row("CollapseSidebar").locator("kbd")).toHaveText("Shift+Tab");
  await dialog.getByRole("tab", { name: "Painting", exact: true }).click();
  await expect(row("PaintToolHeightRange").locator("kbd")).toHaveText("H");
});

test("empty-bed menu Show Labels toggles the existing label state", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "one-cube.3mf", new Uint8Array(fixture("plater-shading/one-cube.3mf")));
  await expect(page.getByTestId("object-list").getByRole("treeitem").nth(1)).toBeVisible();
  const canvas = (await shownTab(page).getByTestId("viewport").locator("canvas").boundingBox())!;
  const openMenu = async () => {
    await page.mouse.click(canvas.x + canvas.width * 0.25, canvas.y + canvas.height * 0.25, { button: "right" });
    return page.getByRole("menu", { name: "Default menu", exact: true });
  };
  let menu = await openMenu();
  const showLabels = menu.getByRole("menuitemcheckbox", { name: "Show Labels", exact: true });
  await expect(showLabels).toBeVisible();
  await expect(showLabels).toHaveAttribute("aria-checked", "false");
  await showLabels.click();
  await expect(page.locator(".object-label")).toHaveCount(1);
  await expect(page.locator(".object-label")).toBeVisible();
  await expect(page.locator(".object-label")).toHaveText("Mirror");
  menu = await openMenu();
  await expect(menu.getByRole("menuitemcheckbox", { name: "Show Labels", exact: true })).toHaveAttribute(
    "aria-checked",
    "true",
  );
  await menu.getByRole("menuitemcheckbox", { name: "Show Labels", exact: true }).click();
  await expect(page.locator(".object-label")).toHaveCount(0);
});

test("New Project Ctrl+N runs the existing new-project action", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await importAppFixture(page, "cube10.stl", new Uint8Array(fixture("cube10.stl")));
  await expect(page.getByTestId("object-list").getByRole("treeitem").nth(1)).toBeVisible();
  await page.keyboard.press("Control+n");
  const question = page.getByRole("alertdialog", { name: "Ares - Save" });
  if (await question.isVisible()) await question.getByRole("button", { name: "No", exact: true }).click();
  await expect(page.getByTestId("object-list").getByRole("treeitem")).toHaveCount(1);
  await expect(page).toHaveURL(/#\/prepare$/);
});

test("sidebar collapse arrow and Shift+Tab toggle the sidebar in Prepare and Preview", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  const sidebar = page.getByTestId("sidebar");
  await expect(sidebar).toBeVisible();
  const collapse = page.getByRole("button", { name: "Collapse sidebar", exact: true });
  await expect(collapse).toBeVisible();
  await expect(collapse).toHaveAttribute("title", "Collapse sidebar [Shift+Tab]");
  await expect(collapse).toHaveAttribute("aria-expanded", "true");
  await collapse.click();
  await expect(sidebar).toHaveAttribute("data-collapsed", "true");
  const expand = page.getByRole("button", { name: "Expand sidebar", exact: true });
  await expect(expand).toHaveAttribute("title", "Expand sidebar [Shift+Tab]");
  await expect(expand).toHaveAttribute("aria-expanded", "false");
  await page.keyboard.press("Shift+Tab");
  await expect(sidebar).toHaveAttribute("data-collapsed", "false");
  await expect(page.getByRole("button", { name: "Collapse sidebar", exact: true })).toBeVisible();
  await page.keyboard.press("Shift+Tab");
  await expect(sidebar).toHaveAttribute("data-collapsed", "true");
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page).toHaveURL(/#\/preview$/);
  await page.keyboard.press("Shift+Tab");
  await expect(sidebar).toHaveAttribute("data-collapsed", "false");
});

test("Height Range shortcut selects the Color Painting tool", async ({ page }) => {
  test.setTimeout(240_000);
  await openPainted(page);
  await page.getByTestId("object-list").getByRole("treeitem").filter({ hasText: "two-region-prism" }).first().click();
  await page
    .getByRole("toolbar", { name: "Gizmos" })
    .getByRole("button", { name: "Color Painting", exact: true })
    .click();
  const panel = colourPanel(page);
  await expect(panel).toBeVisible();
  const tools = panel.getByRole("group", { name: "Tool type", exact: true });
  await expect(tools.getByRole("button", { name: "Circle", exact: true })).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("h");
  await expect(tools.getByRole("button", { name: "Height Range", exact: true })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await expect(panel.getByText("Height range:", { exact: true })).toBeVisible();
  await page.keyboard.press("c");
  await expect(tools.getByRole("button", { name: "Circle", exact: true })).toHaveAttribute("aria-pressed", "true");
});

const BOUND = {
  go_to_preview: "Ctrl+Alt+2",
  go_to_prepare: "Ctrl+Alt+1",
  go_to_device: "Ctrl+Alt+3",
};

test("bound Go to tab shortcuts and default next/previous tab cycle existing tabs", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await bindShortcuts(page, BOUND);
  await expect(page).toHaveURL(/#\/prepare$/);
  await page.keyboard.press("Control+Alt+2");
  await expect(page).toHaveURL(/#\/preview$/);
  await page.keyboard.press("Control+Alt+1");
  await expect(page).toHaveURL(/#\/prepare$/);
  await page.keyboard.press("Control+Alt+3");
  await expect(page).toHaveURL(/#\/prepare$/);
  await page.keyboard.press("Control+Tab");
  await expect(page).toHaveURL(/#\/preview$/);
  await page.keyboard.press("Control+Tab");
  await expect(page).toHaveURL(/#\/prepare$/);
  await page.keyboard.press("Control+Shift+Tab");
  await expect(page).toHaveURL(/#\/preview$/);
  await page.keyboard.press("Control+Shift+Tab");
  await expect(page).toHaveURL(/#\/prepare$/);
});

test("Go to Device navigates to the Devices tab when signed in", async ({ page }) => {
  test.setTimeout(180_000);
  await openApp(page);
  await bindShortcuts(page, BOUND, true);
  await page.keyboard.press("Control+Alt+3");
  await expect(page).toHaveURL(/#\/devices$/);
  await expect(page.getByRole("region", { name: "Devices", exact: true })).toBeVisible();
});
