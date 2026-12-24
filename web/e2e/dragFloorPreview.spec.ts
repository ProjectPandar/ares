import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { expect, type Page } from "@playwright/test";
import { test } from "./failureDiagnostics";
import { shownTab } from "./shownTab";

const repositoryRoot = fileURLToPath(new URL("../../", import.meta.url));
const FIELD = (page: Page, group: string, axis: "X" | "Y" | "Z") =>
  page.getByRole("textbox", { name: `${group} ${axis}`, exact: true });
const viewport = (page: Page) => shownTab(page).getByTestId("viewport");
const canvas = (page: Page) => viewport(page).locator("canvas");

async function matrices(page: Page): Promise<number[]> {
  const probe = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!) as {
    objects: { instances: { matrix: number[] }[] }[];
  };
  return probe.objects[0].instances[0].matrix;
}

async function openFixture(page: Page, fixture: string | { name: string; buffer: Buffer }) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 30_000 });
  await page
    .getByTestId("import-input")
    .setInputFiles(
      typeof fixture === "string" ? fixture : { name: fixture.name, mimeType: "model/stl", buffer: fixture.buffer },
    );
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

async function select(page: Page, name: string) {
  await page.getByTestId("object-list").getByRole("treeitem", { name }).click();
}

async function dragPreview(page: Page, name: string, play: () => Promise<void>) {
  const before = await matrices(page);
  await play();
  const preview = JSON.parse((await canvas(page).getAttribute("data-drag-matrix")) ?? "null") as number[] | null;
  await page.mouse.up();
  expect(preview, `${name}: preview matrix`).not.toBeNull();
  await expect
    .poll(async () => JSON.stringify(await matrices(page)), `${name}: commit`)
    .not.toBe(JSON.stringify(before));
  const committed = await matrices(page);
  const differences = committed.map((value, index) => Math.abs(value - preview![index]));
  expect(
    Math.max(...differences),
    `${name}: preview ${JSON.stringify(preview)} committed ${JSON.stringify(committed)}`,
  ).toBeLessThan(1e-4);
}

async function dragZDown(page: Page, factor: number) {
  const box = (await canvas(page).boundingBox())!;
  const gizmo = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as {
    center: [number, number];
    z: [number, number];
  };
  const [gx, gy] = [box.x + gizmo.z[0], box.y + gizmo.z[1]];
  const [dx, dy] = [gizmo.z[0] - gizmo.center[0], gizmo.z[1] - gizmo.center[1]];
  await page.mouse.move(gx, gy);
  await page.mouse.down();
  await page.mouse.move(gx - factor * dx, gy - factor * dy, { steps: 20 });
}

function thinPlateStl(): Buffer {
  const [x, y, z] = [25, 25, 0.04];
  const vertices = [
    [-x, -y, 0],
    [x, -y, 0],
    [x, y, 0],
    [-x, y, 0],
    [-x, -y, z],
    [x, -y, z],
    [x, y, z],
    [-x, y, z],
  ];
  const faces = [
    [0, 2, 1],
    [0, 3, 2],
    [4, 5, 6],
    [4, 6, 7],
    [0, 1, 5],
    [0, 5, 4],
    [1, 2, 6],
    [1, 6, 5],
    [2, 3, 7],
    [2, 7, 6],
    [3, 0, 4],
    [3, 4, 7],
  ];
  const lines = ["solid plate"];
  for (const face of faces) {
    lines.push("facet normal 0 0 0", "outer loop");
    for (const index of face) lines.push(`vertex ${vertices[index].join(" ")}`);
    lines.push("endloop", "endfacet");
  }
  lines.push("endsolid plate");
  return Buffer.from(lines.join("\n"));
}

test("a rotated non-box instance dragged below the bed previews the exact drop bound", async ({ page }) => {
  await openFixture(page, `${repositoryRoot}tests/parity/irregular-tetrahedron.stl`);
  await select(page, "irregular-tetrahedron.stl");
  await FIELD(page, "Rotate (absolute)", "X").fill("45");
  await FIELD(page, "Rotate (absolute)", "X").press("Enter");
  await expect(FIELD(page, "Rotate (absolute)", "X")).toHaveValue("45.00");
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Move", exact: true }).click();
  await expect(viewport(page)).toHaveAttribute("data-gizmo", /"mode":"move"/);
  await dragPreview(page, "move", () => dragZDown(page, 4));
});

test("a rotate ring drag keeps a thin plate where the commit does", async ({ page }) => {
  await openFixture(page, { name: "thin.stl", buffer: thinPlateStl() });
  await select(page, "thin.stl");
  await shownTab(page).getByRole("button", { name: "Top", exact: true }).click();
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Rotate", exact: true }).click();
  await expect(viewport(page)).toHaveAttribute("data-gizmo", /"ring":/);
  const box = (await canvas(page).boundingBox())!;
  const handles = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as {
    center: [number, number];
    z: [number, number];
    x: [number, number];
  };
  const point = (degrees: number) => {
    const [cos, sin] = [Math.cos((degrees * Math.PI) / 180), Math.sin((degrees * Math.PI) / 180)];
    return [0, 1].map(
      (axis) =>
        handles.center[axis] +
        cos * (handles.z[axis] - handles.center[axis]) +
        sin * (handles.x[axis] - handles.center[axis]),
    ) as [number, number];
  };
  const from = point(-45);
  const to = point(-30);
  await dragPreview(page, "rotate", async () => {
    await page.mouse.move(box.x + from[0], box.y + from[1]);
    await page.mouse.down();
    await page.mouse.move(box.x + to[0], box.y + to[1], { steps: 10 });
  });
});

test("a scale drag keeps a thin plate where the commit does", async ({ page }) => {
  await openFixture(page, { name: "thin.stl", buffer: thinPlateStl() });
  await select(page, "thin.stl");
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Scale", exact: true }).click();
  await expect(viewport(page)).toHaveAttribute("data-gizmo", /"mode":"scale"/);
  const box = (await canvas(page).boundingBox())!;
  const handles = JSON.parse((await viewport(page).getAttribute("data-gizmo"))!) as {
    center: [number, number];
    x: [number, number];
  };
  const [gx, gy] = [box.x + handles.x[0], box.y + handles.x[1]];
  const [dx, dy] = [handles.x[0] - handles.center[0], handles.x[1] - handles.center[1]];
  await dragPreview(page, "scale", async () => {
    await page.mouse.move(gx, gy);
    await page.mouse.down();
    await page.mouse.move(gx + 0.5 * dx, gy + 0.5 * dy, { steps: 10 });
  });
});

test("a modifier above the model part does not change the floor preview", async ({ page }) => {
  const entries = unzipSync(readFileSync(`${repositoryRoot}tests/parity/saved-nonordinary-volumes/modifier.3mf`));
  const modifier = strFromU8(entries["3D/Objects/modifier.model"]).replace(/z="10"/g, 'z="40"');
  entries["3D/Objects/modifier.model"] = strToU8(modifier);
  const file = zipSync(entries);
  const project = `${test.info().outputPath("modifier.3mf")}`;
  writeFileSync(project, file);
  await openFixture(page, project);
  await select(page, "two-region-prism");
  await page.getByRole("toolbar", { name: "Gizmos" }).getByRole("button", { name: "Move", exact: true }).click();
  await expect(viewport(page)).toHaveAttribute("data-gizmo", /"mode":"move"/);
  await dragPreview(page, "modifier", () => dragZDown(page, 4));
});
