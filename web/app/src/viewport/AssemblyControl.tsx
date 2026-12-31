import { useApp } from "../state/store";

const clamp = (value: number) => Math.min(3, Math.max(1, value));

/** Assembly view bottom bar: Explosion Ratio slider/value and Selection Mode (GLCanvas3D.cpp:11792-11888). */
export function AssemblyControl() {
  const ratio = useApp((state) => state.assembleExplosionRatio);
  const mode = useApp((state) => state.assembleSelectionMode);
  const setRatio = (next: number) => {
    if (Number.isFinite(next)) useApp.setState({ assembleExplosionRatio: clamp(next) });
  };
  return (
    <div className="assemble-mode assembly-control">
      <span>Explosion Ratio</span>
      <input
        type="range"
        aria-label="Explosion Ratio slider"
        min={1}
        max={3}
        step={0.01}
        value={ratio}
        onChange={(event) => setRatio(Number(event.target.value))}
      />
      <input
        type="number"
        aria-label="Explosion Ratio"
        min={1}
        max={3}
        step={0.1}
        value={ratio.toFixed(2)}
        onChange={(event) => setRatio(Number(event.target.value))}
      />
      <span>Selection Mode:</span>
      <select
        aria-label="Selection Mode"
        value={mode}
        onChange={(event) => useApp.setState({ assembleSelectionMode: event.target.value as "object" | "part" })}
      >
        <option value="object">Object</option>
        <option value="part">Part</option>
      </select>
    </div>
  );
}
