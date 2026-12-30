import { memo } from "react";
import { OptionControl, tooltipOf } from "./OptionControl";
import { type FieldProps, write } from "./optionFieldShared";

export { OptionControl } from "./OptionControl";
export type { FieldProps } from "./optionFieldShared";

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
