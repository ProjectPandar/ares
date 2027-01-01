import { useEffect, useRef } from "react";
import { arrange } from "../state/arrange";
import { autoOrient, deletePlate, deletePlateObjects, lockPlate, selectPlate } from "../state/plates";
import { selectAllPlates, selectCurrentPlateAll } from "../state/selection";
import { fixModel } from "../state/fixModel";
import { orderObjects } from "../state/menuCommands";
import { useApp } from "../state/store";
import { MenuRows, type MenuRow } from "../shell/MenuRows";
import { addHandyModelRows } from "./AddHandyModelsMenu";
import { addModelsRow } from "./AddModelsItem";
import { addPrimitiveRows } from "./AddPrimitiveMenu";

const ORDERS = [
  ["Name", "name"],
  ["Filament", "filament"],
  ["Height", "height"],
  ["Size", "size"],
] as const;

/** MenuFactory::create_plate_menu (`GUI_Factories.cpp:1974-2105`, `:2347-2353`). */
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
  const hasObjects = useApp((state) => (state.scene?.objects.length ?? 0) > 0);
  const plateCount = useApp((state) => state.scene?.plates.length ?? 0);
  const plateName = useApp((state) => state.scene?.plates[plate]?.name ?? "");
  const locked = useApp((state) => state.scene?.plates[plate]?.locked === true);
  const currentPlateHasObjects = useApp((state) => (state.scene?.plates[plate]?.instances.length ?? 0) > 0);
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
  const rows: MenuRow[] = [
    { label: "Select All", run: selectCurrentPlateAll, reason: hasObjects ? undefined : "No objects." },
    {
      label: "Select All Plates",
      run: selectAllPlates,
      reason: hasObjects && plateCount > 1 ? undefined : "One plate.",
    },
    "-",
    { label: "Delete All", run: () => void deletePlateObjects(plate), reason: hasObjects ? undefined : "No objects." },
    "-",
    { label: "Arrange", run: () => void arrange(plate), reason: currentPlateHasObjects ? undefined : "Empty plate." },
    {
      label: "Auto Rotate",
      run: () => void autoOrient(true),
      reason: currentPlateHasObjects ? undefined : "Empty plate.",
    },
    {
      label: "Order By",
      title: "Order objects by",
      reason: hasObjects ? undefined : "No objects.",
      submenu: [
        ...ORDERS.map(([label, key]) => ({
          label,
          run: () => void orderObjects(key, false),
          reason: currentPlateHasObjects ? undefined : "Empty plate.",
        })),
        ...(plateCount > 1
          ? [
              {
                label: "All Plates",
                submenu: ORDERS.map(([label, key]) => ({ label, run: () => void orderObjects(key, true) })),
              },
            ]
          : []),
      ],
    },
    {
      label: "Modify",
      submenu: [
        {
          label: "Fix All",
          run: () => void selectPlate(plate).then(() => fixModel({ kind: "all", allPlates: false })),
          reason: currentPlateHasObjects ? undefined : "Empty plate.",
        },
        {
          label: "Fix All Plates",
          run: () => void fixModel({ kind: "all", allPlates: true }),
          reason: hasObjects ? undefined : "No objects.",
        },
      ],
    },
    "-",
    { label: "Edit Plate Name", run: () => useApp.setState({ plateNameDialog: { plate, name: plateName } }) },
    { label: locked ? "Unlock" : "Lock", run: () => void lockPlate(plate, !locked) },
    "-",
    { label: "Delete Plate", run: () => void deletePlate(plate), reason: plateCount > 1 ? undefined : "One plate." },
    "-",
    { label: "Add Primitive", submenu: addPrimitiveRows(), reason: slicing ? "Slicing." : undefined },
    { label: "Add Handy models", submenu: addHandyModelRows(), reason: slicing ? "Slicing." : undefined },
    { ...addModelsRow(), reason: slicing ? "Slicing." : undefined },
  ];
  return (
    <div ref={menu}>
      <MenuRows
        rows={rows}
        label="Plate menu"
        onClose={onClose}
        style={{ left: position[0], top: position[1], zIndex: 60 }}
      />
    </div>
  );
}
