import type { PartVolumeType, SceneObject } from "@ares-slicer/wasm";
import { type MouseEvent, useState } from "react";
import type { FilamentSelection } from "../state/filamentAssignment";
import { ADD_VOLUME_TYPES, CHANGE_TYPES, setPartType } from "../state/parts";
import { useApp } from "../state/store";
import { AddVolumeMenu } from "./AddVolumeMenu";
import { ObjectMenuPreciseSeam } from "./ObjectMenuPreciseSeam";

/** One volume's display kind: base type plus an optional Precise Seam subtype. */
function volumeKind(volume: SceneObject["volumes"][number]) {
  return volume.preciseSeam ? "PreciseSeam" : volume.type;
}

/**
 * The object menu's Add Part / Negative Part / Modifier / Support Blocker / Support Enforcer
 * submenus (`GUI_Factories.cpp:790-828`) and the part menu's Change Type submenu
 * (`:901-980`).
 */
export function ObjectMenuVolumes({
  targets,
  volume,
  objectId,
  disabled,
  onClose,
}: {
  targets: readonly FilamentSelection[];
  volume: number | undefined;
  objectId: number;
  disabled: boolean;
  onClose: () => void;
}) {
  const scene = useApp((state) => state.scene);
  const [open, setOpen] = useState(false);
  const [position, setPosition] = useState<{ left: number; top: number } | null>(null);
  const sceneObject = scene?.objects.find(({ id }) => id === objectId);
  const selectedVolumes =
    scene && targets.length
      ? targets.flatMap((target) => {
          const object = scene.objects.find(({ id }) => id === target.object);
          const found = object?.volumes.find(({ id }) => id === target.volume);
          return found ? [found] : [];
        })
      : [];
  const anyTextOrSvg = selectedVolumes.some((item) => item.isText || item.isSvg);
  if (volume === undefined) {
    if (targets.length !== 1 || !sceneObject) return null;
    const instance = targets[0].instance ?? 0;
    return (
      <>
        {ADD_VOLUME_TYPES.map(({ label, type }) => (
          <AddVolumeMenu
            key={type}
            label={label}
            volumeType={type as PartVolumeType}
            objectId={objectId}
            instance={instance}
            disabled={disabled}
            onClose={onClose}
          />
        ))}
      </>
    );
  }
  if (!selectedVolumes.length) return null;
  const openSubmenu = (event: MouseEvent<HTMLButtonElement>) => {
    const rect = event.currentTarget.getBoundingClientRect();
    setPosition({ left: rect.right, top: rect.top });
    setOpen(true);
  };
  return (
    <div className="file-submenu" role="none">
      <button
        type="button"
        role="menuitem"
        aria-haspopup="menu"
        aria-expanded={open}
        disabled={disabled}
        title="Change part type"
        onClick={(event) => (event.detail === 0 || position === null ? openSubmenu(event) : setOpen(true))}
        onPointerEnter={(event) => {
          if (event.pointerType === "mouse") openSubmenu(event);
        }}
      >
        <span className="menu-label">Change Type</span>
        <span className="menu-arrow" aria-hidden>
          ›
        </span>
      </button>
      {open && position && (
        <div
          className="context-menu"
          role="menu"
          aria-label="Change Type"
          data-submenu="true"
          style={{ position: "fixed", left: position.left, top: position.top, zIndex: 60 }}
        >
          {CHANGE_TYPES.map(({ label, type }) => {
            const blocked =
              anyTextOrSvg && type !== "ModelPart" && type !== "NegativeVolume" && type !== "ParameterModifier";
            const checked =
              type === "PreciseSeam"
                ? selectedVolumes.some((item) => item.preciseSeam !== undefined && item.preciseSeam !== null)
                : selectedVolumes.some((item) => !item.preciseSeam && volumeKind(item) === type);
            return (
              <button
                key={type}
                type="button"
                role="menuitemcheckbox"
                aria-checked={checked}
                disabled={disabled || blocked}
                onClick={() => {
                  setOpen(false);
                  onClose();
                  void setPartType(targets, type);
                }}
              >
                {label}
              </button>
            );
          })}
        </div>
      )}
      <ObjectMenuPreciseSeam targets={targets} volumes={selectedVolumes} disabled={disabled} onClose={onClose} />
    </div>
  );
}
