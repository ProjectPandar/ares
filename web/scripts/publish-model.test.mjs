import { describe, expect, test } from "bun:test";

const { publishPageModel } = await import("../app/src/sidebar/publishModel.ts");

const def = (key, type = "float", extra = {}) => ({
  key,
  type,
  default_value: "",
  nullable: false,
  label: key,
  full_label: null,
  category: null,
  tooltip: null,
  sidetext: null,
  enum_values: [],
  enum_labels: [],
  enum_keys: [],
  min: null,
  max: null,
  mode: "simple",
  gui_type: "undefined",
  gui_flags: "",
  multiline: false,
  full_width: false,
  is_code: false,
  readonly: false,
  height: null,
  width: null,
  ratio_over: null,
  max_literal: null,
  aliases: [],
  shortcut: [],
  printer_technology: "any",
  ...extra,
});

const keys = (extra = {}) => ({
  allowlist: [],
  denylist: [],
  mixed_keys: [],
  full_keys: [],
  print_options_with_variant: [],
  ...extra,
});

const model = (input) =>
  publishPageModel({
    defs: new Map(),
    keys: keys(),
    printer: {},
    filament: {},
    process: {},
    dirtyKeys: [],
    usedSlots: [],
    ...input,
  });

const rows = (tab, group) => tab?.groups.find((item) => item.title === group)?.rows ?? [];
const row = (tab, id) => tab?.groups.flatMap((group) => group.rows).find((item) => item.id === id);

describe("publish dialog page model", () => {
  test("printer rows come from the Retraction and Z-Hop groups, not the core allowlist", () => {
    const tab = model({
      defs: new Map([
        ["retraction_length", def("retraction_length", "float", { sidetext: "mm" })],
        ["wipe", def("wipe", "bool")],
        ["compatible_printers", def("compatible_printers", "strings")],
        ["no_label", def("no_label", "float", { label: "" })],
      ]),
      printer: { retraction_length: ["0.8"], wipe: ["0"] },
      printerExtruders: [{ title: "Extruder", variant: 0 }],
    }).tabs.find((item) => item.section === "printer");
    expect(rows(tab, "Retraction").map((item) => item.id)).toEqual(["retraction_length#0", "wipe#0"]);
    expect(rows(tab, "Z-Hop")).toEqual([]);
  });

  test("material dirty ticks match the row key or base#slot, not the value fallback column", () => {
    const defs = new Map([
      ["filament_retraction_length", def("filament_retraction_length", "floats", { sidetext: "mm" })],
    ]);
    const result = model({
      defs,
      keys: keys({ print_options_with_variant: [] }),
      filament: {
        filament_settings_id: ["A", "B"],
        filament_type: ["PLA", "PLA"],
        filament_colour: ["#111111", "#222222"],
        filament_retraction_length: ["0.8"],
      },
      dirtyKeys: ["filament_retraction_length#0"],
      usedSlots: [0, 1],
    });
    const first = result.tabs.find((tab) => tab.id === "filament:0");
    const second = result.tabs.find((tab) => tab.id === "filament:1");
    expect(row(first, "filament_retraction_length")?.ticked).toBe(true);
    expect(row(second, "filament_retraction_length")?.ticked).toBe(false);
    expect(row(second, "filament_retraction_length")?.value).toBe("0.8");
  });

  test("process indexed rows stay on the page with the layout opt id unless the key is a variant and extruders exist", () => {
    const defs = new Map([
      ["initial_layer_speed", def("initial_layer_speed", "floats_nullable")],
      ["wall_loops", def("wall_loops", "int")],
    ]);
    const withoutExtruders = model({
      defs,
      keys: keys({ print_options_with_variant: ["initial_layer_speed"] }),
      process: { initial_layer_speed: ["30"], wall_loops: "2" },
      processExtruders: [],
    });
    expect(withoutExtruders.tabs.some((tab) => tab.id.startsWith("process:extruder"))).toBe(false);
    const page = withoutExtruders.tabs.find((tab) => tab.id === "process:page:Speed");
    expect(row(page, "initial_layer_speed#0")?.value).toBe("30");
    expect(
      row(
        withoutExtruders.tabs.find((tab) => tab.id === "process:page:Strength"),
        "wall_loops",
      )?.value,
    ).toBe("2");

    const notVariant = model({
      defs,
      keys: keys({ print_options_with_variant: [] }),
      process: { initial_layer_speed: ["30"], wall_loops: "2" },
      processExtruders: [{ title: "Extruder", variant: 0 }],
    });
    expect(notVariant.tabs.some((tab) => tab.id.startsWith("process:extruder"))).toBe(false);
    expect(
      row(
        notVariant.tabs.find((tab) => tab.id === "process:page:Speed"),
        "initial_layer_speed#0",
      ),
    ).toBeDefined();

    const variant = model({
      defs,
      keys: keys({ print_options_with_variant: ["initial_layer_speed"] }),
      process: { initial_layer_speed: ["30"], wall_loops: "2" },
      processExtruders: [{ title: "Extruder", variant: 0 }],
    });
    const extruder = variant.tabs.find((tab) => tab.id === "process:extruder:0");
    expect(row(extruder, "initial_layer_speed#0")?.value).toBe("30");
    expect(
      row(
        variant.tabs.find((tab) => tab.id === "process:page:Speed"),
        "initial_layer_speed#0",
      ),
    ).toBeUndefined();
  });

  test("material titles, mixed labels and material colour texts follow the dialog helpers", () => {
    const result = model({
      filament: {
        filament_settings_id: ["Generic PLA @System", "@Only", "vendor/My Preset @Vendor"],
        filament_type: ["PLA", "PLA", "PLA"],
        filament_colour: ["#11223344"],
        filament_is_mixed: ["0", "0", "0", "1", "1"],
        filament_mixed_components: ["", "", "", "1,2", "1,2"],
        filament_mixed_sublayer_ratios: ["", "", "", "0,1", ""],
        filament_mixed_gradient: ["0", "0", "0", "0", "1"],
      },
      usedSlots: [0, 1, 2, 3, 4],
    });
    expect(result.tabs.find((tab) => tab.id === "filament:0")?.title).toBe("Generic PLA");
    expect(result.tabs.find((tab) => tab.id === "filament:1")?.title).toBe("@Only");
    expect(result.tabs.find((tab) => tab.id === "filament:2")?.title).toBe("My Preset");
    expect(
      row(
        result.tabs.find((tab) => tab.id === "filament:0"),
        "filament_colour",
      )?.value,
    ).toBe("#11223344");
    expect(
      row(
        result.tabs.find((tab) => tab.id === "filament:1"),
        "filament_colour",
      )?.value,
    ).toBe("");
    expect(result.tabs.find((tab) => tab.id === "filament:3")?.title).toBe("1 (50%) + 2 (50%)");
    expect(result.tabs.find((tab) => tab.id === "filament:4")?.title).toBe("1 → 2");
  });
});
