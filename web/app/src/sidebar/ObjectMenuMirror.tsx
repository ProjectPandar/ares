import { mirrorInstance } from "../state/plates";

/** MenuFactory::append_menu_item_transform's mirror items (GUI_Factories.cpp:1353-1363). */
const MIRROR = [
  { label: "Along X Axis", tooltip: "Mirror along the X axis" },
  { label: "Along Y Axis", tooltip: "Mirror along the Y axis" },
  { label: "Along Z Axis", tooltip: "Mirror along the Z axis" },
] as const;

/** Mirrors the first instance of the object at `object`. */
export function ObjectMenuMirror({
  object,
  disabled,
  onClose,
}: {
  object: number;
  disabled: boolean;
  onClose: () => void;
}) {
  return (
    <>
      <div className="context-menu-label" role="presentation">
        Mirror:
      </div>
      {MIRROR.map(({ label, tooltip }, axis) => (
        <button
          key={label}
          type="button"
          role="menuitem"
          title={tooltip}
          disabled={disabled}
          onClick={() => {
            onClose();
            void mirrorInstance({ object, instance: 0 }, axis as 0 | 1 | 2);
          }}
        >
          {label}
        </button>
      ))}
    </>
  );
}
