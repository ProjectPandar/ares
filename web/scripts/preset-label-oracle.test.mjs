import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";

const { presetRowPlacement } = await import("../app/src/sidebar/presetChangeLayout.ts");

const binary = process.env.ARES_VALUE_TEXT_BIN;
const variant2 = new Set([
  "outer_wall_speed",
  "inner_wall_speed",
  "sparse_infill_speed",
  "internal_solid_infill_speed",
]);

function meta(kind, key, config, dirty, multiple) {
  const base = key.split("#")[0];
  const hash = key.indexOf("#");
  const rawIndex = hash > 0 ? Number.parseInt(key.slice(hash + 1), 10) : null;
  const variantIndex =
    rawIndex === null ? null : kind === "machine" && variant2.has(base) ? Math.trunc(rawIndex / 2) : rawIndex;
  const variantKey =
    kind === "process"
      ? "print_extruder_variant"
      : kind === "filament"
        ? "filament_extruder_variant"
        : "printer_extruder_variant";
  const idKey =
    kind === "process" ? "print_extruder_id" : kind === "filament" ? "filament_extruder_id" : "printer_extruder_id";
  const variants = config[variantKey] ?? [];
  const ids = config[idKey] ?? [];
  const extruderId = variantIndex !== null && variantIndex < ids.length ? ids[variantIndex] : null;
  const variantName = variantIndex !== null && variantIndex < variants.length ? variants[variantIndex] : null;
  const countExtruder = (id) =>
    dirty.filter((dirtyKey) => {
      if (dirtyKey.split("#")[0] !== base) return false;
      const at = dirtyKey.indexOf("#");
      if (at < 0) return false;
      const index = Number.parseInt(dirtyKey.slice(at + 1), 10);
      const variant = kind === "machine" && variant2.has(base) ? Math.trunc(index / 2) : index;
      return ids[variant] === id;
    }).length;
  return {
    key,
    old: null,
    new: null,
    variant_index: variantIndex,
    extruder_id: extruderId,
    variant_name: variantName,
    dirty_variants_per_option: dirty.filter((dirtyKey) => dirtyKey.split("#")[0] === base).length,
    dirty_variants_per_extruder: extruderId === null ? 0 : countExtruder(extruderId),
    multiple_extruders: multiple,
  };
}

const H2D = {
  print_extruder_variant: [
    "Direct Drive Standard",
    "Direct Drive High Flow",
    "Direct Drive Standard",
    "Direct Drive High Flow",
  ],
  print_extruder_id: [1, 1, 2, 2],
};
const TWO_NOZZLES = { print_extruder_variant: [], print_extruder_id: [1, 2] };
const X1C = { print_extruder_variant: ["Direct Drive Standard"], print_extruder_id: [1] };
const speed = { category: "Speed", group: "Other layers speed", label: "Outer wall speed" };
const printer = { category: "Extruder 1", group: "Basic information", label: "Nozzle diameter" };

const cases = [
  ...["outer_wall_speed#0", "outer_wall_speed#1", "outer_wall_speed#2", "outer_wall_speed#3"].map((key) => ({
    kind: "process",
    key,
    dirty: ["outer_wall_speed#0", "outer_wall_speed#1", "outer_wall_speed#2", "outer_wall_speed#3"],
    config: H2D,
    multiple: true,
    option: speed,
    bbl: true,
  })),
  ...["outer_wall_speed#0", "outer_wall_speed#1"].map((key) => ({
    kind: "process",
    key,
    dirty: ["outer_wall_speed#0", "outer_wall_speed#1"],
    config: H2D,
    multiple: true,
    option: speed,
    bbl: true,
  })),
  {
    kind: "process",
    key: "outer_wall_speed#0",
    dirty: ["outer_wall_speed#0"],
    config: TWO_NOZZLES,
    multiple: true,
    option: speed,
    bbl: false,
  },
  {
    kind: "process",
    key: "outer_wall_speed",
    dirty: ["outer_wall_speed"],
    config: X1C,
    multiple: false,
    option: speed,
    bbl: true,
  },
  {
    kind: "machine",
    key: "nozzle_diameter#0",
    dirty: ["nozzle_diameter#0"],
    config: {
      printer_extruder_variant: H2D.print_extruder_variant,
      printer_extruder_id: H2D.print_extruder_id,
    },
    multiple: true,
    option: printer,
    bbl: true,
  },
];

describe("unsaved dialog row labels against the pinned UnsavedChangesDialog rule", () => {
  test("H2D variants, two nozzles without variants and X1C match the original", { timeout: 30_000 }, () => {
    if (!binary) {
      console.warn("ARES_VALUE_TEXT_BIN is not set; skipping the original label comparison");
      return;
    }
    const input = cases
      .map((entry) =>
        JSON.stringify({
          mode: "label",
          type: entry.kind,
          key: entry.key,
          dirty_options: entry.dirty,
          multiple_extruders: entry.multiple,
          bbl: entry.bbl,
          config: entry.config,
          option: entry.option,
        }),
      )
      .join("\n");
    const run = spawnSync(binary, [], { input: `${input}\n`, encoding: "utf8" });
    if (run.status !== 0) throw new Error(run.stderr || `value-text exited ${run.status}`);
    const outputs = run.stdout
      .trim()
      .split("\n")
      .map((line) => JSON.parse(line));
    let mismatches = 0;
    cases.forEach((entry, index) => {
      const row = meta(entry.kind, entry.key, entry.config, entry.dirty, entry.multiple);
      const base = presetRowPlacement(entry.kind, entry.key, undefined, undefined, entry.bbl);
      const def = {
        key: entry.key.split("#")[0],
        label: entry.option.label,
        full_label: entry.option.label,
        category: entry.option.category,
      };
      const placement = presetRowPlacement(entry.kind, entry.key, def, row, entry.bbl);
      const expected = outputs[index];
      if (
        expected.category !== placement.page ||
        expected.group !== placement.group ||
        expected.label !== placement.label
      ) {
        mismatches += 1;
        console.log(
          JSON.stringify({
            key: entry.key,
            browser: [placement.page, placement.group, placement.label],
            original: [expected.category, expected.group, expected.label],
            base: base.page,
          }),
        );
      }
    });
    console.log(`label comparison: ${cases.length} cases, ${mismatches} mismatches`);
    expect(mismatches).toBe(0);
  });
});
