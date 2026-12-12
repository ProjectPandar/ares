import { useState } from "react";
import {
  appendedRange,
  bound,
  END_LAYER,
  layer,
  type LayerBound,
  type LayerRange,
  MIN_LAYER,
  valid,
} from "../state/plateSequences";
import { FilamentOrder } from "./FilamentOrder";

type Side = "begin" | "end";

/** `LayerSeqInfo::operator<` (PlateSettingsDialog.cpp:37-51): a range without a valid begin or end sorts last. */
function before(a: LayerRange, b: LayerRange) {
  const [aBegin, bBegin] = [layer(a.begin), layer(b.begin)];
  if (aBegin < MIN_LAYER) return false;
  if (bBegin < MIN_LAYER) return true;
  if (aBegin !== bBegin) return aBegin < bBegin;
  const [aEnd, bEnd] = [layer(a.end), layer(b.end)];
  if (aEnd < MIN_LAYER) return false;
  if (bEnd < MIN_LAYER) return true;
  return aEnd < bEnd;
}

/** EVT_NEED_RESORT_LAYERS: unsorted ranges are sorted and appended again (`sync_layers_print_seq`). */
function resort(ranges: LayerRange[], filaments: number) {
  if (ranges.every((range, index) => index === 0 || !before(range, ranges[index - 1]))) return ranges;
  return [...ranges]
    .sort((a, b) => (before(a, b) ? -1 : before(b, a) ? 1 : 0))
    .map((range, index) =>
      appendedRange(filaments, index === 0, { begin: layer(range.begin), end: layer(range.end), order: range.order }),
    );
}

/**
 * A committed layer number (LayerNumberTextInput `commit_layer_number_from_gui` and `validate_input_value`,
 * PlateSettingsDialog.cpp:78-131): clamped to 2 and up; a begin past a valid end moves the end; an end before the begin
 * takes the begin only when it had no number, and is otherwise kept.
 */
function commit(range: LayerRange, side: Side, text: string): LayerRange | null {
  if (range[side].end) return null;
  if (text === "") return { ...range, [side]: { end: false, number: -1 } };
  const value = Math.min(Math.max(Number.parseInt(text, 10) || 0, MIN_LAYER), END_LAYER);
  const begin = side === "begin" ? value : layer(range.begin);
  const end = side === "end" ? value : layer(range.end);
  if (begin > end && side === "end") return valid(range.end) ? null : { ...range, end: bound(begin) };
  const moved = begin > end && valid(range.end) ? { end: bound(begin) } : {};
  return { ...range, ...moved, [side]: { end: false, number: value } };
}

function BoundInput({
  side,
  value,
  onKind,
  onCommit,
}: {
  side: Side;
  value: LayerBound;
  onKind: (end: boolean) => void;
  onCommit: (text: string) => void;
}) {
  const name = side === "begin" ? "Begin layer" : "End layer";
  const [draft, setDraft] = useState<string>();
  const done = () => {
    if (draft === undefined) return;
    setDraft(undefined);
    onCommit(draft);
  };
  return (
    <span className="layer-bound">
      <select
        aria-label={name}
        value={value.end ? "End" : "Customize"}
        onChange={(event) => onKind(event.target.value === "End")}
      >
        <option value="End">End</option>
        <option value="Customize">Customize</option>
      </select>
      {!value.end && (
        <input
          type="number"
          min={MIN_LAYER}
          aria-label={`${name} number`}
          value={draft ?? (value.number >= MIN_LAYER ? String(value.number) : "")}
          onChange={(event) => setDraft(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") done();
          }}
          onBlur={done}
        />
      )}
    </span>
  );
}

/**
 * OtherLayersSeqPanel's layer ranges (PlateSettingsDialog.cpp:200-345): each range's begin and end layers and its
 * filament order; Add appends a range, Delete removes the last one and keeps one.
 */
export function LayerRanges({
  ranges,
  colours,
  onChange,
}: {
  ranges: LayerRange[];
  colours: readonly string[];
  onChange: (ranges: LayerRange[]) => void;
}) {
  const filaments = colours.length;
  const update = (index: number, range: LayerRange, sort: boolean) => {
    const next = ranges.map((item, at) => (at === index ? range : item));
    onChange(sort ? resort(next, filaments) : next);
  };
  return (
    <div className="layer-ranges">
      <div className="layer-range-buttons">
        <button
          type="button"
          className="button"
          aria-label="Add layer range"
          title="Add layer range"
          onClick={() => onChange([...ranges, appendedRange(filaments, ranges.length === 0)])}
        >
          +
        </button>
        <button
          type="button"
          className="button"
          aria-label="Delete last layer range"
          title="Delete last layer range"
          onClick={() => ranges.length > 1 && onChange(ranges.slice(0, -1))}
        >
          {"−"}
        </button>
      </div>
      {ranges.map((range, index) => (
        <div key={index} role="group" aria-label={`Layer range ${index + 1}`} className="layer-range">
          <span>Layer</span>
          {(["begin", "end"] as const).map((side) => (
            <span key={side} className="layer-range-side">
              {side === "end" && <span>to</span>}
              <BoundInput
                side={side}
                value={range[side]}
                // Choosing Customize empties the number (LayerNumberTextInput wxEVT_COMBOBOX).
                onKind={(end) => update(index, { ...range, [side]: end ? { ...range[side], end } : bound(-1) }, false)}
                onCommit={(text) => {
                  const next = commit(range, side, text);
                  if (next) update(index, next, true);
                }}
              />
            </span>
          ))}
          <FilamentOrder
            label="Filament order"
            order={range.order}
            colours={colours}
            onChange={(order) => update(index, { ...range, order }, false)}
          />
        </div>
      ))}
    </div>
  );
}
