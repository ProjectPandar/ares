import { describe, expect, test } from "bun:test";

const { applyPublishSelection } = await import("../app/src/state/publishDialogSelection.ts");
const { applySlotViews, slotViewValues } = await import("../app/src/state/publishDialogValues.ts");

const row = (id, kind = "setting", ticked = false) => ({
  id,
  label: id,
  value: "",
  unit: "",
  ticked,
  bold: ticked,
  kind,
});

const model = {
  tabs: [
    {
      id: "process:extruder:0",
      title: "Extruder 1",
      section: "process",
      groups: [{ title: "Quality", rows: [row("layer_height#0", "setting", true)] }],
    },
    {
      id: "process:extruder:1",
      title: "Extruder 2",
      section: "process",
      groups: [{ title: "Quality", rows: [row("layer_height#1")] }],
    },
    {
      id: "filament:0",
      title: "PLA",
      section: "filament",
      slot: 0,
      groups: [
        {
          title: "Material",
          rows: [row("filament_colour", "color"), row("filament_type", "type")],
        },
        { title: "Retraction", rows: [row("filament_long_retractions_when_cut", "setting", true)] },
      ],
    },
    {
      id: "filament:1",
      title: "PETG",
      section: "filament",
      slot: 1,
      groups: [{ title: "Material", rows: [row("filament_colour", "color"), row("filament_type", "type")] }],
    },
    { id: "filament:2", title: "1 (50%) + 2 (50%)", section: "filament", slot: 2, mixed: true, groups: [] },
  ],
};

const keys = {
  allowlist: [],
  denylist: [],
  mixed_keys: ["filament_mixed_components", "filament_mixed_sublayer_ratios"],
  full_keys: [],
  print_options_with_variant: ["layer_height"],
};
const values = {
  filament_is_mixed: ["0", "0", "1"],
  filament_mixed_components: ["", "", "1,2"],
  filament_colour: ["#F2754E", "#00FF00", "#80BB22"],
};

const entry = (extra) => ({
  material: { filament_type: "PLA", filament_vendor: "", filament_id: "", setting_id: "", name: "" },
  slot: 0,
  keys: [],
  full: false,
  full_keys: [],
  publish_type: false,
  type: "",
  publish_color: false,
  color: "",
  ...extra,
});

describe("publish dialog remembered selection", () => {
  test("fresh defaults use dirty ticks", () => {
    const state = applyPublishSelection(model, keys, values, null);
    expect([...state.checked]).toEqual(["layer_height#0"]);
    expect(state.materials[0].keys.filament_long_retractions_when_cut).toBe(true);
  });

  test("legacy process keys select every extruder of that setting", () => {
    const pending = { keys: ["layer_height#0"], material: [], legacy: true };
    const state = applyPublishSelection(model, keys, values, pending);
    expect([...state.checked].sort()).toEqual(["layer_height#0", "layer_height#1"]);
    const literal = applyPublishSelection(model, keys, values, { ...pending, legacy: false });
    expect([...literal.checked]).toEqual(["layer_height#0"]);
  });

  test("material entries seed physical rows and mixed propagation", () => {
    const pending = {
      keys: [],
      legacy: false,
      material: [
        entry({
          slot: 0,
          keys: ["filament_long_retractions_when_cut"],
          publish_type: true,
          publish_type_value: "PLA",
          publish_color: true,
          color: "#F2754E",
        }),
        entry({ slot: 2, keys: ["filament_mixed_components"] }),
      ],
    };
    const state = applyPublishSelection(model, keys, values, pending);
    expect(state.materials[2].enable).toBe(true);
    expect(state.materials[1].enable).toBe(true);
    expect(state.materials[1].full).toBe(true);
    expect(state.materials[0].enable).toBe(true);
    expect(state.materials[0].keys.filament_long_retractions_when_cut).toBe(true);
    expect(state.materials[0].type).toBe(true);
    expect(state.materials[0].color).toBe(true);
  });

  test("full publish entry enables full without selecting rows", () => {
    const pending = { keys: [], legacy: false, material: [entry({ slot: 1, full: true })] };
    const state = applyPublishSelection(model, keys, values, pending);
    expect(state.materials[1].enable).toBe(true);
    expect(state.materials[1].full).toBe(true);
    expect(state.materials[1].type).toBe(false);
    expect(state.materials[0].enable).toBe(false);
  });
});

describe("publish slot view values", () => {
  test("slot views carry the gradient range, curve and per-part fields", () => {
    const values = slotViewValues([
      {
        preset: "Bambu PLA Basic @BBL X1C",
        colour: "#112233",
        colours: ["#112233"],
        gradient: false,
        isMixed: true,
        mixedGradient: true,
        mixedGradientRange: "0.2,0.8",
        mixedGradientReversed: false,
        gradientRamp: ["#000000", "#FFFFFF"],
        mixedGradientCurve: "0,0.15|1,0.85",
        mixedGradientPerPart: true,
        components: [1, 2],
        percentages: [60, 40],
      },
    ]);
    expect(values.filament_mixed_gradient).toEqual(["1"]);
    expect(values.filament_mixed_gradient_range).toEqual(["0.2,0.8"]);
    expect(values.filament_mixed_gradient_curve).toEqual(["0,0.15|1,0.85"]);
    expect(values.filament_mixed_gradient_per_part).toEqual(["1"]);
    expect(values.filament_mixed_components).toEqual(["1,2"]);
    expect(values.filament_mixed_sublayer_ratios).toEqual(["0.6000,0.4000"]);
  });
});

describe("publish slot view precedence", () => {
  test("the session slot view replaces the opened file's gradient arrays", () => {
    const merged = applySlotViews(
      {
        filament_mixed_gradient: ["1"],
        filament_mixed_gradient_range: ["0.1,0.9"],
        filament_mixed_gradient_curve: ["0,0.1|1,0.9"],
        filament_mixed_gradient_per_part: ["1"],
      },
      [
        {
          preset: "Bambu PLA Basic @BBL X1C",
          colour: "#112233",
          colours: ["#112233"],
          gradient: false,
          isMixed: true,
          mixedGradient: false,
          mixedGradientRange: "",
          mixedGradientReversed: false,
          gradientRamp: [],
          mixedGradientCurve: "",
          mixedGradientPerPart: false,
          components: [1, 2],
          percentages: [60, 40],
        },
      ],
    );
    expect(merged.filament_mixed_gradient).toEqual(["0"]);
    expect(merged.filament_mixed_gradient_range).toEqual([""]);
    expect(merged.filament_mixed_gradient_curve).toEqual([""]);
    expect(merged.filament_mixed_gradient_per_part).toEqual(["0"]);
    expect(merged.filament_mixed_components).toEqual(["1,2"]);
    expect(merged.filament_mixed_sublayer_ratios).toEqual(["0.6000,0.4000"]);
  });
});
