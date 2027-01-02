import { smoothMesh } from "../state/smoothMesh";
import { useApp } from "../state/store";

/** `MenuFactory::append_menu_item_smooth_mesh` (`GUI_Factories.cpp:2410-2416`). */
export function SmoothMeshMenuItem({
  objectId,
  volume,
  disabled,
  onClose,
}: {
  objectId: number;
  volume?: number;
  disabled: boolean;
  onClose: () => void;
}) {
  const scene = useApp((state) => state.scene);
  const object = scene?.objects.find(({ id }) => id === objectId);
  if (!object) return null;
  const targetExists = volume === undefined || object.volumes.some(({ id }) => id === volume);
  return (
    <button
      type="button"
      role="menuitem"
      disabled={disabled || !targetExists || object.openEdges > 0}
      onClick={() => {
        onClose();
        void smoothMesh(objectId, volume);
      }}
    >
      Subdivision mesh (Lost color)
    </button>
  );
}
