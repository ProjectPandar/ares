import type { Scene, SceneObject, ScenePlate, VolumeType } from "@ares-slicer/wasm";
import { Fragment, type ReactNode, useEffect, useRef, useState } from "react";
import { selectLayerRange, selectLayerRangeRoot } from "../state/layerRanges";
import { cmdDown, isShortcut } from "../shell/keys";
import { CubeSmallIcon, OrcaIcon } from "../shell/icons";
import { CopiesDialog } from "./CopiesDialog";
import { ObjectMenu } from "./ObjectMenu";
import { PlateMenu } from "./PlateMenu";
import { ObjectWarning } from "./ObjectWarning";
import { chooseFilamentTarget, sameTarget } from "../state/filamentAssignment";
import { FilamentCell } from "./FilamentCell";
import { arrange } from "../state/arrange";
import { deletePlate, lockPlate, selectPlate } from "../state/plates";
import { objectInstanceKeys } from "../state/clipboard";
import { requestZoomToSelection } from "../viewport/zoomSelection";
import { clickRow, type ListRow, type SelectionModeName } from "../state/listSelection";
import { setSelectionMode } from "../state/selectionMode";
import { isDual } from "../state/extruders";
import { type GroupingInput, openPlateGrouping } from "../state/plateGrouping";
import { openPlateSequences, type SequenceInput } from "../state/plateSequences";
import { useApp } from "../state/store";
import { PlateGroupingDialog } from "./PlateGroupingDialog";
import { PlateSettingsDialog } from "./PlateSettingsDialog";

/** MenuFactory::get_volume_bitmaps, indexed by ModelVolumeType. */
const VOLUME_ICON: Record<VolumeType, string> = {
  ModelPart: "menu_add_part",
  NegativeVolume: "menu_add_negative",
  ParameterModifier: "menu_add_modifier",
  SupportBlocker: "menu_support_blocker",
  SupportEnforcer: "menu_support_enforcer",
};

/** ObjectDataViewModel object node; volumes become child nodes once there is more than one. */
function ObjectNode({
  object,
  name,
  selected,
  nested = false,
}: {
  object: SceneObject;
  name: string;
  selected: boolean;
  nested?: boolean;
}) {
  const [expanded, setExpanded] = useState(false);
  const [menu, setMenu] = useState<{ at: [number, number]; instance?: number; volume?: number } | null>(null);
  const [copies, setCopies] = useState(false);
  const selection = useApp((state) => state.filamentSelection);
  const layerSelection = useApp((state) => state.layerRangeSelection);
  const selectedRow = (target: { volume?: number; instance?: number } = {}) =>
    selection.some((item) => sameTarget(item, { object: object.id, ...target }));
  const objectSelected = selectedRow() || (selection.length === 0 && selected);
  const index = useApp((state) => state.scene?.objects.findIndex(({ id }) => id === object.id) ?? -1);
  const parts = object.volumes.length > 1 ? object.volumes : [];
  const printable = object.instances.some((instance) => instance.printable);
  const ranges = object.layerConfigRanges ?? [];
  // ObjectDataViewModel's "Instances" node with an "Instance N" item each, for more than one.
  const instances = object.instances.length > 1 ? object.instances : [];
  const hasChildren = parts.length > 0 || instances.length > 0 || ranges.length > 0;
  const open = expanded || layerSelection?.object === object.id;
  return (
    <>
      <div
        role="treeitem"
        aria-selected={objectSelected}
        data-object-id={object.id}
        data-list-row={`object:${object.id}`}
        aria-expanded={hasChildren ? open : undefined}
        className={`object-row${nested ? " object-nested" : ""}${objectSelected ? " selected" : ""}${printable ? "" : " unprintable"}`}
        onClick={(event) => chooseFilamentTarget({ object: object.id }, cmdDown(event) ? "toggle" : "select", "list")}
        onDoubleClick={(event) => {
          if (event.target instanceof Element && event.target.closest(".filament-cell")) return;
          requestZoomToSelection();
        }}
        onContextMenu={(event) => {
          // ObjectList's right click selects the item, then shows its menu.
          event.preventDefault();
          chooseFilamentTarget({ object: object.id }, "context", "list");
          setMenu({ at: [event.clientX, event.clientY] });
        }}
      >
        <button
          className={`object-expander${hasChildren ? "" : " hidden"}`}
          aria-label="Toggle parts"
          tabIndex={-1}
          onClick={(event) => {
            event.stopPropagation();
            setExpanded(!expanded);
          }}
        />
        <CubeSmallIcon />
        <ObjectWarning objectIndex={index} health={object} />
        <span className="object-name">{name}</span>
        <FilamentCell name={name} target={{ object: object.id }} slot={object.filament ?? 1} />
        {object.instances.length > 1 && (
          <span className="object-count" title="Instances">
            ×{object.instances.length}
          </span>
        )}
      </div>
      {menu && (
        <ObjectMenu
          objectId={object.id}
          instance={menu.instance}
          volume={menu.volume}
          position={menu.at}
          onClose={() => setMenu(null)}
          onCopies={() => setCopies(true)}
          onClone={(cloneIndex, instance) =>
            useApp.setState({
              cloneDialog: instance === undefined ? objectInstanceKeys(cloneIndex) : [[cloneIndex, instance]],
            })
          }
        />
      )}
      {copies && index >= 0 && (
        <CopiesDialog object={index} count={object.instances.length} onClose={() => setCopies(false)} />
      )}
      {open &&
        parts.map((volume, volumeIndex) => (
          <div
            key={volume.id}
            role="treeitem"
            data-list-row={`part:${object.id}:${volume.id}`}
            aria-selected={selectedRow({ volume: volume.id })}
            className={`object-row object-part${selectedRow({ volume: volume.id }) ? " selected" : ""}`}
            title={
              volume.preciseSeam ? `Precise Seam (${volume.preciseSeam.replace("precise_seam_", "")})` : volume.type
            }
            onDoubleClick={(event) => {
              if (event.target instanceof Element && event.target.closest(".filament-cell")) return;
              requestZoomToSelection();
            }}
            onClick={(event) =>
              chooseFilamentTarget(
                { object: object.id, volume: volume.id },
                cmdDown(event) ? "toggle" : "select",
                "list",
              )
            }
            onContextMenu={(event) => {
              event.preventDefault();
              chooseFilamentTarget({ object: object.id, volume: volume.id }, "context", "list");
              setMenu({ at: [event.clientX, event.clientY], volume: volume.id });
            }}
          >
            <OrcaIcon name={VOLUME_ICON[volume.type]} />
            <ObjectWarning objectIndex={index} volumeIndex={volumeIndex} health={volume} />
            <span className="object-name">{volume.name || `Part ${volume.id}`}</span>
            {(volume.type === "ModelPart" || volume.type === "ParameterModifier") && (
              <FilamentCell
                name={volume.name || `Part ${volume.id}`}
                target={{ object: object.id, volume: volume.id }}
                slot={volume.type === "ModelPart" ? volume.effectiveFilament : (volume.filament ?? 0)}
                modifier={volume.type === "ParameterModifier"}
              />
            )}
          </div>
        ))}
      {open && ranges.length > 0 && (
        <div
          role="treeitem"
          aria-selected={layerSelection?.object === object.id && layerSelection.kind === "root"}
          data-testid="layers-root"
          className={`object-row object-part object-layer-root${layerSelection?.object === object.id && layerSelection.kind === "root" ? " selected" : ""}`}
          onClick={(event) => {
            event.stopPropagation();
            selectLayerRangeRoot(object.id);
          }}
        >
          <span className="object-name">Layers</span>
        </div>
      )}
      {open &&
        ranges.map((range) => {
          const selectedRange =
            layerSelection?.object === object.id &&
            layerSelection.kind === "range" &&
            layerSelection.min === range.minZ &&
            layerSelection.max === range.maxZ;
          return (
            <div
              key={`${range.minZ}:${range.maxZ}`}
              role="treeitem"
              aria-selected={selectedRange}
              data-testid="layer-range-row"
              data-list-row={`layer:${object.id}:${range.minZ}:${range.maxZ}`}
              data-range={`${range.minZ}:${range.maxZ}`}
              className={`object-row object-part object-layer-range${selectedRange ? " selected" : ""}`}
              onClick={(event) => {
                event.stopPropagation();
                selectLayerRange(object.id, range.minZ, range.maxZ);
              }}
            >
              <span className="object-name">{`Range ${range.minZ.toFixed(2)}-${range.maxZ.toFixed(2)} (mm)`}</span>
            </div>
          );
        })}
      {open && instances.length > 0 && (
        <div role="treeitem" className="object-row object-part">
          <span className="object-name">Instances</span>
        </div>
      )}
      {open &&
        instances.map((_, instance) => (
          <div
            key={instance}
            role="treeitem"
            data-list-row={`instance:${object.id}:${instance}`}
            aria-selected={selectedRow({ instance })}
            className={`object-row object-part${selectedRow({ instance }) ? " selected" : ""}`}
            onClick={(event) =>
              chooseFilamentTarget({ object: object.id, instance }, cmdDown(event) ? "toggle" : "select", "list")
            }
            onDoubleClick={() => requestZoomToSelection()}
            onContextMenu={(event) => {
              event.preventDefault();
              chooseFilamentTarget({ object: object.id, instance }, "context", "list");
              setMenu({ at: [event.clientX, event.clientY], instance });
            }}
          >
            <span className="object-name">{`Instance ${instance + 1}`}</span>
          </div>
        ))}
    </>
  );
}

/** An object sits under the plate holding its first instance (ObjectDataViewModel::AddPlate, `contain_instance_totally(obj_idx, 0)`). */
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
