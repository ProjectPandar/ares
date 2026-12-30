import type { ConfigOptionDef } from "@ares-slicer/wasm";
import { doubleToString, thumbnailsText } from "./fieldValue";

/** `double_to_string` (Field.cpp:42-70): at most four decimals, trailing zeroes dropped. */
const doubleText = (value: number) => {
  if (!Number.isFinite(value)) return "N/A";
  const result = doubleToString(value);
  return result === "0" ? "0" : result;
};

/** C++ ostream default precision (6 significant digits) used by point serialization. */
const streamText = (value: number) => {
  if (!Number.isFinite(value)) return "N/A";
  const rounded = Number(value.toPrecision(6));
  return Object.is(rounded, -0) ? "0" : String(rounded);
};

const tokenText = (value: unknown): string => {
  if (typeof value === "string") return value;
  if (typeof value === "number") return String(value);
  if (typeof value === "boolean") return value ? "1" : "0";
  if (value && typeof value === "object" && "value" in value) {
    const record = value as { value?: unknown; percent?: unknown };
    return `${record.value ?? ""}${record.percent ? "%" : ""}`;
  }
  return "";
};

const isNil = (value: unknown) =>
  value === null ||
  value === undefined ||
  value === "nil" ||
  (value && typeof value === "object" && "value" in value && (value as { value?: unknown }).value === null);

const numberPrefix = (token: string, decimal: boolean) => {
  const match = token.trim().match(decimal ? /^[+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?/i : /^[+-]?\d+/);
  return match ? Number(match[0]) : 0;
};

const boolText = (token: string) => {
  const trimmed = token.trim();
  return trimmed === "1" || trimmed.toLowerCase() === "true" ? "true" : "false";
};

const parsePoint = (value: unknown): [number, number] | null => {
  if (Array.isArray(value) && value.length >= 2) {
    const x = numberPrefix(tokenText(value[0]), true);
    const y = numberPrefix(tokenText(value[1]), true);
    return [x, y];
  }
  const token = tokenText(value);
  const match = token.match(/^\s*([+-]?(?:\d+\.?\d*|\.\d+))\s*[,x]\s*([+-]?(?:\d+\.?\d*|\.\d+))/i);
  if (!match) return null;
  return [Number(match[1]), Number(match[2])];
};

const rawList = (value: unknown): unknown[] => (Array.isArray(value) ? value : [value]);

const pointText = (value: unknown, thumbnails: boolean, serialized: boolean) => {
  const points = rawList(value)
    .map(parsePoint)
    .filter((point): point is [number, number] => point !== null);
  if (serialized) return points.map(([x, y]) => `${streamText(x)}x${streamText(y)}`).join(",");
  if (thumbnails) return thumbnailsText(points);
  return points.map(([x, y]) => `[${streamText(x)},${streamText(y)}]`).join("\n");
};

const enumText = (def: ConfigOptionDef, token: string, pureKey: string) => {
  const isInfill =
    pureKey === "top_surface_pattern" ||
    pureKey === "bottom_surface_pattern" ||
    pureKey === "internal_solid_infill_pattern" ||
    pureKey === "sparse_infill_pattern" ||
    pureKey === "ironing_pattern" ||
    pureKey === "support_ironing_pattern" ||
    pureKey === "support_pattern" ||
    pureKey === "support_interface_pattern";
  const at = def.enum_values.indexOf(token);
  if (at < 0) return isInfill ? "" : "Undefined";
  if (isInfill) {
    const label = def.enum_labels[at] || def.enum_values[at];
    return label || "Undefined";
  }
  const value = def.enum_keys?.[at] ?? at;
  if (value < 0 || value >= def.enum_labels.length) return "Undefined";
  const label = def.enum_labels[value] || def.enum_values[value];
  return label || "Undefined";
};

/** `ConfigValueFormatter.cpp:73-319` `get_string_value` over a raw preset value. */
export function presetValueText(key: string, value: unknown, defs: ReadonlyMap<string, ConfigOptionDef>): string {
  if (value === undefined || value === null) return "N/A";
  const hash = key.indexOf("#");
  const pureKey = hash > 0 ? key.slice(0, hash) : key;
  if (pureKey === "extruders_count") return tokenText(Array.isArray(value) ? value[0] : value);
  const hasIndex = hash > 0 && key.slice(hash + 1) !== "";
  const explicitIndex = hasIndex ? numberPrefix(key.slice(hash + 1), false) : -1;
  const optIdx = explicitIndex >= 0 ? explicitIndex : 0;
  const def = defs.get(pureKey);
  if (!def) return "N/A";

  if ((pureKey === "extruder_printable_height" || pureKey === "small_support_perimeter_threshold") && !def.nullable)
    return "Undefined";
  const raw = Array.isArray(value) ? value : [value];
  const vector = def.type.endsWith("s");
  if (vector && raw.length === 0) {
    if (def.type === "strings") {
      if (pureKey === "compatible_printers" || pureKey === "compatible_prints") return "All";
      return "";
    }
    if (def.type === "ints") return "";
    if (def.type === "floats_or_percents") return hasIndex ? "Undefined" : "";
    if (def.type === "points") {
      if (
        pureKey === "printable_area" ||
        pureKey === "thumbnails" ||
        pureKey === "head_wrap_detect_zone" ||
        pureKey === "wrapping_exclude_area" ||
        pureKey === "bed_exclude_area"
      )
        return "";
      return "Undefined";
    }
    return "Undefined";
  }
  const elementAt = (index: number) => (Array.isArray(value) ? value[index] : index === 0 ? value : undefined);
  const nilAt = (index: number) => {
    const element = elementAt(index);
    return element === undefined || isNil(element);
  };
  if (optIdx < raw.length && nilAt(optIdx)) return "N/A";

  switch (def.type) {
    case "int":
      return String(numberPrefix(tokenText(value), false));
    case "ints":
    case "ints_nullable": {
      if (def.type === "ints_nullable") {
        if (optIdx < raw.length && !nilAt(optIdx)) return String(numberPrefix(tokenText(elementAt(optIdx)), false));
        return "Undefined";
      }
      if (explicitIndex >= 0 && explicitIndex < raw.length && !nilAt(explicitIndex))
        return String(numberPrefix(tokenText(elementAt(explicitIndex)), false));
      return raw.map((item) => String(numberPrefix(tokenText(item), false))).join(",");
    }
    case "bool":
      if (Array.isArray(value) && optIdx < raw.length && !nilAt(optIdx)) return boolText(tokenText(elementAt(optIdx)));
      return boolText(tokenText(value));
    case "bools":
    case "bools_nullable": {
      const index = optIdx;
      if (index < raw.length && !nilAt(index)) return boolText(tokenText(elementAt(index)));
      return "Undefined";
    }
    case "percent": {
      if (isNil(value)) return "N/A";
      return `${Math.trunc(numberPrefix(tokenText(value), true))}%`;
    }
    case "percents":
    case "percents_nullable": {
      if (isNil(value)) return "N/A";
      if (optIdx < raw.length && !nilAt(optIdx))
        return `${streamText(numberPrefix(tokenText(elementAt(optIdx)), true))}%`;
      return "Undefined";
    }
    case "float": {
      if (isNil(value)) return "N/A";
      return doubleText(numberPrefix(tokenText(value), true));
    }
    case "floats":
    case "floats_nullable": {
      if (isNil(value)) return "N/A";
      if (optIdx < raw.length && !nilAt(optIdx)) return doubleText(numberPrefix(tokenText(elementAt(optIdx)), true));
      return "Undefined";
    }
    case "float_or_percent": {
      if (isNil(value)) return "N/A";
      const record = value as { value?: unknown; percent?: unknown } | null;
      const token = tokenText(value);
      const percent = token.trim().endsWith("%") || (typeof record === "object" && record?.percent === true);
      return `${doubleText(numberPrefix(token, true))}${percent ? "%" : ""}`;
    }
    case "floats_or_percents": {
      if (isNil(value)) return "N/A";
      const entry = (item: unknown) => {
        if (isNil(item)) return "nil";
        const record = item as { value?: unknown; percent?: unknown } | null;
        const token = tokenText(item);
        const percent = token.trim().endsWith("%") || (typeof record === "object" && record?.percent === true);
        return `${streamText(numberPrefix(token, true))}${percent ? "%" : ""}`;
      };
      if (!hasIndex) return raw.map(entry).join(",");
      if (optIdx < raw.length) {
        const item = elementAt(optIdx);
        if (isNil(item)) return "N/A";
        const record = item as { value?: unknown; percent?: unknown } | null;
        const token = tokenText(item);
        const percent = token.trim().endsWith("%") || (typeof record === "object" && record?.percent === true);
        return `${doubleText(numberPrefix(token, true))}${percent ? "%" : ""}`;
      }
      return "Undefined";
    }
    case "string":
      return tokenText(value);
    case "strings": {
      if (pureKey === "compatible_printers" || pureKey === "compatible_prints") {
        if (raw.length === 0) return "All";
        return raw.map(tokenText).join("\n");
      }
      if (!hasIndex && def.gui_flags === "serialized") return raw.map((item) => `${tokenText(item)};`).join("");
      if (raw.length > 0 && optIdx < raw.length) {
        if (nilAt(optIdx)) return "N/A";
        return tokenText(elementAt(optIdx));
      }
      return "";
    }
    case "enum":
      return enumText(def, tokenText(value), pureKey);
    case "enums":
    case "enums_nullable": {
      if (optIdx >= raw.length || nilAt(optIdx)) return "Undefined";
      return enumText(def, tokenText(elementAt(optIdx)), pureKey);
    }
    case "point": {
      if (isNil(value)) return "N/A";
      const point = parsePoint(value);
      return point ? `[${streamText(point[0])},${streamText(point[1])}]` : "[0,0]";
    }
    case "points": {
      if (isNil(value)) return "N/A";
      if (
        pureKey === "printable_area" ||
        pureKey === "thumbnails" ||
        pureKey === "head_wrap_detect_zone" ||
        pureKey === "wrapping_exclude_area"
      )
        return pointText(value, true, false);
      if (pureKey === "bed_exclude_area") return pointText(value, false, true);
      if (value === null || optIdx >= raw.length) return "Undefined";
      const point = parsePoint(elementAt(optIdx));
      if (!point) return "Undefined";
      return `[${streamText(point[0])},${streamText(point[1])}]`;
    }
    case "points_groups":
      return "";
    default:
      return tokenText(value);
  }
}
