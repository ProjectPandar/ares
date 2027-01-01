import { arrange } from "../state/arrange";
import { replaceAll3dFiles } from "../state/replace3d";
import { autoOrient, deletePlate, deletePlateObjects, lockPlate, selectPlate } from "../state/plates";
import { selectAllPlates, selectCurrentPlateAll } from "../state/selection";
import { fixModel } from "../state/fixModel";
import { orderObjects } from "../state/menuCommands";
import { useApp } from "../state/store";
import { PopupMenu } from "../shell/PopupMenu";
import type { MenuRow } from "../shell/MenuRows";
import { addHandyModelRows } from "./AddHandyModelsMenu";
import { addModelsRow } from "./AddModelsItem";
import { addPrimitiveRows } from "./AddPrimitiveMenu";
import { chooseFiles, MODEL_FILE_ACCEPT } from "./filePicker";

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
  const hasObjects = useApp((state) => (state.scene?.objects.length ?? 0) > 0);
  const plateCount = useApp((state) => state.scene?.plates.length ?? 0);
  const plateName = useApp((state) => state.scene?.plates[plate]?.name ?? "");
  const locked = useApp((state) => state.scene?.plates[plate]?.locked === true);
  const currentPlateHasObjects = useApp((state) => (state.scene?.plates[plate]?.instances.length ?? 0) > 0);
  const slicing = useApp((state) => state.slice.status === "slicing");
  const rows: MenuRow[] = [
    { label: "Select All", run: selectCurrentPlateAll, disabled: !hasObjects },
    {
      label: "Select All Plates",
      run: selectAllPlates,
      disabled: !(hasObjects && plateCount > 1),
    },
    "-",
    { label: "Delete All", run: () => void deletePlateObjects(plate), disabled: !hasObjects },
    "-",
    { label: "Arrange", run: () => void arrange(plate), disabled: !currentPlateHasObjects },
    {
      label: "Auto Rotate",
      run: () => void autoOrient(true),
      disabled: !currentPlateHasObjects,
    },
    {
      label: "Order By",
      title: "Order objects by",
      disabled: !hasObjects,
      submenu: [
        ...ORDERS.map(([label, key]) => ({
          label,
          run: () => void orderObjects(key, false),
          disabled: !currentPlateHasObjects,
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
          disabled: !currentPlateHasObjects,
        },
        {
          label: "Fix All Plates",
          run: () => void fixModel({ kind: "all", allPlates: true }),
          disabled: !hasObjects,
        },
      ],
    },
    "-",
    { label: "Edit Plate Name", run: () => useApp.setState({ plateNameDialog: { plate, name: plateName } }) },
    { label: locked ? "Unlock" : "Lock", run: () => void lockPlate(plate, !locked) },
    "-",
    {
      label: "Delete Plate",
      title: "Remove the selected plate",
      run: () => void deletePlate(plate),
      disabled: !(plateCount > 1),
    },
    "-",
    { label: "Add Primitive", submenu: addPrimitiveRows(), disabled: slicing },
    { label: "Add Handy models", submenu: addHandyModelRows(), disabled: slicing },
    { ...addModelsRow(), disabled: slicing },
    "-",
    { label: "Reload All", title: "Reload all from disk", disabled: true },
    "-",
    {
      label: "Replace all with 3D files...",
      title: "Replace all selected parts with 3D files from folder",
      disabled: !hasObjects,
      run: () => {
        const scene = useApp.getState().scene;
        if (!scene) return;
        const plateEntry = scene.plates[plate];
        if (!plateEntry) return;
        const objectIndexes = [
          ...new Set(
            plateEntry.instances
              .map(([objectId]) => scene.objects.findIndex(({ id }) => id === objectId))
              .filter((index) => index >= 0),
          ),
        ];
        const parts = objectIndexes.flatMap((object) =>
          scene.objects[object]!.volumes.map((_, volume) => ({ object, volume })),
        );
        chooseFiles(MODEL_FILE_ACCEPT, true, (files) => void replaceAll3dFiles(parts, files));
      },
    },
  ];
  return <PopupMenu rows={rows} label="Plate menu" position={position} onClose={onClose} />;
}
