import { useEffect, useRef, useState } from "react";
import { arrange } from "../state/arrange";
import { autoOrient, deletePlate, deletePlateObjects, lockPlate, selectPlate } from "../state/plates";
import { selectAllPlates, selectCurrentPlateAll } from "../state/selection";
import { fixModel } from "../state/fixModel";
import { useApp } from "../state/store";
import { AddHandyModelsMenu } from "./AddHandyModelsMenu";
import { AddModelsItem } from "./AddModelsItem";
import { AddPrimitiveMenu } from "./AddPrimitiveMenu";
import { OrderByMenu } from "./OrderByMenu";

/** MenuFactory::create_plate_menu (`GUI_Factories.cpp:1974-2105`, order of `append_menu_item_*`, `:2347-2353`). */
export function PlateMenu({
  plate,
  position,
  onClose,
}: {
  plate: number;
  position: [number, number];
  onClose: () => void;
}) {
  const menu = useRef<HTMLDivElement>(null);
  // `!plate->get_objects().empty()`: PartPlate::get_objects is the model's objects (PartPlate.hpp:477).
  const hasObjects = useApp((state) => (state.scene?.objects.length ?? 0) > 0);
  const plateCount = useApp((state) => state.scene?.plates.length ?? 0);
  const plateName = useApp((state) => state.scene?.plates[plate]?.name ?? "");
  const locked = useApp((state) => state.scene?.plates[plate]?.locked === true);
  const currentPlateHasObjects = useApp((state) => (state.scene?.plates[plate]?.instances.length ?? 0) > 0);
  const plateHasObjects = currentPlateHasObjects;
  const slicing = useApp((state) => state.slice.status === "slicing");
  const busy = useApp(
    ({ slice, arranging, orienting, loadingFile }) =>
      slice.status === "slicing" || arranging || orienting || loadingFile,
  );
  const [modify, setModify] = useState<{ left: number; top: number } | null>(null);
  const modifyButton = useRef<HTMLButtonElement>(null);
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
      aria-label="Plate menu"
      style={{ left: position[0], top: position[1] }}
    >
      <button
        type="button"
        role="menuitem"
        title="Select all objects on the current plate"
        disabled={!hasObjects}
        onClick={() => {
          onClose();
          selectCurrentPlateAll();
        }}
      >
        Select All
      </button>
      <button
        type="button"
        role="menuitem"
        title="Select all objects on all plates"
        disabled={!hasObjects || plateCount <= 1}
        onClick={() => {
          onClose();
          selectAllPlates();
        }}
      >
        Select All Plates
      </button>
      <div role="separator" className="menu-separator" />
      <button
        type="button"
        role="menuitem"
        title="Delete all objects on the current plate"
        disabled={busy || !hasObjects}
        onClick={() => {
          onClose();
          void deletePlateObjects(plate);
        }}
      >
        Delete All
      </button>
      <div role="separator" className="menu-separator" />
      <button
        type="button"
        role="menuitem"
        title="Arrange current plate"
        disabled={busy || !currentPlateHasObjects}
        onClick={() => {
          onClose();
          void arrange(plate);
        }}
      >
        Arrange
      </button>
      <button
        type="button"
        role="menuitem"
        title="Auto rotate current plate"
        disabled={busy || !currentPlateHasObjects}
        onClick={() => {
          onClose();
          void autoOrient(true);
        }}
      >
        Auto Rotate
      </button>
      <OrderByMenu plate={plate} disabled={busy || !hasObjects} onClose={onClose} />
      <div className="file-submenu" role="none">
        <button
          ref={modifyButton}
          type="button"
          role="menuitem"
          aria-haspopup="menu"
          aria-expanded={modify !== null}
          title="Modify objects"
          disabled={busy || !hasObjects}
          onClick={() => {
            const rect = modifyButton.current!.getBoundingClientRect();
            setModify({ left: rect.right, top: rect.top });
          }}
        >
          <span className="menu-label">Modify</span>
          <span className="menu-arrow" aria-hidden>
            ›
          </span>
        </button>
        {modify && (
          <div
            className="context-menu"
            role="menu"
            aria-label="Modify"
            data-submenu="true"
            style={{ position: "fixed", left: modify.left, top: modify.top, zIndex: 60 }}
          >
            <button
              type="button"
              role="menuitem"
              title="Fix all models on the current plate"
              disabled={busy || !plateHasObjects}
              onClick={() => {
                setModify(null);
                onClose();
                void selectPlate(plate).then(() => fixModel({ kind: "all", allPlates: false }));
              }}
            >
              Fix All
            </button>
            <button
              type="button"
              role="menuitem"
              title="Fix all models on all plates"
              disabled={busy || !hasObjects}
              onClick={() => {
                setModify(null);
                onClose();
                void fixModel({ kind: "all", allPlates: true });
              }}
            >
              Fix All Plates
            </button>
          </div>
        )}
      </div>
      <div role="separator" className="menu-separator" />
      <button
        type="button"
        role="menuitem"
        title="Edit the plate name"
        onClick={() => {
          onClose();
          useApp.setState({ plateNameDialog: { plate, name: plateName } });
        }}
      >
        Edit Plate Name
      </button>
      <button
        type="button"
        role="menuitem"
        disabled={busy}
        onClick={() => {
          onClose();
          void lockPlate(plate, !locked);
        }}
      >
        {locked ? "Unlock" : "Lock"}
      </button>
      <div role="separator" className="menu-separator" />
      <button
        type="button"
        role="menuitem"
        title="Remove the selected plate"
        disabled={busy || plateCount <= 1}
        onClick={() => {
          onClose();
          void deletePlate(plate);
        }}
      >
        Delete Plate
      </button>
      <div role="separator" className="menu-separator" />
      <AddPrimitiveMenu disabled={slicing} onClose={onClose} />
      <AddHandyModelsMenu disabled={slicing} onClose={onClose} />
      <AddModelsItem disabled={slicing} onClose={onClose} />
      <div role="separator" className="menu-separator" />
      <button type="button" role="menuitem" title="Reload all from disk" disabled>
        Reload All
      </button>
      <div role="separator" className="menu-separator" />
      <button type="button" role="menuitem" title="Replace all selected parts with 3D files from folder" disabled>
        Replace all with 3D files...
      </button>
    </div>
  );
}
