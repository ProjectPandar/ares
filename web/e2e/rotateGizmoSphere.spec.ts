import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { FIXTURE, prismProject } from "./prismProject";
import { shownTab } from "./shownTab";

const artifacts = fileURLToPath(new URL("../../target/web-e2e/rotate-gizmo-sphere/", import.meta.url));
/** `GLGizmoRotate::Offset` (GLGizmoRotate.cpp:49). */
const OFFSET = 5;

type Ring = { center: [number, number, number]; radius: number };

const ring = async (page: Page) =>
  (JSON.parse((await shownTab(page).getByTestId("viewport").getAttribute("data-gizmo")) ?? "{}") as { ring?: Ring })
    .ring ?? null;

test("the rotate gizmo rings circle the selection's bounding sphere, like GLGizmoRotate", async ({ page }) => {
  rmSync(artifacts, { recursive: true, force: true });
  mkdirSync(artifacts, { recursive: true });
  // The prism's (0, 0, 0) corner at (100, 100, 0).
  const project = `${artifacts}prism.3mf`;
  writeFileSync(project, prismProject("1 0 0 0 1 0 0 0 1 100 100 0"));

  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page.getByTestId("import-input").setInputFiles(project);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
  const object = page.getByTestId("object-list").getByRole("treeitem").nth(1);
  await object.click();
  await expect(object).toHaveAttribute("aria-selected", "true");
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Rotate", exact: true }).click();

  // GLGizmoRotate::init_data_from_selection (GLGizmoRotate.cpp:235-249): the rings circle
  // Selection::get_bounding_sphere (Selection.cpp:1203-1236) at `Offset` beyond its radius. The
  // prism's smallest sphere is centred on the triangle's circumcentre at mid-height,
  // 10² + 4.875² = 11.125², so its radius is √(11.125² + 5²). The box sphere would be centred at
  // (110, 108, 5) with radius √(10² + 8² + 5²).
  const expected = { center: [110, 104.875, 5], radius: OFFSET + Math.hypot(11.125, 5) };
  await expect.poll(() => ring(page)).not.toBeNull();
  const shown = (await ring(page))!;
  writeFileSync(
    `${artifacts}ring.json`,
    `${JSON.stringify({ fixture: `${FIXTURE} with the asymmetric prism`, expected, shown }, null, 2)}\n`,
  );
  await page.screenshot({ path: `${artifacts}rotate-gizmo.png` });
  shown.center.forEach((value, axis) =>
    expect(value, `ring centre ${"xyz"[axis]}`).toBeCloseTo(expected.center[axis], 3),
  );
  expect(shown.radius, "ring radius").toBeCloseTo(expected.radius, 3);
});
