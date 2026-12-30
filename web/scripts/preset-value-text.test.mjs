import { describe, expect, test } from "bun:test";

const { presetValueText } = await import("../app/src/sidebar/presetValueText.ts");

const def = (key, type, extra = {}) => ({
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
  printer_technology: "fff",
  ...extra,
});
const defs = new Map([
  ["int_scalar", def("int_scalar", "int")],
  ["ints_plain", def("ints_plain", "ints")],
  ["ints_nullable", def("ints_nullable", "ints_nullable", { nullable: true })],
  ["bools", def("bools", "bools")],
  ["bools_nullable", def("bools_nullable", "bools_nullable", { nullable: true })],
  ["percent_scalar", def("percent_scalar", "percent")],
  ["percents", def("percents", "percents")],
  ["float_scalar", def("float_scalar", "float")],
  ["floats", def("floats", "floats")],
  ["float_or_percent", def("float_or_percent", "float_or_percent")],
  ["floats_or_percents", def("floats_or_percents", "floats_or_percents")],
  ["enum_scalar", def("enum_scalar", "enum", { enum_values: ["a", "b"], enum_labels: ["Alpha", "Beta"] })],
  ["enums", def("enums", "enums", { enum_values: ["a", "b"], enum_labels: ["Alpha", "Beta"] })],
  [
    "top_surface_pattern",
    def("top_surface_pattern", "enum", {
      enum_values: ["monotonic", "alignedrectilinear"],
      enum_labels: ["Monotonic", "Aligned Rectilinear"],
    }),
  ],
  ["strings", def("strings", "strings")],
  ["compatible_printers", def("compatible_printers", "strings")],
  ["compatible_prints", def("compatible_prints", "strings")],
  ["serialized", def("serialized", "strings", { gui_flags: "serialized" })],
  ["point", def("point", "point")],
  ["printable_area", def("printable_area", "points")],
  ["bed_exclude_area", def("bed_exclude_area", "points")],
  ["points", def("points", "points")],
]);
const text = (key, value) => presetValueText(key, value, defs);

describe("preset value text (ConfigValueFormatter.cpp get_string_value)", () => {
  test("scalars", () => {
    expect(text("missing", "1")).toBe("N/A");
    expect(text("int_scalar", "42")).toBe("42");
    expect(text("percent_scalar", "50.9")).toBe("50%");
    expect(text("float_scalar", "1.23456")).toBe("1.2346");
    expect(text("float_scalar", "2")).toBe("2");
    expect(text("float_or_percent", "50%")).toBe("50%");
    expect(text("float_or_percent", "0.2")).toBe("0.2");
    expect(text("enum_scalar", "b")).toBe("Beta");
  });

  test("vectors without an index follow the source rule", () => {
    expect(text("ints_plain", ["1", "2", "3"])).toBe("1,2,3");
    expect(text("ints_nullable", ["1", "2"])).toBe("1");
    expect(text("bools", ["0", "1"])).toBe("false");
    expect(text("bools_nullable", ["1", "0"])).toBe("true");
    expect(text("percents", ["25", "30"])).toBe("25%");
    expect(text("floats", ["0.5", "0.6"])).toBe("0.5");
    expect(text("enums", ["a", "b"])).toBe("Alpha");
    expect(text("floats_or_percents", ["10%", "20"])).toBe("10%,20");
    expect(text("strings", ["x", "y"])).toBe("x");
    expect(text("serialized", ["a", "b"])).toBe("a;b;");
    expect(text("compatible_printers", ["A", "B"])).toBe("A\nB");
    expect(text("compatible_prints", [])).toBe("All");
    expect(text("compatible_printers", ["A", "B"])).toBe("A\nB");
  });

  test("indexed entries, nil and out of range", () => {
    expect(text("bools#1", ["0", "1"])).toBe("true");
    expect(text("bools#2", ["0", "1"])).toBe("Undefined");
    expect(text("floats#1", ["0.5", "0.75"])).toBe("0.75");
    expect(text("enums#1", ["a", "b"])).toBe("Beta");
    expect(text("top_surface_pattern", "monotonic")).toBe("Monotonic");
    expect(text("top_surface_pattern", "unknown")).toBe("");
    expect(text("floats#0", ["nil", "1"])).toBe("N/A");
    expect(text("floats", ["nil", "1"])).toBe("N/A");
  });

  test("points", () => {
    expect(text("point", "1x2")).toBe("[1,2]");
    expect(text("printable_area", ["1x2", "3x4"])).toBe("1x2, 3x4");
    expect(text("printable_area", ["1.5x2.25", "3x4"])).toBe("1x2, 3x4");
    expect(text("bed_exclude_area", ["1x2", "3x4"])).toBe("1x2,3x4");
    expect(text("points", ["1x2", "3x4"])).toBe("[1,2]");
    expect(text("points#1", ["1x2", "3x4"])).toBe("[3,4]");
  });
});
