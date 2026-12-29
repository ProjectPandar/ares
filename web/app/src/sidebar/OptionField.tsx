import type { ConfigOptionDef, ConfigOptionType, OptionValue } from "@ares-slicer/wasm";
import { memo, type ReactNode, useId, useState } from "react";
import { setOverride, showFieldError } from "../state/actions";
import { swatchStyle } from "../state/filamentColours";
import { useApp } from "../state/store";
import {
  filamentChoices,
  filamentSelectorAllowsMixed,
  isFilamentSelectorKey,
  selectedFilamentChoice,
} from "./dynamicFilamentList";
import { FilamentMenu } from "./FilamentMenu";
import { useFilamentSlotDescriptors } from "./filamentOptions";
import {
  choiceText,
  commitChoice,
  commitText,
  coordinateText,
  displayText,
  thumbnailsText,
  typedText,
} from "./fieldValue";
import { formatOption } from "./options";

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
}

/** The element option of a vector option: `floats` edits as `float`, `floats_or_percents` as `float_or_percent`. */
const elementDef = (def: ConfigOptionDef): ConfigOptionDef => ({
  ...def,
  type: def.type.replace(/_nullable$/, "").replace(/s(_or_percent)s$|s$/, "$1") as ConfigOptionType,
});

/** A committed slot value in the decoded shape of the slot's original element. */
function slotElement(value: OptionValue, original: unknown) {
  if (typeof value !== "string") return value;
  const number = Number(value.replace(/%$/, ""));
  if (typeof original === "number") return number;
  if (typeof original === "object" && original !== null) return { value: number, percent: value.endsWith("%") };
  return value;
}

/** Stores `value`, or reverts it with `undefined`; a vector slot edit stores the vector. */
function write({ def, original, vector, onWrite, onEdit }: FieldProps, value: OptionValue | undefined) {
  if (onEdit) {
    if (!vector) {
      onEdit(value === undefined || JSON.stringify(value) === JSON.stringify(original) ? undefined : value, original);
      return;
    }
    const { at, values, original: originals } = vector;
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

type Control = "choice" | "combo" | "spin" | "text" | "code" | "checkbox" | "point" | "filament";

/**
 * `OptionsGroup::build_field` (OptionsGroup.cpp:36-91): open enums are editable Choices, other GUI
 * types TextCtrls; then bools are CheckBoxes, ints SpinCtrls, enums Choices and points PointCtrls,
 * scalar or vector alike; the rest TextCtrls (multi-line per `multiline`, Field.cpp TextCtrl).
 */
function controlOf(def: ConfigOptionDef, code?: boolean, index?: number): Control {
  if (code || def.multiline) return "code";
  if (isFilamentSelectorKey(def.key)) return "filament";
  if (def.gui_type === "select_open" || def.gui_type === "i_enum_open" || def.gui_type === "f_enum_open")
    return "combo";
  if (def.gui_type !== "undefined") return "text";
  switch (def.type.replace(/_nullable$/, "").replace(/s$/, "")) {
    case "bool":
      return "checkbox";
    case "int":
      return "spin";
    case "enum":
      return "choice";
    // A points option without an index shows all points as text (OptionsGroup.cpp:1086-1091).
    case "point":
      return def.type === "point" || (def.type === "points" && index !== undefined) ? "point" : "text";
    default:
      return "text";
  }
}

/** `get_formatted_tooltip_text` (Field.cpp:106-117); a `key#idx` id prints as `key[idx]`. */
export const tooltipOf = (def: ConfigOptionDef, index?: number) =>
  `${def.tooltip ? `${def.tooltip}\n\n` : ""}parameter name: ${def.key}${index === undefined ? "" : `[${index}]`}`;

/** Choice entries: `enum_labels`, or the raw `enum_values` without labels (Field.cpp:1409-1413). */
const enumTexts = (def: ConfigOptionDef) => (def.enum_labels.length ? def.enum_labels : def.enum_values);

/** DynamicFilamentList (Plater.cpp:1319-1419): read-only Default + slot swatch/type entries. */
function FilamentOptionControl({
  def,
  index,
  value,
  readOnly,
  disabled,
  ruleReason,
  onSelect,
}: Pick<FieldProps, "def" | "index" | "readOnly" | "disabled" | "ruleReason"> & {
  value: unknown;
  onSelect: (slot: number) => void;
}) {
  const slots = useFilamentSlotDescriptors();
  const allowMixed = filamentSelectorAllowsMixed(def.key as Parameters<typeof filamentSelectorAllowsMixed>[0]);
  const choices = filamentChoices(slots, allowMixed);
  const selected = selectedFilamentChoice(choices, value);
  const options = choices.map((choice) => ({
    value: choice.slot,
    label: choice.slot ? `Filament ${choice.slot}${choice.type ? `: ${choice.type}` : ""}` : "Default",
    text: choice.slot ? choice.type || `Filament ${choice.slot}` : undefined,
    swatch: swatchStyle(choice.swatch),
  }));
  const label = selected.slot ? selected.type || `Filament ${selected.slot}` : "Default";
  return (
    <FilamentMenu
      menuLabel={def.key}
      triggerLabel={def.key}
      triggerClassName="option-select filament-select"
      triggerTitle={ruleReason || tooltipOf(def, index)}
      triggerData={{ option: def.key, filamentValue: String(selected.slot) }}
      triggerContent={
        selected.slot ? (
          <>
            <span className="filament-swatch" aria-hidden="true" style={swatchStyle(selected.swatch)}>
              {selected.slot}
            </span>
            <span className="filament-select-label">{label}</span>
          </>
        ) : (
          <span className="filament-select-label">Default</span>
        )
      }
      options={options}
      selected={selected.slot}
      disabled={readOnly || disabled}
      onSelect={onSelect}
    />
  );
}

/** The control of one `Field` (Field.cpp TextCtrl / SpinCtrl / Choice) with its sidetext. */
export const OptionControl = memo(function OptionControl(props: FieldProps) {
  const { def, index, label, original, edited, readOnly, code, disabled, ruleReason, supportReset } = props;
  const control = controlOf(def, code, index);
  const error = useApp((state) => (state.fieldError?.key === def.key ? state.fieldError.message : null));
  const listId = useId();
  const [draft, setDraft] = useState<string | null>(null);
  const [optimistic, setOptimistic] = useState<{ value: OptionValue } | null>(null);
  const value = optimistic ? optimistic.value : (edited ?? original);
  const editProps: FieldProps =
    props.onEdit && !props.vector
      ? {
          ...props,
          onEdit: (next, origin) => {
            setOptimistic({
              value: next === undefined ? (original as OptionValue) : next,
            });
            return Promise.resolve(props.onEdit!(next, origin)).finally(() => setOptimistic(null));
          },
        }
      : props;
  const shown =
    typeof value === "number" || value === null
      ? typedText(control === "text", value)
      : def.type === "points" && Array.isArray(value) && Array.isArray(value[0])
        ? thumbnailsText(value as [number, number][])
        : typeof value !== "string"
          ? formatOption(value)
          : control === "combo"
            ? choiceText(def, value)
            : displayText(def, value);

  const commit = () => {
    if (draft === null) return;
    setDraft(null);
    if (Array.isArray(original) && !props.onWrite && !props.onEdit) {
      setOverride(
        def.key,
        draft.split(",").map((item) => item.trim()),
        original,
      );
      return;
    }
    if (Array.isArray(original) && props.onWrite) {
      const element = elementDef(def);
      const results = draft
        .split(",")
        .map((part) =>
          control === "combo" ? commitChoice(element, part.trim(), label) : commitText(element, part.trim(), label),
        );
      const failure = results.find((result) => result.error);
      showFieldError(failure?.error ? { key: def.key, message: failure.error } : null);
      if (!failure) write(props, results.map((result) => result.value) as OptionValue);
      return;
    }
    if (Array.isArray(original)) {
      write(props, draft.split(",").map((item) => item.trim()) as OptionValue);
      return;
    }
    const option = props.vector ? elementDef(def) : def;
    const result = control === "combo" ? commitChoice(option, draft, label) : commitText(option, draft, label);
    showFieldError(result.error ? { key: def.key, message: result.error } : null);
    write(editProps, result.value);
  };
  const attributes = {
    // The object tab's Enable support checkbox keeps the legacy accessible name.
    "aria-label": supportReset && def.key === "enable_support" ? label : def.key,
    "data-option": def.key,
    title: ruleReason || tooltipOf(def, index),
  };
  const editing = {
    value: draft ?? shown,
    readOnly: readOnly || (typeof original === "object" && !Array.isArray(original)),
    disabled,
    onChange: (event: { target: { value: string } }) => setDraft(event.target.value),
    onBlur: commit,
  };

  let field: ReactNode;
  // CheckBox::set_value (Field.cpp:1097-1113): a nullable nil shows unchecked.
  if (control === "checkbox") {
    field = (
      <label className="option-check-target">
        <input
          {...attributes}
          type="checkbox"
          className="option-check"
          checked={value === true}
          disabled={readOnly || disabled}
          onChange={(event) => write(editProps, event.target.checked)}
        />
      </label>
    );
  }
  // PointCtrl (Field.cpp:2123-2245): x and y inputs; no editable tab binds a point.
  else if (control === "point") {
    const [x, y] = value as [number, number];
    field = (
      <span {...attributes} className="option-point">
        <input
          className="option-field"
          aria-label={`${def.key} x`}
          value={coordinateText(x)}
          readOnly
          disabled={disabled}
        />
        <input
          className="option-field"
          aria-label={`${def.key} y`}
          value={coordinateText(y)}
          readOnly
          disabled={disabled}
        />
      </span>
    );
  } else if (control === "filament") {
    field = (
      <FilamentOptionControl
        def={def}
        index={index}
        value={value}
        readOnly={readOnly}
        disabled={disabled}
        ruleReason={ruleReason}
        onSelect={(slot) => write(editProps, slot)}
      />
    );
  } else if (control === "choice") {
    const texts = enumTexts(def);
    field = (
      <select
        {...attributes}
        className="option-select"
        value={value === null ? "" : shown}
        disabled={readOnly || disabled}
        onChange={(event) => write(editProps, event.target.value)}
      >
        {/* Choice::set_na_value (Field.cpp:1816-1820): a nullable nil selects nothing. */}
        {value === null && <option value="" hidden />}
        {def.enum_values.map((item, at) => (
          <option key={item} value={item}>
            {texts[at]}
          </option>
        ))}
      </select>
    );
  } else if (control === "code")
    field = <textarea {...attributes} {...editing} className="option-code" spellCheck={false} />;
  else {
    field = (
      <input
        {...attributes}
        {...editing}
        className="option-field"
        type={control === "spin" ? "number" : undefined}
        min={control === "spin" ? (def.min ?? 0) : undefined}
        max={control === "spin" ? (def.max ?? 2147483647) : undefined}
        list={control === "combo" ? listId : undefined}
        onKeyDown={(event) => {
          if (event.key === "Enter") event.currentTarget.blur();
          if (event.key === "Escape") setDraft(null);
        }}
      />
    );
  }
  return (
    <span className="option-value">
      {field}
      {control === "combo" && (
        <datalist id={listId}>
          {enumTexts(def).map((text) => (
            <option key={text} value={text} />
          ))}
        </datalist>
      )}
      {def.sidetext && (
        <span className="option-unit" title={def.sidetext}>
          {def.sidetext}
        </span>
      )}
      {error && (
        <span className="option-error" role="alert">
          {error}
        </span>
      )}
    </span>
  );
});

/** One single-option `Line` of an OrcaSlicer optgroup; the label carries the field tooltip (OptionsGroup.cpp:597-599). */
export const OptionField = memo(function OptionField({ full, ...field }: FieldProps & { full?: boolean }) {
  const { def, index, label, edited, readOnly, supportReset } = field;
  return (
    <div className={`option-row${edited === undefined ? "" : " edited"}${full ? " full" : ""}`}>
      <span className="option-label" title={tooltipOf(def, index)}>
        {label}
      </span>
      {supportReset && def.key === "enable_support" ? (
        <button
          className="option-reset"
          title="Reset"
          aria-label="Reset Enable support"
          disabled={readOnly || edited === undefined}
          onClick={() => write(field, undefined)}
        >
          ↺
        </button>
      ) : (
        edited !== undefined &&
        !readOnly && (
          <button
            className="option-reset"
            title="Revert to original value"
            aria-label={`Revert ${def.key}`}
            onClick={() => write(field, undefined)}
          >
            ↺
          </button>
        )
      )}
      <OptionControl {...field} />
    </div>
  );
});
