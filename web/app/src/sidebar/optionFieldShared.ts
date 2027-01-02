import type { ConfigOptionDef, ConfigOptionType, OptionValue } from "@ares-slicer/wasm";
import { setOverride, showFieldError } from "../state/actions";
import { notifyGcodeWrite } from "../state/editGcode";

export interface FieldProps {
  def: ConfigOptionDef;
  /** Vector slot the Tab.cpp `Option` binds (`key#index`). */
  index?: number;
  /** Line label: Tab.cpp `opt.label` override, else `ConfigOptionDef::label`. */
  label: string;
  original: unknown;
  edited?: OptionValue;
  /** `Field` of a read-only (printer/filament) tab. */
  readOnly?: boolean;
  /** Tab.cpp `opt.is_code`: multi-line G-code / script editor. */
  code?: boolean;
  /** The vector whose slot `at` this control edits: its edited and original values. */
  vector?: {
    at: number;
    values: readonly unknown[];
    original: readonly unknown[];
    model?: boolean;
  };
  /** Writes the committed value somewhere other than the tab overrides, such as an object's config. */
  onWrite?: (value: OptionValue | undefined) => void;
  /** Sends the edit through the core rule edit function (whole option value and its original). */
  onEdit?: (value: OptionValue | undefined, original: unknown) => void | Promise<void>;
  /** A dependency rule disables the control; unlike a read-only tab, the row stays editable. */
  disabled?: boolean;
  /** The core rule's reason shown as the disabled field's tooltip. */
  ruleReason?: string;
  /** The object tab's Enable support keeps its legacy checkbox name and Reset button. */
  supportReset?: boolean;
  /** Model tab edits store equal inherited values and nullable vector slots as `nil`. */
  modelTarget?: boolean;
}

/** The element option of a vector option: `floats` edits as `float`, `floats_or_percents` as `float_or_percent`. */
export const elementDef = (def: ConfigOptionDef): ConfigOptionDef => ({
  ...def,
  type: def.type.replace(/_nullable$/, "").replace(/s(_or_percent)s$|s$/, "$1") as ConfigOptionType,
});

/** A committed slot value in the decoded shape of the slot's original element. */
export function slotElement(value: OptionValue, original: unknown) {
  if (typeof value !== "string") return value;
  const number = Number(value.replace(/%$/, ""));
  if (typeof original === "number") return number;
  if (typeof original === "object" && original !== null) return { value: number, percent: value.endsWith("%") };
  return value;
}

/** Stores `value`, or reverts it with `undefined`; a vector slot edit stores the vector. */
export function write(props: FieldProps, value: OptionValue | undefined) {
  writeField(props, value);
  notifyGcodeWrite(props.def.key, value);
}

function writeField(
  { def, original, vector, onWrite, onEdit, modelTarget }: FieldProps,
  value: OptionValue | undefined,
) {
  showFieldError(null);
  if (onEdit) {
    if (!vector) {
      if (modelTarget) {
        onEdit(value, original);
        return;
      }
      onEdit(value === undefined || JSON.stringify(value) === JSON.stringify(original) ? undefined : value, original);
      return;
    }
    const { at, values, original: originals, model } = vector;
    if (model) {
      if (value === undefined) {
        const next = values.map((item, index) => (index === at ? null : item));
        onEdit(
          next.every((item) => item === null || item === undefined) ? undefined : (next as unknown as OptionValue),
          originals,
        );
        return;
      }
      const element = slotElement(value, originals[at]);
      const next = values.map((item, index) => (index === at ? element : item));
      onEdit(next as unknown as OptionValue, originals);
      return;
    }
    if (value === undefined) {
      const reverted = originals.map((_, index) => (index === at ? originals[at] : values[index]));
      const same = reverted.every((item, index) => JSON.stringify(item) === JSON.stringify(originals[index]));
      onEdit(same ? undefined : (reverted as OptionValue), originals);
      return;
    }
    const element = slotElement(value, originals[at]);
    const next = values.map((item, index) => (index === at ? element : item)) as OptionValue;
    const same = (next as unknown[]).every((item, index) => JSON.stringify(item) === JSON.stringify(originals[index]));
    onEdit(same ? undefined : next, originals);
    return;
  }
  if (onWrite) {
    if (!vector) {
      onWrite(value);
      return;
    }
    const { at, values, original: originals } = vector;
    const element = value === undefined ? originals[at] : slotElement(value, originals[at]);
    onWrite(values.map((item, index) => (index === at ? element : item)) as OptionValue);
    return;
  }
  if (!vector) {
    setOverride(def.key, value, original);
    return;
  }
  const { at, values, original: originals } = vector;
  const element = value === undefined ? originals[at] : slotElement(value, originals[at]);
  setOverride(def.key, values.map((item, index) => (index === at ? element : item)) as OptionValue, originals);
}

export type Control = "choice" | "combo" | "spin" | "text" | "code" | "checkbox" | "point" | "filament";

/**
 * `OptionsGroup::build_field` (OptionsGroup.cpp:36-91): open enums are editable Choices, other GUI
 * types TextCtrls; then bools are CheckBoxes, ints SpinCtrls, enums Choices and points PointCtrls,
 * scalar or vector alike; the rest TextCtrls (multi-line per `multiline`, Field.cpp TextCtrl).
 */
