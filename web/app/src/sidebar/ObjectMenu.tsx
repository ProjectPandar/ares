import type { SceneObject } from "@ares-slicer/wasm";
import { useEffect, useRef } from "react";
import {
  alignBack,
  alignBottom,
  alignCenterX,
  alignCenterY,
  alignFront,
  alignLeft,
  alignRight,
  alignTop,
  centerObject,
  centerObjects,
  changeInstances,
  deleteInstance,
  deleteObject,
  distributeX,
  distributeY,
  dropObject,
  mirrorInstance,
  scaleToFit,
} from "../state/plates";
import { useApp } from "../state/store";
import { sameTarget } from "../state/filamentAssignment";
import { FilamentAssignment } from "./FilamentAssignment";

/** MenuFactory::append_menu_item_transform's mirror items (GUI_Factories.cpp:1353-1363). */
const MIRROR = [
  { label: "Along X Axis", tooltip: "Mirror along the X axis" },
  { label: "Along Y Axis", tooltip: "Mirror along the Y axis" },
  { label: "Along Z Axis", tooltip: "Mirror along the Z axis" },
] as const;

/**
 * `can_increase_instances` / `can_decrease_instances` (Plater.cpp:15097-15118): "Add instance" needs
 * every instance printable, "Remove instance" more than one instance.
 */
export function instanceEdits(object: SceneObject | undefined): { add: boolean; remove: boolean } {
  return {
    add: !!object && object.instances.every((instance) => instance.printable),
    remove: !!object && object.instances.length > 1,
  };
}

/** The instance items (GUI_Factories.cpp:2310-2315), with their shortcuts. */
const INSTANCE_ITEMS = [
  { label: "Add instance", shortcut: "+", tooltip: "Add one more instance of the selected object", more: true },
  { label: "Remove instance", shortcut: "-", tooltip: "Remove one instance of the selected object", more: false },
] as const;

/**
 * The object list's right-click menu, as far as ported: "Delete", the instance items, "Center", "Drop", the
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
}: {
  objectId: number;
  /** Opened on an instance item: "Delete" removes that instance. */
  instance?: number;
  volume?: number;
  position: [number, number];
  onClose: () => void;
  /** Opens the "Set number of instances" dialog. */
  onCopies: () => void;
}) {
  const menu = useRef<HTMLDivElement>(null);
  const selected = useApp((state) => state.filamentSelection);
  const target = { object: objectId, volume, instance };
  const targets = selected.some((item) => sameTarget(item, target)) ? selected : [target];
  const object = useApp((state) => state.scene?.objects.findIndex(({ id }) => id === objectId) ?? -1);
  const sceneObjects = useApp((state) => state.scene?.objects);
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
  const edits = instanceEdits(useApp((state) => state.scene?.objects.find(({ id }) => id === objectId)));
  const slicing = useApp((state) => state.slice.status === "slicing");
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
      style={{ left: position[0], top: position[1] }}
    >
      <FilamentAssignment targets={targets} onClose={onClose} />
      {volume === undefined && targets.length === 1 && (
        <>
          {/* MenuFactory::append_menu_item_delete (GUI_Factories.cpp:584-595). */}
          <button
            type="button"
            role="menuitem"
            title="Delete the selected object"
            aria-keyshortcuts="Delete Backspace"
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
              aria-keyshortcuts={shortcut}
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
          <button
            type="button"
            role="menuitem"
            title="Drop the selected object onto its plate"
            disabled={slicing || object < 0}
            onClick={() => {
              onClose();
              void dropObject(object);
            }}
          >
            Drop
          </button>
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
        </>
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
          {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2445). */}
          <button
            type="button"
            role="menuitem"
            title="Distribute the selected objects left-right"
            disabled={slicing || multiInstanceCount < 3}
            onClick={() => {
              onClose();
              void distributeX(multiObjects);
            }}
          >
            Distribute left-right
          </button>
          {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2446). */}
          <button
            type="button"
            role="menuitem"
            title="Distribute the selected objects front-back"
            disabled={slicing || multiInstanceCount < 3}
            onClick={() => {
              onClose();
              void distributeY(multiObjects);
            }}
          >
            Distribute front-back
          </button>
          {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2449). */}
          <button
            type="button"
            role="menuitem"
            title="Align the selected objects to the left"
            disabled={slicing}
            onClick={() => {
              onClose();
              void alignLeft(multiObjects);
            }}
          >
            Align left
          </button>
          {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2450). */}
          <button
            type="button"
            role="menuitem"
            title="Align the selected objects to the left-right center"
            disabled={slicing}
            onClick={() => {
              onClose();
              void alignCenterX(multiObjects);
            }}
          >
            Align left-right center
          </button>
          {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2451). */}
          <button
            type="button"
            role="menuitem"
            title="Align the selected objects to the right"
            disabled={slicing}
            onClick={() => {
              onClose();
              void alignRight(multiObjects);
            }}
          >
            Align right
          </button>
          {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2453). */}
          <button
            type="button"
            role="menuitem"
            title="Align the selected objects to the front"
            disabled={slicing}
            onClick={() => {
              onClose();
              void alignFront(multiObjects);
            }}
          >
            Align front
          </button>
          {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2454). */}
          <button
            type="button"
            role="menuitem"
            title="Align the selected objects to the front-back center"
            disabled={slicing}
            onClick={() => {
              onClose();
              void alignCenterY(multiObjects);
            }}
          >
            Align front-back center
          </button>
          {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2455). */}
          <button
            type="button"
            role="menuitem"
            title="Align the selected objects to the back"
            disabled={slicing}
            onClick={() => {
              onClose();
              void alignBack(multiObjects);
            }}
          >
            Align back
          </button>
          {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2457). */}
          <button
            type="button"
            role="menuitem"
            title="Align the selected objects to the bottom"
            disabled={slicing || multiAutoDrop}
            onClick={() => {
              onClose();
              void alignBottom(multiObjects);
            }}
          >
            Align bottom
          </button>
          {/* MenuFactory::append_menu_item_align_distribute in multi_selection_menu (GUI_Factories.cpp:2229, item :2459). */}
          <button
            type="button"
            role="menuitem"
            title="Align the selected objects to the top"
            disabled={slicing || multiAutoDrop}
            onClick={() => {
              onClose();
              void alignTop(multiObjects);
            }}
          >
            Align top
          </button>
        </>
      )}
    </div>
  );
}
