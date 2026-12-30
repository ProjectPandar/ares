import type { ConfigOptionDef, OptionValue } from "@ares-slicer/wasm";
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
import { type Control, type FieldProps, elementDef, write } from "./optionFieldShared";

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
      triggerTitle={ruleReason ? `${ruleReason}\n\n${tooltipOf(def, index)}` : tooltipOf(def, index)}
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
    write(editProps, result.value);
    showFieldError(result.error ? { key: def.key, message: result.error } : null);
  };
  const attributes = {
    // The object tab's Enable support checkbox keeps the legacy accessible name.
    "aria-label": supportReset && def.key === "enable_support" ? label : def.key,
    "data-option": def.key,
    title: ruleReason ? `${ruleReason}\n\n${tooltipOf(def, index)}` : tooltipOf(def, index),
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
