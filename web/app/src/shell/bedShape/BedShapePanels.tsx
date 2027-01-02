import { useRef } from "react";
import type { BedShapePage, BedShapeState } from "@ares-slicer/wasm";

export type FieldDrafts = {
  rectSize: [string, string];
  rectOrigin: [string, string];
  diameter: string;
};

const PAGES: BedShapePage[] = ["rectangle", "circle", "custom"];
const PAGE_NAMES: Record<BedShapePage, string> = {
  rectangle: "Rectangular",
  circle: "Circular",
  custom: "Custom",
};

export function ShapePanel({
  state,
  drafts,
  onDraft,
  onCommitRectSize,
  onCommitRectOrigin,
  onCommitDiameter,
  onPage,
  onLoadStl,
}: {
  state: BedShapeState;
  drafts: FieldDrafts;
  onDraft: (drafts: FieldDrafts) => void;
  onCommitRectSize: (x: string, y: string) => void;
  onCommitRectOrigin: (x: string, y: string) => void;
  onCommitDiameter: (text: string) => void;
  onPage: (page: BedShapePage) => void;
  onLoadStl: (file: File) => void;
}) {
  const stlInput = useRef<HTMLInputElement>(null);
  return (
    <fieldset className="bed-shape-box">
      <legend>Shape</legend>
      <select aria-label="Shape" value={state.page} onChange={(event) => onPage(event.target.value as BedShapePage)}>
        {PAGES.map((page) => (
          <option key={page} value={page}>
            {PAGE_NAMES[page]}
          </option>
        ))}
      </select>
      {state.page === "rectangle" && (
        <div className="bed-shape-fields">
          <div className="field">
            <span title="Size in X and Y of the rectangular plate.">Size</span>
            <div className="bed-pair">
              <input
                aria-label="Size X"
                title="Size in X and Y of the rectangular plate."
                inputMode="decimal"
                value={drafts.rectSize[0]}
                onChange={(event) => onDraft({ ...drafts, rectSize: [event.target.value, drafts.rectSize[1]] })}
                onBlur={(event) => onCommitRectSize(event.currentTarget.value, drafts.rectSize[1])}
                onKeyDown={(event) =>
                  event.key === "Enter" && onCommitRectSize(event.currentTarget.value, drafts.rectSize[1])
                }
              />
              <input
                aria-label="Size Y"
                title="Size in X and Y of the rectangular plate."
                inputMode="decimal"
                value={drafts.rectSize[1]}
                onChange={(event) => onDraft({ ...drafts, rectSize: [drafts.rectSize[0], event.target.value] })}
                onBlur={(event) => onCommitRectSize(drafts.rectSize[0], event.currentTarget.value)}
                onKeyDown={(event) =>
                  event.key === "Enter" && onCommitRectSize(drafts.rectSize[0], event.currentTarget.value)
                }
              />
              <span className="unit">mm</span>
            </div>
          </div>
          <div className="field">
            <span title="Distance of the 0,0 G-code coordinate from the front left corner of the rectangle.">
              Origin
            </span>
            <div className="bed-pair">
              <input
                aria-label="Origin X"
                title="Distance of the 0,0 G-code coordinate from the front left corner of the rectangle."
                inputMode="decimal"
                value={drafts.rectOrigin[0]}
                onChange={(event) => onDraft({ ...drafts, rectOrigin: [event.target.value, drafts.rectOrigin[1]] })}
                onBlur={(event) => onCommitRectOrigin(event.currentTarget.value, drafts.rectOrigin[1])}
                onKeyDown={(event) =>
                  event.key === "Enter" && onCommitRectOrigin(event.currentTarget.value, drafts.rectOrigin[1])
                }
              />
              <input
                aria-label="Origin Y"
                title="Distance of the 0,0 G-code coordinate from the front left corner of the rectangle."
                inputMode="decimal"
                value={drafts.rectOrigin[1]}
                onChange={(event) => onDraft({ ...drafts, rectOrigin: [drafts.rectOrigin[0], event.target.value] })}
                onBlur={(event) => onCommitRectOrigin(drafts.rectOrigin[0], event.currentTarget.value)}
                onKeyDown={(event) =>
                  event.key === "Enter" && onCommitRectOrigin(drafts.rectOrigin[0], event.currentTarget.value)
                }
              />
              <span className="unit">mm</span>
            </div>
          </div>
        </div>
      )}
      {state.page === "circle" && (
        <div className="field">
          <span title="Diameter of the print bed. It is assumed that origin (0,0) is located in the center.">
            Diameter
          </span>
          <div className="bed-pair">
            <input
              aria-label="Diameter"
              title="Diameter of the print bed. It is assumed that origin (0,0) is located in the center."
              inputMode="decimal"
              value={drafts.diameter}
              onChange={(event) => onDraft({ ...drafts, diameter: event.target.value })}
              onBlur={(event) => onCommitDiameter(event.currentTarget.value)}
              onKeyDown={(event) => event.key === "Enter" && onCommitDiameter(event.currentTarget.value)}
            />
            <span className="unit">mm</span>
          </div>
        </div>
      )}
      {state.page === "custom" && (
        <>
          <button className="button bed-load-stl" type="button" onClick={() => stlInput.current?.click()}>
            Load shape from STL...
          </button>
          <input
            ref={stlInput}
            className="bed-hidden-input"
            type="file"
            accept=".stl"
            aria-label="Load shape from STL"
            onChange={(event) => {
              const file = event.target.files?.[0];
              event.target.value = "";
              if (file) onLoadStl(file);
            }}
          />
        </>
      )}
    </fieldset>
  );
}

export function FilePanel({
  title,
  value,
  exists,
  accept,
  onLoad,
  onRemove,
}: {
  title: "Texture" | "Model";
  value: string;
  exists: boolean;
  accept: string;
  onLoad: (file: File) => void;
  onRemove: () => void;
}) {
  const set = value !== "";
  const label = !set ? "None" : value.split(/[\\/]/).pop() || value;
  const missing = set && !exists;
  const tooltip = !set ? undefined : missing ? `Not found: ${value}` : value;
  return (
    <fieldset className="bed-shape-box">
      <legend>{title}</legend>
      <span
        className={missing ? "bed-file-name missing" : "bed-file-name"}
        title={tooltip}
        data-testid={`bed-${title.toLowerCase()}-name`}
      >
        {label}
      </span>
      <label className="button bed-file-load">
        Load...
        <input
          className="bed-hidden-input"
          type="file"
          accept={accept}
          aria-label={`Load ${title.toLowerCase()}`}
          onChange={(event) => {
            const file = event.target.files?.[0];
            event.target.value = "";
            if (file) onLoad(file);
          }}
        />
      </label>
      <button className="button" type="button" disabled={!set} onClick={onRemove}>
        Remove
      </button>
    </fieldset>
  );
}
