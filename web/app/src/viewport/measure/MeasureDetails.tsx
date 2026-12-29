import type { MeasureState, Vec3 } from "@ares-slicer/wasm";

export function MeasureDetails({
  state,
  buffered,
  pending,
  error,
  onCopy,
}: {
  state: MeasureState | null;
  buffered: Vec3 | null;
  pending: number;
  error: string | null;
  onCopy: (label: string, value: string) => void;
}) {
  return (
    <>
      <table className="measure-table" aria-label="Measurements">
        <tbody>
          {(state?.rows ?? []).map((row) => (
            <tr key={row.label}>
              <th>{row.label}</th>
              <td>{row.value}</td>
              <td>
                <button
                  type="button"
                  className="button measure-copy"
                  aria-label={`Copy ${row.label}`}
                  onClick={() => onCopy(row.label, row.value)}
                >
                  Copy
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {buffered && (
        <div className="measure-xyz" aria-label="Distance XYZ coordinates">
          {(["X", "Y", "Z"] as const).map((axis, index) => (
            <label key={axis}>
              {axis}
              <input
                type="number"
                aria-label={`Distance ${axis}`}
                value={buffered[index].toFixed(2)}
                disabled
                readOnly
              />
            </label>
          ))}
        </div>
      )}
      <details className="measure-shortcuts">
        <summary>Shortcuts</summary>
        <ul>
          <li>Left mouse button — Select</li>
          <li>Shift + Left mouse button — Select point</li>
          <li>Delete — Restart selection</li>
          <li>Esc — Cancel a feature until exit</li>
        </ul>
      </details>
      {pending > 0 && (
        <div className="measure-busy" role="status">
          Measuring…
        </div>
      )}
      {error && (
        <div className="measure-error" role="alert">
          {error}
        </div>
      )}
      <p className="measure-hint">Click a vertex, edge, circle or plane. Shift+Click selects a point on it.</p>
    </>
  );
}
