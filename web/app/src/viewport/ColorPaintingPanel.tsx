import type { SceneObject } from "@ares-slicer/wasm";
import { useEffect, useId, useState } from "react";
import { eraseAllPaint, type PaintTool, useColorBrush } from "../state/colorPainting";
import { applyGapFill, useGapFill } from "../state/gapFill";
import { activeFilamentNames, remapFilaments } from "../state/filamentAssignment";
import { slotColours } from "../state/filamentColours";
import { useApp } from "../state/store";
import { showToolError } from "../state/toolError";
import { PaintActions } from "./PaintActions";
import { FilamentsRow, RemapSection } from "./ColorPaintingRows";
import { usePaintTool } from "./usePaintTool";
import "./colorPainting.css";

const limitNotice = (count: number) =>
  `Filament count exceeds the maximum number that painting tool supports. Only the first ${count} filaments will be available in painting tool.`;

/** The project window's filament-row limit (`GLGizmoMmuSegmentation.hpp:90-94`: `EnforcerBlockerType::ExtruderMax`, 32). */
const EXTRUDERS_LIMIT = 32;

/** The tool row (`GLGizmoMmuSegmentation.cpp:507-553`). */
const TOOLS: [name: string, tool: PaintTool][] = [
  ["Circle", "circle"],
  ["Sphere", "sphere"],
  ["Triangle", "triangle"],
  ["Height Range", "heightRange"],
  ["Fill", "fill"],
  ["Gap Fill", "gapFill"],
];

function ToolButtons({ selected, onSelect }: { selected: PaintTool; onSelect: (tool: PaintTool) => void }) {
  return (
    <>
      <div className="paint-label">Tool type</div>
      <div className="paint-tools" role="group" aria-label="Tool type">
        {TOOLS.map(([name, tool]) => (
          <button
            key={name}
            type="button"
            className="button"
            aria-pressed={selected === tool}
            onClick={() => onSelect(tool)}
          >
            {name}
          </button>
        ))}
      </div>
    </>
  );
}

function PaintSlider({
  label,
  min,
  max,
  step,
  value,
  display,
  onChange,
}: {
  label: string;
  min: number;
  max: number;
  step: number;
  value: number;
  display: string;
  onChange: (value: number) => void;
}) {
  return (
    <label className="paint-slider">
      <span>{label}</span>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(event) => onChange(Number(event.target.value))}
      />
      <span>{display}</span>
    </label>
  );
}

function PaintChecks() {
  const brush = useColorBrush();
  return (
    <div className="paint-checks">
      <label>
        <input
          type="checkbox"
          checked={brush.verticalOnly}
          onChange={(event) =>
            useColorBrush.setState({
              verticalOnly: event.target.checked,
              horizontalOnly: event.target.checked ? false : brush.horizontalOnly,
            })
          }
        />
        Vertical
      </label>
      <label>
        <input
          type="checkbox"
          checked={brush.horizontalOnly}
          onChange={(event) =>
            useColorBrush.setState({
              horizontalOnly: event.target.checked,
              verticalOnly: event.target.checked ? false : brush.verticalOnly,
            })
          }
        />
        Horizontal
      </label>
    </div>
  );
}

function ToolValues({
  object,
  slicing,
  run,
}: {
  object: SceneObject;
  slicing: boolean;
  run: (work: Promise<unknown>) => void;
}) {
  const brush = useColorBrush();
  const area = useGapFill((state) => state.gapArea);
  const setBrush = useColorBrush.setState;
  const isBrush = brush.tool === "circle" || brush.tool === "sphere";
  return (
    <>
      {isBrush && (
        <PaintSlider
          label="Brush size"
          min={0.1}
          max={8}
          step={0.1}
          value={brush.radius}
          display={brush.radius.toFixed(2)}
          onChange={(radius) => setBrush({ radius })}
        />
      )}
      {(isBrush || brush.tool === "triangle") && <PaintChecks />}
      {brush.tool === "fill" && (
        <>
          {brush.edgeDetection && (
            <PaintSlider
              label="Smart fill angle"
              min={0}
              max={90}
              step={1}
              value={brush.smartFillAngle}
              display={`${Math.round(brush.smartFillAngle)}°`}
              onChange={(smartFillAngle) => setBrush({ smartFillAngle })}
            />
          )}
          <label className="paint-check">
            <input
              type="checkbox"
              checked={brush.edgeDetection}
              onChange={(event) => setBrush({ edgeDetection: event.target.checked })}
            />
            Edge detection
          </label>
        </>
      )}
      {brush.tool === "heightRange" && (
        <PaintSlider
          label="Height range:"
          min={0.1}
          max={8}
          step={0.2}
          value={brush.height}
          display={brush.height.toFixed(2)}
          onChange={(height) => setBrush({ height })}
        />
      )}
      {brush.tool === "gapFill" && (
        <>
          <PaintSlider
            label="Gap area:"
            min={0}
            max={5}
            step={0.2}
            value={area}
            display={area.toFixed(2)}
            onChange={(gapArea) => useGapFill.setState({ gapArea })}
          />
          <button
            type="button"
            className="button"
            disabled={slicing}
            onClick={() => run(applyGapFill(object.id, "color"))}
          >
            Apply
          </button>
        </>
      )}
    </>
  );
}

/**
 * GLGizmoMmuSegmentation's window: Filaments, Remap filaments, Tool type, the active tool's value rows,
 * the separator and the shared Erase all / Done bottom row (`GLGizmoMmuSegmentation.cpp:440-695`).
 */
export function ColorPaintingPanel({ object, onClose }: { object: SceneObject; onClose: () => void }) {
  const selection = useApp((state) => state.presetSelection);
  const scene = useApp((state) => state.scene);
  const slicing = useApp((state) => state.slice.status === "slicing");
  const titleId = useId();
  const swatches = slotColours(selection, scene?.settings ?? null, scene?.filamentSlots);
  const filamentCount = activeFilamentNames(selection, scene).length;
  const identity = [...Array(Math.min(filamentCount, EXTRUDERS_LIMIT)).keys()].map((index) => index + 1);
  const [table, setTable] = useState(identity);
  const targets = table.length === identity.length ? table : identity;
  const [open, setOpen] = useState<number | null>(null);
  const filament = useColorBrush((state) => state.filament);
  const selectedTool = useColorBrush((state) => state.tool);
  usePaintTool(object.id, "color", onClose);
  const run = (work: Promise<unknown>) => void work.catch(showToolError);
  const used = object.usedFilaments.filter((item) => item <= EXTRUDERS_LIMIT);
  useEffect(() => {
    if (filament > filamentCount) useColorBrush.setState({ filament: 1 });
  }, [filament, filamentCount]);
  return (
    <section className="popup color-painting" aria-labelledby={titleId}>
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1 id={titleId}>Color Painting</h1>
        </div>
      </header>
      <div className="dialog-body">
        {filamentCount > EXTRUDERS_LIMIT && (
          <p className="paint-notice" role="status">
            {limitNotice(EXTRUDERS_LIMIT)}
          </p>
        )}
        <FilamentsRow
          identity={identity}
          swatches={swatches}
          selected={filament}
          onSelect={(index) => useColorBrush.setState({ filament: index })}
        />
        <RemapSection
          used={used}
          identity={identity}
          targets={targets}
          swatches={swatches}
          open={open}
          setOpen={setOpen}
          slicing={slicing}
          onRemap={() => {
            setOpen(null);
            setTable(identity);
            run(remapFilaments(object.id, targets));
          }}
          onReset={() => {
            setOpen(null);
            setTable(identity);
          }}
          onPick={(from, to) => {
            setTable(targets.with(from - 1, to));
            setOpen(null);
          }}
        />
        <ToolButtons selected={selectedTool} onSelect={(next) => useColorBrush.setState({ tool: next })} />
        <ToolValues object={object} slicing={slicing} run={run} />
        <hr className="paint-separator" />
        <PaintActions
          onClose={onClose}
          erase={() => run(eraseAllPaint(object.id))}
          eraseDisabled={!object.painted.color || slicing}
        />
      </div>
    </section>
  );
}
