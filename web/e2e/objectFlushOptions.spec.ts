// The object menu's Flush Options (MenuFactory::append_menu_items_flush_options, GUI_Factories.cpp:1195-1278): shown
// when the current plate holds the object and uses more than one filament, each item enabled by the process'
// enable_prime_tower, checked from the object's key or else the process', and a click writes the negation on the
// object. The oracle is Native CLI on the browser's save in each lane: the save holds the object keys. The CLI prints
// the config groups the save does not store (OrcaSlicer.cpp:3202-3205); withoutCliGroups drops those lines. The
// empty print_compatible_printers line is compared as both the browser slice and the CLI print it.
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";
import { test } from "./failureDiagnostics";
import { slicePlate } from "./mixedFilamentProject";
import { normalize } from "./orcaGcode";
import { withoutCliGroups } from "./platerExport";
import { orcaPlate } from "./platerOracle";
import { PROJECT_CONFIG } from "./presetSelectOracle";

const fixture = fileURLToPath(new URL("../../tests/parity/mm-flush-into-infill-labels/project.3mf", import.meta.url));
const MODEL_SETTINGS = "Metadata/model_settings.config";
const lanes = ["official", "seeded"] as const;
const CUBE = "cube10.stl";
const CUBE_B = "cube10b.stl";
const INFILL = "Flush into objects' infill";
const OBJECTS = "Flush into this object";
const SUPPORT = "Flush into objects' support";
type Item = typeof INFILL | typeof OBJECTS | typeof SUPPORT;
type Keys = Record<string, Record<string, string>>;
const unedited: Keys = { [CUBE]: { extruder: "1" }, [CUBE_B]: { extruder: "2" } };

/**
 * The fixture with the project flush_into_* keys at their defaults (infill 0, objects 0, support 1) and no
 * print_compatible_printers, then `edit`. The save names its printer `<name>(input.3mf)` and has no inherits_group,
 * so Native would look that name up in the list and exit -17; with no list it accepts (OrcaSlicer.cpp:1887-1889,
 * 2959-2968).
 */
function input(info: TestInfo, edit: (config: Record<string, unknown>) => void = () => {}) {
  const files = unzipSync(readFileSync(fixture));
  const config = JSON.parse(strFromU8(files[PROJECT_CONFIG]!)) as Record<string, unknown>;
  Object.assign(config, {
    flush_into_infill: "0",
    flush_into_objects: "0",
    flush_into_support: "1",
    print_compatible_printers: [],
  });
  edit(config);
  files[PROJECT_CONFIG] = strToU8(JSON.stringify(config, null, 4));
  const path = info.outputPath("input.3mf");
  writeFileSync(path, zipSync(files));
  return path;
}

async function open(page: Page, path: string) {
  await page.goto("/");
  await expect(page.locator(".engine-dot.ready")).toBeVisible({ timeout: 60_000 });
  await page.getByTestId("import-input").setInputFiles(path);
  await expect(page.getByTestId("status")).toHaveText("Ready to slice", { timeout: 60_000 });
}

/** Right-clicks `object` in the object list; returns the object menu. */
async function objectMenu(page: Page, object: string) {
  await page.getByTestId("object-list").getByText(object, { exact: true }).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Object menu" });
  await expect(menu).toBeVisible();
  return menu;
}

/** Opens `object`'s Flush Options submenu; returns its `item`. */
async function flushItem(page: Page, object: string, item: Item) {
  const flush = (await objectMenu(page, object)).getByRole("menuitem", { name: "Flush Options", exact: true });
  await expect(flush).toBeVisible();
  await flush.click();
  return page.getByRole("menu", { name: "Flush Options" }).getByRole("menuitemcheckbox", { name: item, exact: true });
}

async function click(page: Page, object: string, item: Item) {
  await (await flushItem(page, object, item)).click();
  await expect(page.getByRole("menu", { name: "Object menu" })).toHaveCount(0);
}

/** Saves the project; returns its path and each object's metadata by name, as Save writes the object's keys. */
async function save(page: Page, info: TestInfo, name: string) {
  await page.getByRole("button", { name: "File", exact: true }).click();
  const pending = page.waitForEvent("download");
  await page.getByRole("menuitem", { name: "Save Project", exact: true }).click();
  const path = info.outputPath(`${name}.3mf`);
  await (await pending).saveAs(path);
  const xml = strFromU8(unzipSync(readFileSync(path))[MODEL_SETTINGS]!);
  const keys = await page.evaluate((text) => {
    const config = new DOMParser().parseFromString(text, "application/xml");
    return Object.fromEntries(
      Array.from(config.querySelectorAll("config > object"), (object) => {
        const entries = Array.from(object.querySelectorAll(":scope > metadata"), (item) => [
          item.getAttribute("key"),
          item.getAttribute("value"),
        ]);
        const { name: objectName, ...options } = Object.fromEntries(entries);
        return [objectName, options];
      }),
    ) as Keys;
  }, xml);
  return { path, keys };
}

/**
 * The plate's whole G-code against both Native lanes slicing the browser's save. The save stores neither the empty
 * groups nor the empty print_compatible_printers; the CLI creates both on load (OrcaSlicer.cpp:1895, 3202-3205), and
 * both the browser slice and the CLI print the empty print_compatible_printers line.
 */
async function expectNative(page: Page, info: TestInfo, name: string, saved: string) {
  const browser = normalize(await slicePlate(page, info.outputPath(`${name}.gcode`)), "Ares");
  const plater = { full_fff_config: strFromU8(unzipSync(readFileSync(saved))[PROJECT_CONFIG]!) };
  expect(JSON.parse(plater.full_fff_config)).not.toHaveProperty("print_compatible_printers");
  for (const lane of lanes) {
    const native = orcaPlate(saved, 1, lane);
    expect(native, `${lane} OrcaSlicer`).not.toBeNull();
    writeFileSync(info.outputPath(`${name}-${lane}.normalized.gcode`), native!);
    const expected = withoutCliGroups(native!, plater);
    expect(expected.split("\n")).toContain("; print_compatible_printers = ");
    expect(browser, `${name} equals ${lane} OrcaSlicer`).toBe(expected);
  }
}

const VARIANTS: { name: string; clicks: [string, Item][]; saved: Keys }[] = [
  { name: "unedited", clicks: [], saved: unedited },
  {
    name: "this-object",
    clicks: [[CUBE_B, OBJECTS]],
    saved: { ...unedited, [CUBE_B]: { extruder: "2", flush_into_objects: "1" } },
  },
  {
    name: "infill",
    clicks: [[CUBE, INFILL]],
    saved: { ...unedited, [CUBE]: { extruder: "1", flush_into_infill: "1" } },
  },
  {
    name: "this-object-and-infill",
    clicks: [
      [CUBE_B, OBJECTS],
      [CUBE, INFILL],
    ],
    saved: { [CUBE]: { extruder: "1", flush_into_infill: "1" }, [CUBE_B]: { extruder: "2", flush_into_objects: "1" } },
  },
];

for (const { name, clicks, saved } of VARIANTS) {
  test(`flush options ${name} save on their objects and slice like OrcaSlicer on the save`, async ({ page }, info) => {
    test.setTimeout(300_000);
    await open(page, input(info));
    if (clicks.length === 0)
      for (const [item, checked] of [
        [INFILL, "false"],
        [OBJECTS, "false"],
        [SUPPORT, "true"],
      ] as const) {
        await expect(await flushItem(page, CUBE_B, item)).toHaveAttribute("aria-checked", checked);
        await page.keyboard.press("Escape");
      }
    for (const [object, item] of clicks) {
      await expect(await flushItem(page, object, item)).toHaveAttribute("aria-checked", "false");
      await page.keyboard.press("Escape");
      await click(page, object, item);
      await expect(await flushItem(page, object, item)).toHaveAttribute("aria-checked", "true");
      await page.keyboard.press("Escape");
    }
    const project = await save(page, info, name);
    expect(project.keys).toEqual(saved);
    await expectNative(page, info, name, project.path);
  });
}

test("an item reads the process value when the object has none and writes its negation", async ({ page }, info) => {
  await open(page, input(info));
  await expect(await flushItem(page, CUBE, SUPPORT)).toHaveAttribute("aria-checked", "true");
  await page.keyboard.press("Escape");
  await click(page, CUBE, SUPPORT);
  await expect(await flushItem(page, CUBE, SUPPORT)).toHaveAttribute("aria-checked", "false");
  await page.keyboard.press("Escape");
  expect((await save(page, info, "support")).keys).toEqual({
    ...unedited,
    [CUBE]: { extruder: "1", flush_into_support: "0" },
  });
});

test("a plate using one filament has no Flush Options", async ({ page }, info) => {
  await open(page, input(info));
  const flush = (await objectMenu(page, CUBE_B)).getByRole("menuitem", { name: "Flush Options", exact: true });
  await expect(flush).toBeVisible();
  await page.getByRole("menuitem", { name: "Change Filament", exact: true }).click();
  await page.getByRole("menuitem", { name: /^Filament 1\b/ }).click();
  await expect(page.getByRole("menu", { name: "Object menu" })).toHaveCount(0);
  for (const object of [CUBE, CUBE_B]) {
    // The menu is busy until the session answers whether it shows Flush Options.
    await expect(await objectMenu(page, object)).toHaveAttribute("aria-busy", "false");
    await expect(page.getByRole("menuitem", { name: "Flush Options", exact: true })).toHaveCount(0);
    await page.keyboard.press("Escape");
  }
});

test("without a prime tower the items are shown disabled", async ({ page }, info) => {
  await open(
    page,
    input(info, (config) => (config.enable_prime_tower = "0")),
  );
  for (const item of [INFILL, OBJECTS, SUPPORT] as const) {
    await expect(await flushItem(page, CUBE, item)).toBeDisabled();
    await page.keyboard.press("Escape");
  }
});
