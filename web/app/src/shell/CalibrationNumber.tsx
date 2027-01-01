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

interface CalibrationNumberPairProps {
  id: string;
  label: string;
  unit?: string;
  firstLabel: string;
  first: string;
  onFirstChange: (value: string) => void;
  secondLabel: string;
  second: string;
  onSecondChange: (value: string) => void;
  hideSecond?: boolean;
  tooltip?: string;
}

/** One labeled row with two numeric inputs (start/end or X/Y pairs). */
export function CalibrationNumberPair({
  id,
  label,
  unit,
  firstLabel,
  first,
  onFirstChange,
  secondLabel,
  second,
  onSecondChange,
  hideSecond,
  tooltip,
}: CalibrationNumberPairProps) {
  return (
    <div className="calibration-row">
      <span id={`${id}-label`}>{label}</span>
      <input
        id={`${id}-first`}
        aria-label={firstLabel}
        inputMode="decimal"
        value={first}
        title={tooltip}
        onChange={(event) => onFirstChange(event.target.value)}
      />
      {unit && <span>{unit}</span>}
      {!hideSecond && (
        <>
          <input
            id={`${id}-second`}
            aria-label={secondLabel}
            inputMode="decimal"
            value={second}
            title={tooltip}
            onChange={(event) => onSecondChange(event.target.value)}
          />
          {unit && <span>{unit}</span>}
        </>
      )}
    </div>
  );
}
