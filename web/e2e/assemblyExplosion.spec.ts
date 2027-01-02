import { readFileSync, writeFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { ASSEMBLED, clickPart, enterAssembly, host, PAIR, picks, selection, tree } from "./assemblyPage";
import { test } from "./failureDiagnostics";
import { downloadProjectFile } from "./projectDownload";
import { shownTab } from "./shownTab";

type Part = { object: number; instance: number; volume: number; matrix: number[] };
const CONFIG = "Metadata/model_settings.config";
const parts = async (page: Page) => JSON.parse((await host(page).getAttribute("data-assembly")) ?? "[]") as Part[];
const translation = ({ matrix }: Part) => matrix.slice(12, 15);
const ratio = (page: Page) => page.getByRole("spinbutton", { name: "Explosion Ratio", exact: true });
async function explode(page: Page, value: string) {
  await ratio(page).fill(value);
  await ratio(page).press("Enter");
  await expect(ratio(page)).toHaveValue(Number(value).toFixed(2));
}
const ctrlWheel = (page: Page, deltaY: number) =>
  host(page)
    .locator("canvas")
    .evaluate((canvas, delta) => {
      canvas.dispatchEvent(new WheelEvent("wheel", { deltaY: delta, ctrlKey: true, bubbles: true, cancelable: true }));
    }, deltaY);

test("ratio 2 moves every part by its own offset and Return resets it", async ({ page }) => {
  test.setTimeout(120_000);
  await enterAssembly(page);
  const base = await parts(page);
  const scene = JSON.parse((await shownTab(page).locator(".viewport").getAttribute("data-instances"))!).probe as {
    objects: { volumes: { matrix: number[] }[] }[];
  };
  await expect(ratio(page)).toHaveValue("1.00");
  await explode(page, "2");
  await expect
    .poll(async () =>
      (await parts(page)).every((part, index) => {
        const m = base[index]!.matrix;
        const v = scene.objects[part.object]!.volumes[part.volume]!.matrix.slice(12, 15);
        const expected = [...m];
        for (const axis of [0, 1, 2])
          expected[12 + axis] = m[axis]! * v[0]! + m[4 + axis]! * v[1]! + m[8 + axis]! * v[2]! + m[12 + axis]!;
        return part.matrix.every((value, i) => Math.abs(value - expected[i]!) < 1e-6);
      }),
    )
    .toBe(true);
  await page.getByRole("button", { name: "Return", exact: true }).click();
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(ratio(page)).toHaveValue("1.00");
});

test("the assemble offset of an instance takes part in the exploded view", async ({ page }, info) => {
  test.setTimeout(180_000);
  const entries = unzipSync(readFileSync(ASSEMBLED));
  entries[CONFIG] = strToU8(strFromU8(entries[CONFIG]!).replace('offset="0 0 0"', 'offset="5 -3 2"'));
  const path = info.outputPath("offset.3mf");
  writeFileSync(path, zipSync(entries));
  await enterAssembly(page, path);
  const base = (await parts(page)).map(translation);
  await explode(page, "3");
  await expect
    .poll(async () =>
      (await parts(page)).map((part, index) =>
        translation(part).map((value, axis) => Number((value - base[index]![axis]!).toFixed(6))),
      ),
    )
    .toEqual([
      [10, -6, 4],
      [0, 0, 0],
      [0, 0, 0],
    ]);
});

test("Ctrl + wheel changes the ratio by 0.01 between 1 and 3 and does not zoom", async ({ page }) => {
  test.setTimeout(120_000);
  await enterAssembly(page);
  const distance = async () => JSON.parse((await host(page).getAttribute("data-camera"))!).distance as number;
  const before = await distance();
  await ctrlWheel(page, 100);
  await ctrlWheel(page, -100);
  await expect(ratio(page)).toHaveValue("1.01");
  await explode(page, "3");
  await ctrlWheel(page, -100);
  await ctrlWheel(page, 100);
  await expect(ratio(page)).toHaveValue("2.99");
  await expect(host(page)).not.toHaveAttribute("data-drawing");
  expect(await distance()).toBe(before);
});

test("a part is picked at its exploded place", async ({ page }) => {
  test.setTimeout(120_000);
  await enterAssembly(page);
  await page.getByRole("combobox", { name: "Selection Mode", exact: true }).selectOption("part");
  const place = async () => (await picks(page)).find((item) => item.volume === 511)!;
  const before = await place();
  await explode(page, "3");
  await expect
    .poll(async () => {
      const now = await place();
      return Math.hypot(now.x - before.x, now.y - before.y);
    })
    .toBeGreaterThan(20);
  await clickPart(page, 511);
  await expect.poll(() => selection(page)).toEqual([{ object: 500, volume: 511, instance: 0 }]);
});

test("Color Painting hides the bar and the parts stay exploded", async ({ page }) => {
  test.setTimeout(120_000);
  await enterAssembly(page);
  await page.getByRole("button", { name: "Add one filament", exact: true }).click();
  await tree(page).locator('[data-object-id="500"]').getByRole("button", { name: "Toggle parts" }).click();
  await tree(page).getByRole("treeitem").filter({ hasText: "Instance 1" }).first().click();
  await explode(page, "2");
  const exploded = await parts(page);
  await host(page).locator("canvas").focus();
  await page.keyboard.press("n");
  await expect(page.getByRole("heading", { name: "Color Painting", exact: true })).toBeVisible();
  await expect(ratio(page)).toHaveCount(0);
  expect(await parts(page)).toEqual(exploded);
  await page.keyboard.press("n");
  await expect(ratio(page)).toHaveValue("2.00");
});

test("New Project resets the ratio", async ({ page }) => {
  test.setTimeout(120_000);
  await enterAssembly(page);
  await explode(page, "2");
  await page.getByRole("button", { name: "File", exact: true }).click();
  await page.getByRole("menuitem", { name: "New Project", exact: true }).click();
  await expect(host(page)).toHaveAttribute("data-assemble-view", "off");
  await page.getByTestId("import-input").setInputFiles(PAIR);
  await page.getByRole("button", { name: "Assembly View", exact: true }).click();
  await expect(host(page)).toHaveAttribute("data-assemble-view", "on");
  await expect(ratio(page)).toHaveValue("1.00");
});

test("an exploded view is saved with the same assemble transforms", async ({ page }, info) => {
  test.setTimeout(180_000);
  await enterAssembly(page, ASSEMBLED);
  const items = async (name: string) => {
    const path = info.outputPath(name);
    await downloadProjectFile(page, path);
    return strFromU8(unzipSync(readFileSync(path))[CONFIG]!).match(/<assemble_item[^>]*>/g);
  };
  const plain = await items("plain.3mf");
  expect(plain).toHaveLength(3);
  await explode(page, "2");
  expect(await items("exploded.3mf")).toEqual(plain);
});
