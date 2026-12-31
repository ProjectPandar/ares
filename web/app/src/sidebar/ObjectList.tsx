import type { Scene, SceneObject, ScenePlate } from "@ares-slicer/wasm";
import { Fragment, type ReactNode, useEffect, useRef, useState } from "react";
import { cmdDown, isShortcut } from "../shell/keys";
import { PlateMenu } from "./PlateMenu";
import { ObjectNode } from "./ObjectNode";
import { arrange } from "../state/arrange";
import { deletePlate, lockPlate, selectPlate } from "../state/plates";
import { clickRow, type ListRow, type SelectionModeName } from "../state/listSelection";
import { setSelectionMode } from "../state/selectionMode";
import { isDual } from "../state/extruders";
import { type GroupingInput, openPlateGrouping } from "../state/plateGrouping";
import { openPlateSequences, type SequenceInput } from "../state/plateSequences";
import { useApp } from "../state/store";
import { PlateGroupingDialog } from "./PlateGroupingDialog";
import { PlateSettingsDialog } from "./PlateSettingsDialog";
const onPlate = ({ instances: [first] }: SceneObject, plate: ScenePlate) =>
  plate.instances.some(([id, instance]) => id === first.id[0] && instance === first.id[1]) &&
  !plate.outside?.some(([id, instance]) => id === first.id[0] && instance === first.id[1]);

/**
 * The plater's plates, each listing its objects (ObjectList::reload_all_plates), and the "Outside"
 * node of objects on no plate (ObjectDataViewModel::AddOutsidePlate), shown while it has any.
 */
function PlateNodes({ scene, object }: { scene: Scene; object: (object: SceneObject, nested: boolean) => ReactNode }) {
  const current = useApp((state) => state.currentPlate);
  const slicing = useApp((state) => state.slice.status === "slicing");
  const arranging = useApp((state) => state.arranging);
  const arrangeable = useApp((state) => state.arrange !== null);
  const outside = scene.objects.filter((item) => !scene.plates.some((plate) => onPlate(item, plate)));
  const [plateMenu, setPlateMenu] = useState<{ plate: number; at: [number, number] } | null>(null);
  const dual = useApp((state) => isDual(state.printerPanel));
  const [grouping, setGrouping] = useState<GroupingInput | null>(null);
  const [sequences, setSequences] = useState<SequenceInput | null>(null);
  return (
    <>
      {scene.plates.map((plate, index) => (
        <Fragment key={plate.id}>
          <div
            role="treeitem"
            aria-selected={index === current}
            className={`object-row plate-row${index === current ? " selected" : ""}`}
            onClick={() => void selectPlate(index)}
            onContextMenu={(event) => {
              // ObjectList's right click selects the plate row, making it current and
              // clearing the canvas selection before the plate menu opens
              // (OnContextMenu / list_manipulation, GUI_ObjectList.cpp:1699).
              event.preventDefault();
              useApp.setState({
                selectedObject: null,
                selectedInstance: null,
                filamentSelection: [],
                optionJump: null,
              });
              void selectPlate(index);
              setPlateMenu({ plate: index, at: [event.clientX, event.clientY] });
            }}
          >
            <span className="object-name">
              Plate {plate.id}
              {plate.name ? ` (${plate.name})` : ""}
            </span>
            {/* PartPlate arrange icon (plate_arrange): makes the plate current and arranges it. */}
            {arrangeable && (
              <button
                className="plate-arrange"
                aria-label={`Arrange plate ${plate.id}`}
                title="Arrange objects on current plate"
                disabled={slicing || arranging}
                onClick={(event) => {
                  event.stopPropagation();
                  void arrange(index);
                }}
              />
            )}
            {/* PartPlate lock icon (PartPlate.cpp:2629-2645): toggles the plate's lock. */}
            <button
              className="plate-lock"
              aria-label={`Lock plate ${plate.id}`}
              aria-pressed={plate.locked === true}
              title={plate.locked ? "Unlock current plate" : "Lock current plate"}
              disabled={slicing || arranging}
              onClick={(event) => {
                event.stopPropagation();
                void lockPlate(index, !plate.locked);
              }}
            />
            {/* PartPlate filament grouping icon on a dual-extruder Bambu printer (PartPlate.cpp:2648-2656). */}
            {dual && (
              <button
                className="plate-grouping-icon"
                aria-label={`Filament grouping of plate ${plate.id}`}
                title="Filament grouping"
                disabled={slicing || arranging}
                onClick={(event) => {
                  event.stopPropagation();
                  void openPlateGrouping(index).then(setGrouping);
                }}
              />
            )}
            {/* PartPlate plate settings icon (PartPlate.cpp:2736-2749): makes the plate current and opens its settings. */}
            <button
              className="plate-settings-icon"
              aria-label={`Customize plate ${plate.id}`}
              title="Customize current plate"
              disabled={slicing || arranging}
              onClick={(event) => {
                event.stopPropagation();
                void openPlateSequences(index).then(setSequences);
              }}
            />
            {/* PartPlate delete icon (plate_close), shown while the list has more than one plate. */}
            {scene.plates.length > 1 && (
              <button
                className="plate-delete"
                aria-label={`Delete plate ${plate.id}`}
                title="Remove this plate"
                disabled={slicing}
                onClick={(event) => {
                  event.stopPropagation();
                  void deletePlate(index);
                }}
              >
                ×
              </button>
            )}
          </div>
          {scene.objects.filter((item) => onPlate(item, plate)).map((item) => object(item, true))}
        </Fragment>
      ))}
      {plateMenu && <PlateMenu plate={plateMenu.plate} position={plateMenu.at} onClose={() => setPlateMenu(null)} />}
      {grouping && <PlateGroupingDialog input={grouping} onClose={() => setGrouping(null)} />}
      {sequences && <PlateSettingsDialog input={sequences} onClose={() => setSequences(null)} />}
      {outside.length > 0 && (
        <>
          <div role="treeitem" aria-selected={false} className="object-row plate-row">
            <span className="object-name">Outside</span>
          </div>
          {outside.map((item) => object(item, true))}
        </>
      )}
    </>
  );
}

export function ObjectList() {
  const scene = useApp((state) => state.scene);
  const selected = useApp((state) => state.selectedObject);
  const fileName = useApp((state) => state.file?.name);
  const isStlBatch = useApp((state) => state.file?.kind === "stl-batch");
  const isModel = useApp((state) => state.file?.kind === "model");
  // F2 renames the selected object or part; the shortcut dispatcher handles the registry keys.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!isShortcut(event) || cmdDown(event) || event.altKey || event.key !== "F2") return;
      const { scene: current, selectedObject, filamentSelection, layerRangeSelection } = useApp.getState();
      if (layerRangeSelection) return;
      const selection = filamentSelection;
      const target = selection.length === 1 ? selection[0] : null;
      if (target?.volume !== undefined) {
        const objectIndex = current?.objects.findIndex(({ id }) => id === target.object) ?? -1;
        const volumeIndex =
          objectIndex >= 0 ? current!.objects[objectIndex].volumes.findIndex(({ id }) => id === target.volume) : -1;
        if (objectIndex >= 0 && volumeIndex >= 0) {
          event.preventDefault();
          useApp.setState({
            renameDialog: {
              object: objectIndex,
              volume: target.volume,
              name: current!.objects[objectIndex].volumes[volumeIndex].name,
            },
          });
        }
        return;
      }
      const index = current?.objects.findIndex(({ id }) => id === selectedObject) ?? -1;
      if (selectedObject !== null && index >= 0) {
        event.preventDefault();
        useApp.setState({ renameDialog: { object: index, name: current!.objects[index].name } });
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  const listSelection = useRef<{ selected: ListRow[]; anchor: ListRow | null; mode: SelectionModeName }>({
    selected: [],
    anchor: null,
    mode: "instance",
  });
  const parseRow = (text: string): ListRow | null => {
    const [kind, object, value, extra] = text.split(":");
    if (kind === "object") return { kind: "object", object: Number(object) };
    if (kind === "part") return { kind: "part", object: Number(object), volume: Number(value) };
    if (kind === "instance") return { kind: "instance", object: Number(object), instance: Number(value) };
    if (kind === "layer") return { kind: "layer", object: Number(object), min: Number(value), max: Number(extra) };
    return null;
  };
  const onListClick = (event: React.MouseEvent<HTMLDivElement>) => {
    if (event.target instanceof Element && event.target.closest("button, .filament-cell")) return;
    const element = (event.target as Element).closest?.(".object-row[data-list-row]");
    if (!element || !scene) return;
    event.stopPropagation();
    const rows = [...event.currentTarget.querySelectorAll<HTMLElement>(".object-row[data-list-row]")]
      .map((row) => parseRow(row.dataset.listRow ?? ""))
      .filter((row): row is ListRow => row !== null);
    const clicked = parseRow(element.getAttribute("data-list-row") ?? "");
    if (!clicked) return;
    const result = clickRow(rows, listSelection.current, clicked, {
      shift: event.shiftKey,
      toggle: event.metaKey || event.ctrlKey,
    });
    listSelection.current = { selected: result.selected, anchor: result.anchor, mode: result.mode };
    if (result.mode !== "layer") setSelectionMode(result.mode);
    const targetOf = (row: ListRow) => {
      if (row.kind === "layer") return null;
      return row.kind === "object"
        ? { object: row.object }
        : row.kind === "part"
          ? { object: row.object, volume: row.volume }
          : { object: row.object, instance: row.instance };
    };
    const targets = result.selected.flatMap((row) => {
      const target = targetOf(row);
      return target ? [target] : [];
    });
    const layers = result.selected.filter((row) => row.kind === "layer");
    const active = targets.at(-1);
    useApp.setState({
      filamentSelection: targets,
      layerRangeSelection: layers.length
        ? {
            object: layers.at(-1)!.object,
            kind: "range" as const,
            min: (layers.at(-1) as { min: number }).min,
            max: (layers.at(-1) as { max: number }).max,
          }
        : null,
      selectedObject: active?.object ?? null,
      selectedInstance: active && "instance" in active ? (active.instance ?? null) : null,
      objectInfoLoad: null,
      layerRangeHint: null,
      optionJump: null,
      ...(result.conflict
        ? {
            listSelectionConflict:
              "Selection conflicts\n\n" +
              (result.conflict === "instance"
                ? "If the first selected item is an object, the second should also be an object."
                : "If the first selected item is a part, the second should be a part in the same object."),
          }
        : {}),
    });
  };
  if (!scene) return <div className="side-empty">No objects</div>;
  const node = (object: SceneObject, nested: boolean) => (
    <ObjectNode
      key={`${nested}-${object.id}`}
      object={object}
      selected={selected === object.id}
      nested={nested}
      // load_stl names the object after the file; single-STL wasm scenes do not carry it, while 3MF and stl-batch do.
      name={(scene.format !== "3mf" && !isStlBatch && !isModel ? fileName : object.name) || `Object ${object.id}`}
    />
  );
  return (
    <div className="object-list" role="tree" data-testid="object-list" onClickCapture={onListClick}>
      {scene.plates.length ? (
        <PlateNodes scene={scene} object={node} />
      ) : (
        scene.objects.map((object) => node(object, false))
      )}
    </div>
  );
}
