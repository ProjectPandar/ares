import { deleteSelection } from "../state/clipboard";
import { instanceEdits } from "./instanceEdits";
import { useEffect, useRef, useState } from "react";
import {
  centerObject,
  centerObjects,
  changeInstances,
  deleteInstance,
  deleteObject,
  mirrorInstance,
  scaleToFit,
} from "../state/plates";
import { assembleAvailability, assembleSelection } from "../state/assemble";
import { ObjectMenuStlExport } from "./ObjectMenuStlExport";
import { setAutoDrop, setPrintable, toggleAutoDrop, togglePrintable } from "../state/printable";
import { useApp } from "../state/store";
import { sameTarget } from "../state/filamentAssignment";
import { ObjectMenuHeightRange } from "./ObjectMenuHeightRange";
import { partsSelection } from "../state/partsSelection";
import { invalidateCut } from "../state/menuCommands";
import { FilamentAssignment } from "./FilamentAssignment";
import { ObjectFlushOptions } from "./ObjectFlushOptions";
import { ObjectMenuAlignDistribute } from "./ObjectMenuAlignDistribute";
import { ObjectMenuFillBed } from "./ObjectMenuFillBed";
import { ObjectMenuSeparateInstances } from "./ObjectMenuSeparateInstances";
import { DropItem, VolumeDropItems, useDropMenu } from "./ObjectMenuDrop";
import { ObjectMenuSplit } from "./ObjectMenuSplit";
import { ObjectMenuVolumes } from "./ObjectMenuVolumes";
import { FixModelMenuItem } from "./FixModelMenu";
import { SimplifyMenuItem } from "./SimplifyMenuItem";
import { SmoothMeshMenuItem } from "./SmoothMeshMenuItem";
import { ObjectMenuParameterTable } from "./ObjectMenuParameterTable";
import { ObjectMenuProcessSettings } from "./ObjectMenuProcessSettings";
import { ObjectMenuMore } from "./ObjectMenuMore";
import { shortcutAria } from "../shortcuts/labels";
import { requestEmbossOpen } from "../state/embossController";
import { requestSvgOpen } from "../state/svgController";
/** MenuFactory::append_menu_item_transform's mirror items (GUI_Factories.cpp:1353-1363). */
const MIRROR = [
  { label: "Along X Axis", tooltip: "Mirror along the X axis" },
  { label: "Along Y Axis", tooltip: "Mirror along the Y axis" },
  { label: "Along Z Axis", tooltip: "Mirror along the Z axis" },
] as const;

/** The instance items (GUI_Factories.cpp:2310-2315), with their shortcuts. */
const INSTANCE_ITEMS = [
  {
    label: "Add instance",
    shortcut: "AddInstance",
    tooltip: "Add one more instance of the selected object",
    more: true,
  },
  {
    label: "Remove instance",
    shortcut: "RemoveInstance",
    tooltip: "Remove one instance of the selected object",
    more: false,
  },
] as const;

/**
 * The object list's right-click menu, as far as ported: "Clone", "Delete", the instance items, "Center", "Drop", the
 * transform submenu's "Mirror" items and "Scale to build volume" of the object menu (GUI_Factories.cpp:1765). Mirror and scale act on the object's first instance, as the object
 * panel does; Center and Drop act on the whole object, and Center also heads the multi-object
 * selection menu (GUI_Factories.cpp:2224). Closes on a pick, Escape or a click elsewhere.
 */
export function ObjectMenu({
  objectId,
  instance,
  volume,
  position,
  onClose,
  onCopies,
  onClone,
}: {
  objectId: number;
  /** Opened on an instance item: "Delete" removes that instance. */
  instance?: number;
  volume?: number;
  position: [number, number];
  onClose: () => void;
  /** Opens the "Set number of instances" dialog. */
  onCopies: () => void;
  /** Opens the "Clone" dialog for the object or instance at its scene index. */
  onClone: (index: number, instance?: number) => void;
}) {
  const menu = useRef<HTMLDivElement>(null);
  const selected = useApp((state) => state.filamentSelection);
  const target = { object: objectId, volume, instance };
  const targets = selected.some((item) => sameTarget(item, target)) ? selected : [target];
  const object = useApp((state) => state.scene?.objects.findIndex(({ id }) => id === objectId) ?? -1);
  const scene = useApp((state) => state.scene);
  const sceneObjects = scene?.objects;
  const slicing = useApp((state) => state.slice.status === "slicing");
  const busy = useApp(
    ({ slice, arranging, orienting, loadingFile }) =>
      slice.status === "slicing" || arranging || orienting || loadingFile,
  );
  const parts = partsSelection(scene ?? null, targets);
  const singleTarget = targets.length === 1 ? targets[0] : null;
  const replaceVolume =
    volume !== undefined
      ? (sceneObjects?.[object]?.volumes.findIndex(({ id }) => id === volume) ?? -1)
      : (sceneObjects?.[object]?.volumes.length ?? 0) === 1
        ? 0
        : -1;
  const replaceTarget =
    singleTarget && object >= 0 && sceneObjects?.[object]?.isCut !== true && replaceVolume >= 0
      ? { object, volume: replaceVolume }
      : null;
  // Whole-object multi-selection, as object indices, for the multi-selection
  // menu's Center (GUI_Factories.cpp:2224); volume/instance targets keep the
  // single-target menu only (deferred volume mode).
  const multiObjects =
    volume === undefined &&
    targets.length > 1 &&
    targets.every(({ volume: v, instance: i }) => v === undefined && i === undefined)
      ? [
          ...new Set(
            targets
              .map(({ object: id }) => sceneObjects?.findIndex(({ id: sceneId }) => sceneId === id) ?? -1)
              .filter((index) => index >= 0),
          ),
        ]
      : [];
  // Selected instance count, for the distribute items' `can_distribute`
  // gate (GLGizmoAlignment.cpp:538-542: at least three items).
  const multiInstanceCount = multiObjects.reduce(
    (count, index) => count + (sceneObjects?.[index]?.instances.length ?? 0),
    0,
  );
  // Whether any selected object has Auto-Drop on (its first instance's
  // flag, the object-wide carrier), for the Z aligns' `is_z` gate
  // (GLGizmoAlignment.cpp:749-750). No first instance counts as on,
  // mirroring the core derivation.
  const multiAutoDrop = multiObjects.some((index) => sceneObjects?.[index]?.instances[0]?.auto_drop !== false);
  const edits = instanceEdits(sceneObjects?.find(({ id }) => id === objectId));
  const plater = useApp((state) => state.plater);
  // Flush Options is the object menu's (GUI_Factories.cpp:2134), for one whole object the core shows it for.
  const wholeObject = volume === undefined && instance === undefined && targets.length === 1 && object >= 0;
  const [flush, setFlush] = useState<{ object: number; shown: boolean } | null>(null);
  const [isTextVolume, setIsTextVolume] = useState(false);
  const [isSvgVolume, setIsSvgVolume] = useState(false);
  const editVolume =
    volume ?? (sceneObjects?.[object]?.volumes.length === 1 ? sceneObjects[object].volumes[0]?.id : undefined);
  useEffect(() => {
    if (editVolume === undefined || object < 0 || !plater || !sceneObjects?.[object]) return;
    const volumeIndex = sceneObjects[object].volumes.findIndex(({ id }) => id === editVolume);
    if (volumeIndex < 0) return;
    let stale = false;
    void plater
      .textVolumeSettings(object, volumeIndex)
      .then((settings) => !stale && setIsTextVolume(settings !== null))
      .catch(() => !stale && setIsTextVolume(false));
    void plater
      .svgVolumeSettings(object, volumeIndex)
      .then((settings) => !stale && setIsSvgVolume(settings !== null))
      .catch(() => !stale && setIsSvgVolume(false));
    return () => {
      stale = true;
    };
  }, [plater, sceneObjects, object, editVolume]);
  useEffect(() => {
    if (!wholeObject || !plater) return;
    let stale = false;
    void plater.showsFlushOptions(object).then((shown) => !stale && setFlush({ object, shown }));
    return () => {
      stale = true;
    };
  }, [plater, object, wholeObject]);
  const drop = useDropMenu(plater, sceneObjects, targets, volume, onClose);
  const dropDisabled = slicing || !drop.dropEnabled || drop.dropSelection.length === 0;
  useEffect(() => {
    const close = (event: Event) => {
      if (event instanceof KeyboardEvent ? event.key === "Escape" : !menu.current?.contains(event.target as Node))
        onClose();
    };
    document.addEventListener("pointerdown", close);
    document.addEventListener("keydown", close);
    return () => {
      document.removeEventListener("pointerdown", close);
      document.removeEventListener("keydown", close);
    };
  }, [onClose]);
  return (
    <div
      ref={menu}
      className="context-menu"
      role="menu"
      aria-label="Object menu"
      aria-busy={wholeObject && flush?.object !== object}
      style={{
        left: position[0],
        top: position[1],
        maxHeight: `calc(100vh - ${position[1] + 8}px)`,
        overflowY: "auto",
      }}
    >
      {object >= 0 && sceneObjects?.[object]?.isCut === true && (
        <button
          type="button"
          role="menuitem"
          title="Invalidate cut info"
          disabled={slicing}
          onClick={() => {
            onClose();
            void invalidateCut(object);
          }}
        >
          Invalidate cut info
        </button>
      )}
      {volume !== undefined && targets.length === 1 && object >= 0 && (
        <button
          type="button"
          role="menuitem"
          title="Rename the selected part"
          onClick={() => {
            onClose();
            const volumeIndex = sceneObjects?.[object]?.volumes.findIndex(({ id }) => id === volume) ?? -1;
            useApp.setState({
              renameDialog: {
                object,
                volume,
                name: volumeIndex >= 0 ? sceneObjects![object].volumes[volumeIndex].name : "",
              },
            });
          }}
        >
          Rename
        </button>
      )}
      {editVolume !== undefined && isTextVolume && (
        <button
          type="button"
          role="menuitem"
          onClick={() => {
            onClose();
            requestEmbossOpen();
          }}
        >
          Edit text
        </button>
      )}
      {editVolume !== undefined && isSvgVolume && (
        <button
          type="button"
          role="menuitem"
          onClick={() => {
            onClose();
            requestSvgOpen();
          }}
        >
          Edit SVG
        </button>
      )}
      <FilamentAssignment targets={targets} onClose={onClose} />
      <ObjectMenuVolumes targets={targets} volume={volume} objectId={objectId} disabled={busy} onClose={onClose} />
      {volume !== undefined && <ObjectMenuProcessSettings selection={targets} disabled={busy} onClose={onClose} />}
      {wholeObject && flush?.object === object && flush.shown && (
        <ObjectFlushOptions object={object} onClose={onClose} />
      )}
      {volume === undefined && targets.length === 1 && (
        <>
          <button
            type="button"
            role="menuitem"
            title="Rename the selected object"
            onClick={() => {
              onClose();
              useApp.setState({
                renameDialog: { object, name: sceneObjects?.[object]?.name ?? "" },
              });
            }}
          >
            Rename
          </button>
          {/* MenuFactory::append_menu_item_clone (GUI_Factories.cpp:2375-2385). */}
          <button
            type="button"
            role="menuitem"
            title={instance === undefined ? "Clone the selected object" : "Clone the selected instance"}
            aria-keyshortcuts={shortcutAria("CloneSelected")}
            disabled={slicing || object < 0}
            onClick={() => {
              onClose();
              onClone(object, instance);
            }}
          >
            Clone
          </button>
          {/* MenuFactory::append_menu_item_delete (GUI_Factories.cpp:584-595). */}
          <button
            type="button"
            role="menuitem"
            title="Delete the selected object"
            aria-keyshortcuts={shortcutAria("DeleteSelected")}
            disabled={slicing || object < 0}
            onClick={() => {
              onClose();
              void (instance === undefined ? deleteObject(object) : deleteInstance(object, instance));
            }}
          >
            Delete
          </button>
          {INSTANCE_ITEMS.map(({ label, shortcut, tooltip, more }) => (
            <button
              key={label}
              type="button"
              role="menuitem"
              title={tooltip}
              aria-keyshortcuts={shortcut ? shortcutAria(shortcut) : undefined}
              disabled={slicing || !(more ? edits.add : edits.remove)}
              onClick={() => {
                onClose();
                void changeInstances(object, more);
              }}
            >
              {label}
            </button>
          ))}
          {/* GUI_Factories.cpp:2316-2318, enabled by can_increase_instances. */}
          <button
            type="button"
            role="menuitem"
            title="Change the number of instances of the selected object"
            disabled={slicing || !edits.add}
            onClick={() => {
              onClose();
              onCopies();
            }}
          >
            Set number of instances...
          </button>
          <ObjectMenuFillBed
            object={object}
            instance={instance ?? 0}
            disabled={busy || object < 0 || !edits.add || sceneObjects?.[object]?.isCut === true}
            onClose={onClose}
          />
          <ObjectMenuSeparateInstances
            object={object}
            objectId={objectId}
            targets={targets}
            disabled={slicing || busy}
            onClose={onClose}
          />
          <div className="context-menu-label" role="presentation">
            Mirror:
          </div>
          {MIRROR.map(({ label, tooltip }, axis) => (
            <button
              key={label}
              type="button"
              role="menuitem"
              title={tooltip}
              disabled={slicing || object < 0}
              onClick={() => {
                onClose();
                void mirrorInstance({ object, instance: 0 }, axis as 0 | 1 | 2);
              }}
            >
              {label}
            </button>
          ))}
          {/* MenuFactory::append_menu_item_center (GUI_Factories.cpp:2401-2420). */}
          <button
            type="button"
            role="menuitem"
            title="Center the selected object on its plate"
            disabled={slicing || object < 0}
            onClick={() => {
              onClose();
              void centerObject(object);
            }}
          >
            Center
          </button>
          {/* MenuFactory::append_menu_item_drop (GUI_Factories.cpp:2478-2496). */}
          <DropItem disabled={dropDisabled} onDrop={drop.onDropSelection} />
          <ObjectMenuHeightRange objectId={objectId} disabled={slicing || object < 0} onClose={onClose} />
          {/* MenuFactory::append_menu_item_scale_selection_to_fit_print_volume (GUI_Factories.cpp:1189-1193, :1732). */}
          <button
            type="button"
            role="menuitem"
            title="Scale an object to fit the build volume"
            disabled={slicing || object < 0}
            onClick={() => {
              onClose();
              void scaleToFit({ object, instance: instance ?? 0 });
            }}
          >
            Scale to build volume
          </button>
          {/* MenuFactory::append_menu_item_printable (GUI_Factories.cpp:998-1025). */}
          <button
            type="button"
            role="menuitemcheckbox"
            aria-checked={sceneObjects?.[object]?.instances[instance ?? 0]?.printable ?? false}
            aria-keyshortcuts={shortcutAria("TogglePrintable")}
            title="Toggle printable for the selected object"
            disabled={slicing || object < 0 || !sceneObjects?.[object]?.instances[instance ?? 0]}
            onClick={() => {
              onClose();
              void togglePrintable({ object, instance });
            }}
          >
            Printable
          </button>
          {/* MenuFactory::append_menu_item_auto_drop (GUI_Factories.cpp:1027-1042). */}
          <button
            type="button"
            role="menuitemcheckbox"
            aria-checked={sceneObjects?.[object]?.instances[0]?.auto_drop ?? true}
            aria-keyshortcuts={shortcutAria("ToggleAutoDrop")}
            title="Automatically drops the selected object to the build plate"
            disabled={slicing || object < 0 || !sceneObjects?.[object]?.instances[0]}
            onClick={() => {
              onClose();
              void toggleAutoDrop([object]);
            }}
          >
            Auto Drop
          </button>
          <ObjectMenuProcessSettings selection={targets} disabled={busy} onClose={onClose} />
          <ObjectMenuParameterTable {...{ objectId, volume, disabled: slicing || targets.length !== 1, onClose }} />
        </>
      )}
      {drop.allVolumes && (
        <VolumeDropItems
          slicing={slicing}
          canDrop={drop.dropEnabled}
          onClose={onClose}
          parts={drop.volumeParts}
          objects={targets.length > 1 ? drop.volumeObjects : []}
          autoDrop={drop.volumeAutoDrop}
        />
      )}
      {volume === undefined && targets.length > 1 && multiObjects.length <= 1 && (
        <ObjectMenuProcessSettings selection={targets} disabled={busy} onClose={onClose} />
      )}
      {parts && multiObjects.length <= 1 && (
        <ObjectMenuAlignDistribute parts={parts} slicing={busy} onClose={onClose} />
      )}
      {singleTarget && (
        <>
          <ObjectMenuSplit target={singleTarget} disabled={busy} onClose={onClose} />
          <SimplifyMenuItem objectId={objectId} volume={volume} disabled={busy} onClose={onClose} />
          <SmoothMeshMenuItem objectId={objectId} volume={volume} disabled={busy} onClose={onClose} />
        </>
      )}
      <FixModelMenuItem
        objectId={objectId}
        volume={volume}
        multiObjects={multiObjects}
        disabled={busy}
        onClose={onClose}
      />
      {volume === undefined && targets.length > 1 && assembleAvailability(scene ?? null, targets) && (
        <button
          type="button"
          role="menuitem"
          title="Assemble the selected objects into an object with multiple parts"
          disabled={slicing}
          onClick={() => {
            onClose();
            void assembleSelection();
          }}
        >
          Assemble
        </button>
      )}
      {multiObjects.length > 1 && (
        <>
          {/* MenuFactory::append_menu_item_center in multi_selection_menu (GUI_Factories.cpp:2224). */}
          <button
            type="button"
            role="menuitem"
            title="Center the selected objects on their plate"
            disabled={slicing}
            onClick={() => {
              onClose();
              void centerObjects(multiObjects);
            }}
          >
            Center
          </button>
          {/* MenuFactory::append_menu_item_drop in multi_selection_menu (GUI_Factories.cpp:2225). */}
          <DropItem disabled={dropDisabled} onDrop={drop.onDropSelection} />
          {/* MenuFactory::append_menu_item_set_printable (GUI_Factories.cpp:2640-2665):
              the value is the negation of all-printable over the selection. */}
          <button
            type="button"
            role="menuitemcheckbox"
            aria-checked={multiObjects.every((index) => sceneObjects?.[index]?.instances[0]?.printable === true)}
            title="Toggle printable for the selected objects"
            disabled={slicing}
            onClick={() => {
              onClose();
              void setPrintable(
                multiObjects,
                !multiObjects.every((index) => sceneObjects?.[index]?.instances[0]?.printable === true),
              );
            }}
          >
            Printable
          </button>
          {/* MenuFactory::append_menu_item_set_auto_drop (GUI_Factories.cpp:2670-2691):
              the value is the negation of get_auto_drop over the selection. */}
          <button
            type="button"
            role="menuitemcheckbox"
            aria-checked={multiObjects.every((index) => sceneObjects?.[index]?.instances[0]?.auto_drop !== false)}
            title="Automatically drops the selected objects to the build plate"
            disabled={slicing}
            onClick={() => {
              onClose();
              void setAutoDrop(
                multiObjects,
                !multiObjects.every((index) => sceneObjects?.[index]?.instances[0]?.auto_drop !== false),
              );
            }}
          >
            Auto Drop
          </button>
          <ObjectMenuProcessSettings selection={targets} disabled={busy} onClose={onClose} />
          <ObjectMenuAlignDistribute
            objects={multiObjects}
            instanceCount={multiInstanceCount}
            autoDrop={multiAutoDrop}
            slicing={slicing}
            onClose={onClose}
          />
          <button
            type="button"
            role="menuitem"
            title="Delete the selected objects"
            disabled={slicing}
            onClick={() => {
              onClose();
              void deleteSelection("canvas");
            }}
          >
            Delete
          </button>
        </>
      )}
      {replaceTarget && (
        <ObjectMenuMore object={replaceTarget.object} volume={replaceTarget.volume} disabled={busy} onClose={onClose} />
      )}
      {volume === undefined &&
        targets.length > 1 &&
        targets.every((item) => item.object === objectId && item.volume === undefined) && (
          <ObjectMenuSeparateInstances
            object={object}
            objectId={objectId}
            targets={targets}
            disabled={slicing || busy}
            onClose={onClose}
          />
        )}
      {volume === undefined && (
        <ObjectMenuStlExport targets={targets} busy={busy} onClose={onClose} multiple={targets.length > 1} />
      )}
    </div>
  );
}
