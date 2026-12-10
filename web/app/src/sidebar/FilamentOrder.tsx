import { useState } from "react";

/**
 * A DragCanvas (DragCanvas.cpp): the filaments as numbered colour swatches in print order. A swatch is dragged to a new
 * place, or moved one place with its earlier and later buttons.
 */
export function FilamentOrder({
  label,
  order,
  colours,
  onChange,
}: {
  label: string;
  order: readonly number[];
  colours: readonly string[];
  onChange: (order: number[]) => void;
}) {
  const [dragged, setDragged] = useState<number | null>(null);
  const move = (from: number, to: number) => {
    const next = [...order];
    const [filament] = next.splice(from, 1);
    next.splice(to, 0, filament);
    onChange(next);
  };
  return (
    <ul className="filament-order" aria-label={label}>
      {order.map((filament, index) => (
        <li
          key={filament}
          aria-label={`Filament ${filament}`}
          draggable
          onDragStart={(event) => {
            event.dataTransfer.effectAllowed = "move";
            setDragged(index);
          }}
          onDragOver={(event) => event.preventDefault()}
          onDrop={(event) => {
            event.preventDefault();
            if (dragged !== null && dragged !== index) move(dragged, index);
            setDragged(null);
          }}
          onDragEnd={() => setDragged(null)}
        >
          <button
            type="button"
            className="filament-order-move"
            aria-label={`Move filament ${filament} earlier`}
            title={`Move filament ${filament} earlier`}
            disabled={index === 0}
            onClick={() => move(index, index - 1)}
          >
            {"‹"}
          </button>
          <span className="filament-swatch" style={{ background: colours[filament - 1] ?? "#888" }}>
            {filament}
          </span>
          <button
            type="button"
            className="filament-order-move"
            aria-label={`Move filament ${filament} later`}
            title={`Move filament ${filament} later`}
            disabled={index === order.length - 1}
            onClick={() => move(index, index + 1)}
          >
            {"›"}
          </button>
        </li>
      ))}
    </ul>
  );
}
