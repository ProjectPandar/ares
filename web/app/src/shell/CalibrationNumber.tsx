interface CalibrationNumberProps {
  id: string;
  label: string;
  unit?: string;
  value: string;
  onChange: (value: string) => void;
  inputMode?: "decimal" | "numeric";
  onBlur?: () => void;
  disabled?: boolean;
  readOnly?: boolean;
}

/** One labeled numeric row of a calibration dialog. */
export function CalibrationNumber({
  id,
  label,
  unit,
  value,
  onChange,
  inputMode = "decimal",
  onBlur,
  disabled,
  readOnly,
}: CalibrationNumberProps) {
  return (
    <div className="calibration-row">
      <label htmlFor={id}>{label}</label>
      <input
        id={id}
        inputMode={inputMode}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        onBlur={onBlur}
        disabled={disabled}
        readOnly={readOnly}
      />
      {unit && <span>{unit}</span>}
    </div>
  );
}
