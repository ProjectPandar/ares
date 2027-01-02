import { memo } from "react";
import { OrcaIcon } from "../shell/icons";
import { editGcodeTitle, notifyGcodeWrite, openEditGcode } from "../state/editGcode";
import { OptionControl, tooltipOf } from "./OptionControl";
import { type FieldProps, write } from "./optionFieldShared";

export { OptionControl } from "./OptionControl";
export type { FieldProps } from "./optionFieldShared";

/** One single-option `Line` of an OrcaSlicer optgroup; the label carries the field tooltip (OptionsGroup.cpp:597-599). */
export const OptionField = memo(function OptionField({ full, ...field }: FieldProps & { full?: boolean }) {
  const { def, index, label, original, edited, readOnly, disabled, supportReset } = field;
  const editTitle = editGcodeTitle(def.key);
  const raw = edited ?? original;
  const codeValue =
    typeof raw === "string" ? raw : Array.isArray(raw) && typeof raw[index ?? 0] === "string" ? raw[index ?? 0] : "";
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
      {editTitle && (
        <button
          type="button"
          className="option-edit-code"
          data-edit-gcode={def.key}
          title="Edit Custom G-code"
          aria-label="Edit Custom G-code"
          disabled={disabled}
          onClick={() =>
            openEditGcode({
              key: def.key,
              title: editTitle,
              value: codeValue,
              onSave: (value) => {
                if (readOnly && !field.onWrite && !field.onEdit) {
                  notifyGcodeWrite(def.key, value);
                  return;
                }
                write(field, value);
              },
            })
          }
        >
          <OrcaIcon name="edit" size={16} />
        </button>
      )}
      <OptionControl {...field} />
    </div>
  );
});
