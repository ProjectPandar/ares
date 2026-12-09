import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { expect } from "@playwright/test";
import { test } from "./failureDiagnostics";

const generator = fileURLToPath(new URL("../../tests/parity/large-project-mesh/prepare.py", import.meta.url));
const template = fileURLToPath(new URL("../../tests/parity/orca_cli_ender3.3mf", import.meta.url));
const filename = "finely-tessellated-tile.3mf";

for (const [size, description] of [
  ["dense", "a densely tessellated component"],
  ["large", "a large ZIP model entry"],
]) {
  test(`opens a project with ${description}`, async ({ page }, testInfo) => {
    const project = testInfo.outputPath(filename);
    mkdirSync(dirname(project), { recursive: true });
    execFileSync(process.env.ARES_PYTHON_BIN ?? "python3", ["-I", generator, size, project, template]);

    await page.goto("/");
    await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
    await page.getByTestId("import-input").setInputFiles(project);
    const status = page.getByTestId("status");
    const loaded = page.locator(".status-right").filter({ hasText: filename });
    await expect(loaded.or(status.filter({ hasText: "Import failed:" })).first()).toBeVisible({ timeout: 120_000 });
    await expect(status).not.toHaveText("Loading model…");
    expect(await status.innerText()).not.toContain("Import failed:");
    await expect(loaded).toBeVisible();
    await expect(
      page.getByTestId("object-list").getByRole("treeitem", { name: "Finely tessellated tile", exact: true }),
    ).toBeVisible();
  });
}
