import type { SceneObject, VolumeType } from "@ares-slicer/wasm";
import { useState } from "react";
import { selectLayerRangeRoot } from "../state/layerRanges";
import { CubeSmallIcon, OrcaIcon } from "../shell/icons";
import { CopiesDialog } from "./CopiesDialog";
import { RowMenu } from "./RowMenu";
import { ObjectWarning } from "./ObjectWarning";
import { chooseFilamentTarget, sameTarget } from "../state/filamentAssignment";
import { FilamentCell } from "./FilamentCell";
import { objectInstanceKeys } from "../state/clipboard";
import { requestZoomToSelection } from "../viewport/zoomSelection";
import { useApp } from "../state/store";
import { rowKey } from "../state/listSelection";
import { openLayerHeightTool } from "../state/layerHeight";
import { useRowDrag } from "../state/rowDrag";
import { rowDragProps } from "./rowDragProps";

/** MenuFactory::get_volume_bitmaps, indexed by ModelVolumeType. */
const VOLUME_ICON: Record<VolumeType, string> = {
  ModelPart: "menu_add_part",
  NegativeVolume: "menu_add_negative",
  ParameterModifier: "menu_add_modifier",
  SupportBlocker: "menu_support_blocker",
  SupportEnforcer: "menu_support_enforcer",
};

/** ObjectDataViewModel object node; volumes become child nodes once there is more than one. */
export function ObjectNode({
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
  const over = useRowDrag((state) => state.over);
  const objectDrag = rowDragProps(
    rowKey({ kind: "object", object: object.id }),
    index,
    undefined,
    over,
    selection.length,
  );
  const parts = object.volumes.length > 1 ? object.volumes : [];
  const printable = object.instances.some((instance) => instance.printable);
  const ranges = object.layerConfigRanges ?? [];
  const selectedInstance = useApp((state) => state.selectedInstance);
  const partInstance = selectedInstance !== null && selectedInstance < object.instances.length ? selectedInstance : 0;
  // ObjectDataViewModel's "Instances" node with an "Instance N" item each, for more than one.
  const instances = object.instances.length > 1 ? object.instances : [];
  const hasChildren = parts.length > 0 || instances.length > 0 || ranges.length > 0;
  const open =
    expanded ||
    layerSelection?.object === object.id ||
    selection.some((item) => item.object === object.id && (item.volume !== undefined || item.instance !== undefined));
  return (
    <>
      <div
        role="treeitem"
        aria-selected={objectSelected}
        data-object-id={object.id}
        data-list-row={rowKey({ kind: "object", object: object.id })}
        aria-expanded={hasChildren ? open : undefined}
        className={`object-row${nested ? " object-nested" : ""}${objectSelected ? " selected" : ""}${printable ? "" : " unprintable"}${objectDrag.dropClass}`}
        {...objectDrag.handlers}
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
        {object.hasVariableLayer && (
          <button
            type="button"
            className="object-variable-height"
            aria-label={`Variable layer height for ${name}`}
            title="Variable layer height"
            onClick={(event) => {
              event.stopPropagation();
              chooseFilamentTarget({ object: object.id }, "select");
              openLayerHeightTool();
            }}
          >
            <OrcaIcon name="obj_variable_layer_height" size={16} />
          </button>
        )}
        <FilamentCell name={name} target={{ object: object.id }} slot={object.filament ?? 1} />
        {object.instances.length > 1 && (
          <span className="object-count" title="Instances">
            ×{object.instances.length}
          </span>
        )}
      </div>
      {menu && (
        <RowMenu
          object={object}
          index={index}
          menu={menu}
          selection={selection}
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
        parts.map((volume, volumeIndex) => {
          const partDrag = rowDragProps(
            rowKey({ kind: "part", object: object.id, volume: volume.id }),
            index,
            volumeIndex,
            over,
            selection.length,
          );
          return (
            <div
              key={volume.id}
              role="treeitem"
              data-list-row={rowKey({ kind: "part", object: object.id, volume: volume.id })}
              aria-selected={selectedRow({ volume: volume.id, instance: partInstance })}
              className={`object-row object-part${selectedRow({ volume: volume.id, instance: partInstance }) ? " selected" : ""}${partDrag.dropClass}`}
              {...partDrag.handlers}
              title={
                volume.preciseSeam ? `Precise Seam (${volume.preciseSeam.replace("precise_seam_", "")})` : volume.type
              }
              onDoubleClick={(event) => {
                if (event.target instanceof Element && event.target.closest(".filament-cell")) return;
                requestZoomToSelection();
              }}
              onContextMenu={(event) => {
                event.preventDefault();
                chooseFilamentTarget(
                  { object: object.id, volume: volume.id, instance: partInstance },
                  "context",
                  "list",
                );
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
          );
        })}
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
              data-list-row={rowKey({ kind: "layer", object: object.id, min: range.minZ, max: range.maxZ })}
              data-range={`${range.minZ}:${range.maxZ}`}
              className={`object-row object-part object-layer-range${selectedRange ? " selected" : ""}`}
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
            data-list-row={rowKey({ kind: "instance", object: object.id, instance })}
            aria-selected={selectedRow({ instance })}
            className={`object-row object-part${selectedRow({ instance }) ? " selected" : ""}`}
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
