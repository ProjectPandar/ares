import {
  alignBack,
  alignBottom,
  alignCenterX,
  alignCenterY,
  alignCenterZ,
  alignFront,
  alignLeft,
  alignRight,
  alignTop,
  distributeX,
  distributeY,
  distributeZ,
} from "../state/plates";
import { alignParts, distributeParts } from "../state/partsOps";
import type { PartsSelection } from "../state/partsSelection";

type AlignType = "front" | "back" | "left" | "right" | "centerX" | "centerY" | "bottom" | "centerZ" | "top";

const DISTRIBUTE: { label: string; type: "x" | "y" | "z"; title: string }[] = [
  { label: "Distribute left-right", type: "x", title: "Distribute the selected objects left-right" },
  { label: "Distribute front-back", type: "y", title: "Distribute the selected objects front-back" },
  { label: "Distribute top-bottom", type: "z", title: "Distribute the selected objects top-bottom" },
];

const ALIGN: { label: string; type: AlignType; title: string; z?: boolean }[] = [
  { label: "Align left", type: "left", title: "Align the selected objects to the left" },
  { label: "Align left-right center", type: "centerX", title: "Align the selected objects to the left-right center" },
  { label: "Align right", type: "right", title: "Align the selected objects to the right" },
  { label: "Align front", type: "front", title: "Align the selected objects to the front" },
  { label: "Align front-back center", type: "centerY", title: "Align the selected objects to the front-back center" },
  { label: "Align back", type: "back", title: "Align the selected objects to the back" },
  { label: "Align bottom", type: "bottom", title: "Align the selected objects to the bottom", z: true },
  {
    label: "Align top-bottom center",
    type: "centerZ",
    title: "Align the selected objects to the top-bottom center",
    z: true,
  },
  { label: "Align top", type: "top", title: "Align the selected objects to the top", z: true },
];

const OBJECT_ALIGN: Record<AlignType, (objects: readonly number[]) => Promise<void>> = {
  left: alignLeft,
  centerX: alignCenterX,
  right: alignRight,
  front: alignFront,
  centerY: alignCenterY,
  back: alignBack,
  bottom: alignBottom,
  centerZ: alignCenterZ,
  top: alignTop,
};

const OBJECT_DISTRIBUTE: Record<"x" | "y" | "z", (objects: readonly number[]) => Promise<void>> = {
  x: distributeX,
  y: distributeY,
  z: distributeZ,
};

type Props = {
  slicing: boolean;
  onClose: () => void;
} & ({ objects: readonly number[]; instanceCount: number; autoDrop: boolean } | { parts: PartsSelection });

/**
 * The Align/Distribute items (`MenuFactory::append_menu_item_align_distribute`,
 * `GUI_Factories.cpp:2420-2476`): for whole objects/instances, enabled per `can_align` /
 * `can_distribute` (`GLGizmoAlignment.cpp:533-542`) and the Z Auto-Drop gate (`:749-750`);
 * for selected parts, the parts count (`:725-736`) with no Auto-Drop gate.
 */
export function ObjectMenuAlignDistribute(props: Props) {
  const { slicing, onClose } = props;
  const parts = "parts" in props ? props.parts : null;
  const object = "objects" in props ? props : null;
  const disabled = slicing || (parts?.disabled ?? false);
  const count = parts ? parts.count : (object?.instanceCount ?? 0);
  const alignEnabled = parts ? count >= 2 : true;
  const distributeEnabled = count >= 3;
  const zAllowed = parts ? true : !(object?.autoDrop ?? false);
  return (
    <>
      {DISTRIBUTE.map(({ label, type, title }) => (
        <button
          key={label}
          type="button"
          role="menuitem"
          title={parts ? title.replace("objects", "parts") : title}
          disabled={disabled || !distributeEnabled || (type === "z" && !zAllowed)}
          onClick={() => {
            onClose();
            if (parts) void distributeParts(parts.object, parts.instance, parts.volumes, parts.mode, type, "world");
            else if (object) void OBJECT_DISTRIBUTE[type](object.objects);
          }}
        >
          {label}
        </button>
      ))}
      {ALIGN.map(({ label, type, title, z }) => (
        <button
          key={label}
          type="button"
          role="menuitem"
          title={parts ? title.replace("objects", "parts") : title}
          disabled={disabled || !alignEnabled || (!!z && !zAllowed)}
          onClick={() => {
            onClose();
            if (parts)
              void alignParts(parts.object, parts.instance, parts.volumes, parts.mode, type, "selection", "world");
            else if (object) void OBJECT_ALIGN[type](object.objects);
          }}
        >
          {label}
        </button>
      ))}
    </>
  );
}
