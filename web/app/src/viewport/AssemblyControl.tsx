import { useEffect, useRef, useState } from "react";
import { useApp } from "../state/store";

export const clampRatio = (value: number) => Math.min(3, Math.max(1, value));

function RatioField() {
  const ratio = useApp((state) => state.assembleExplosionRatio);
  const formatted = ratio.toFixed(2);
  const [text, setText] = useState(formatted);
  const focused = useRef(false);
  useEffect(() => {
    if (!focused.current) setText(formatted);
  }, [formatted]);
  const commit = (input: HTMLInputElement) => {
    focused.current = false;
    if (input.value !== formatted) {
      const value = Number(input.value);
      if (Number.isFinite(value) && input.value.trim() !== "") {
        useApp.setState({ assembleExplosionRatio: clampRatio(value) });
      }
    }
    setText(useApp.getState().assembleExplosionRatio.toFixed(2));
  };
  return (
    <input
      type="number"
      aria-label="Explosion Ratio"
      min={1}
      max={3}
      step={0.1}
      value={text}
      onFocus={(event) => {
        focused.current = true;
        event.currentTarget.select();
      }}
      onChange={(event) => setText(event.target.value)}
      onBlur={(event) => commit(event.currentTarget)}
      onKeyDown={(event) => {
        if (event.key === "Enter") event.currentTarget.blur();
      }}
    />
  );
}

/** Assembly view bottom bar: Explosion Ratio slider/value and Selection Mode (GLCanvas3D.cpp:11792-11888). */
export function AssemblyControl() {
  const ratio = useApp((state) => state.assembleExplosionRatio);
  const mode = useApp((state) => state.assembleSelectionMode);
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
        onChange={(event) => useApp.setState({ assembleExplosionRatio: clampRatio(Number(event.target.value)) })}
      />
      <RatioField />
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
