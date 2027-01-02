import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { importAppFixture, openApp } from "./platerOpsOracle";
import { dialog, input, openSpace, ready, rows } from "./speedDialSupport";

test("layers percent phase: placeholder, whitespace, Backspace, Escape, empty/invalid Enter and jump", async ({
  page,
}) => {
  test.setTimeout(180_000);
  await openApp(page);
  const bytes = new Uint8Array(
    readFileSync(fileURLToPath(new URL("../../tests/parity/planar-cut/clone-single.3mf", import.meta.url))),
  );
  await importAppFixture(page, "clone-single.3mf", bytes);
  await page.getByRole("navigation").getByRole("button", { name: "Slice plate", exact: true }).click();
  await expect(page.getByTestId("status")).toContainText("Slice complete", { timeout: 120_000 });
  await expect(page).toHaveURL(/#\/preview/);
  const layers = Number(await page.getByTestId("layer-count").textContent());

  await openSpace(page);
  await input(page).fill("Go to layer");
  await expect(rows(page).first()).toHaveAttribute("data-id", "go_to_layer");
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toBeVisible();
  await expect(input(page)).toBeFocused();
  await expect(input(page)).toHaveAttribute("placeholder", "Go to layer % (0-100)");
  await expect(page.getByTestId("speed-dial-empty")).toHaveText("Enter a layer percentage (0-100)");
  await expect(page.getByTestId("speed-dial-count")).toHaveCount(0);

  await input(page).fill("25");
  await expect(page.getByTestId("speed-dial-empty")).toHaveText("Go to 25% of the layer range");
  await input(page).press("Backspace");
  await expect(input(page)).toHaveValue("2");
  await expect(page.getByTestId("speed-dial-empty")).toHaveText("Go to 2% of the layer range");

  await input(page).fill("");
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toBeVisible();
  await expect(input(page)).toHaveAttribute("placeholder", "Go to layer % (0-100)");

  await input(page).fill("150");
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toBeVisible();

  await page.keyboard.press("Escape");
  await expect(input(page)).toHaveAttribute("placeholder", "Search actions");
  await expect(input(page)).toHaveValue("");
  await expect(dialog(page)).toBeVisible();

  await input(page).fill("Go to layer");
  await page.keyboard.press("Enter");
  await input(page).fill("25");
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  const expected = Math.round((25 / 100) * (layers - 1)) + 1;
  await expect(page.getByRole("slider", { name: "Top layer", exact: true })).toHaveAttribute(
    "aria-valuenow",
    String(expected),
  );
  await expect(page.getByRole("slider", { name: "Top layer", exact: true })).toHaveAttribute(
    "aria-valuetext",
    /^Layer /,
  );
});

test("tabs phase: placeholder, two Ares tabs, no pins, filter, Backspace, No tabs match, Escape and Enter", async ({
  page,
}) => {
  await ready(page);
  await page.getByRole("link", { name: "Preview", exact: true }).click();
  await expect(page).toHaveURL(/#\/preview/);
  await openSpace(page);
  await input(page).fill("Go to tab");
  await expect(rows(page).first()).toHaveAttribute("data-id", "go_to_tab");
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toBeVisible();
  await expect(input(page)).toBeFocused();
  await expect(input(page)).toHaveAttribute("placeholder", "Go to tab");
  await expect(page.getByTestId("speed-dial-count")).toHaveText("Tabs: 2");
  await expect(rows(page)).toHaveCount(2);
  await expect(rows(page).nth(0)).toContainText("Prepare");
  await expect(rows(page).nth(1)).toContainText("Preview");
  await expect(page.getByTestId("speed-dial-pin")).toHaveCount(0);

  await input(page).fill("prep");
  await expect(page.getByTestId("speed-dial-count")).toHaveText("Matching tabs: 1");
  await expect(rows(page)).toHaveCount(1);
  await expect(rows(page).first()).toContainText("Prepare");
  await input(page).press("Backspace");
  await expect(input(page)).toHaveValue("pre");
  await expect(page.getByTestId("speed-dial-count")).toHaveText("Matching tabs: 2");
  await expect(rows(page)).toHaveCount(2);
  await page.getByTestId("speed-dial-clear").click();
  await expect(input(page)).toHaveValue("");
  await expect(input(page)).toHaveAttribute("placeholder", "Go to tab");
  await expect(rows(page)).toHaveCount(2);

  await input(page).fill("zzz");
  await expect(page.getByTestId("speed-dial-empty")).toHaveText("No tabs match");
  await expect(page.getByTestId("speed-dial-count")).toHaveCount(0);

  await input(page).fill("");
  await page.keyboard.press("Escape");
  await expect(input(page)).toHaveAttribute("placeholder", "Search actions");
  await expect(input(page)).toHaveValue("");
  await expect(dialog(page)).toBeVisible();

  await input(page).fill("Go to tab");
  await page.keyboard.press("Enter");
  await expect(input(page)).toHaveAttribute("placeholder", "Go to tab");
  await page.keyboard.press("Enter");
  await expect(dialog(page)).toHaveCount(0);
  await expect(page).toHaveURL(/#\/prepare/);
});
