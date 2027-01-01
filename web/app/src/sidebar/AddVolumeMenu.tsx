import type { PartVolumeType, PrimitiveShape } from "@ares-slicer/wasm";
import { useRef, useState } from "react";
import { addPart, addPartFiles, PRIMITIVE_SHAPES } from "../state/parts";
import { requestEmbossOpen } from "../state/embossController";
import { addEmbossVolumeFromMenu } from "../state/embossText";
import { addSvgVolume } from "../state/svgText";
import { requestSvgOpen } from "../state/svgController";
import { showToolError } from "../state/toolError";
import type { SvgVolumeType } from "@ares-slicer/wasm";

/** One Object menu "Add ..." submenu (`GUI_Factories.cpp:790-828`, `append_submenu_add_generic`). */
export function AddVolumeMenu({
  label,
  volumeType,
  objectId,
  instance,
  disabled,
  onClose,
}: {
  label: string;
  volumeType: PartVolumeType;
  objectId: number;
  instance: number;
  disabled: boolean;
  onClose: () => void;
}) {
  const [submenu, setSubmenu] = useState<{ left: number; top: number } | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const fileInput = useRef<HTMLInputElement>(null);
  const svgInput = useRef<HTMLInputElement>(null);
  const open = () => {
    const rect = button.current!.getBoundingClientRect();
    setSubmenu({ left: rect.right, top: rect.top });
  };
  return (
    <div className="file-submenu" role="none">
      <button
        ref={button}
        type="button"
        role="menuitem"
        aria-haspopup="menu"
        aria-expanded={submenu !== null}
        disabled={disabled}
        title={label}
        onClick={(event) => (event.detail === 0 || submenu === null ? open() : undefined)}
        onPointerEnter={(event) => {
          if (event.pointerType === "mouse") open();
        }}
      >
        <span className="menu-label">{label}</span>
        <span className="menu-arrow" aria-hidden>
          ›
        </span>
      </button>
      {submenu && (
        <div
          className="context-menu"
          role="menu"
          aria-label={label}
          data-submenu="true"
          style={{ position: "fixed", left: submenu.left, top: submenu.top, zIndex: 60 }}
        >
          <button type="button" role="menuitem" disabled={disabled} onClick={() => fileInput.current?.click()}>
            Load...
          </button>
          {(volumeType === "ModelPart" || volumeType === "NegativeVolume" || volumeType === "ParameterModifier") && (
            <button
              type="button"
              role="menuitem"
              disabled={disabled}
              onClick={() => {
                setSubmenu(null);
                onClose();
                void addEmbossVolumeFromMenu(objectId, volumeType)
                  .then((target) => {
                    if (target) requestEmbossOpen();
                  })
                  .catch(showToolError);
              }}
            >
              Text
            </button>
          )}
          {(volumeType === "ModelPart" || volumeType === "NegativeVolume" || volumeType === "ParameterModifier") && (
            <button
              type="button"
              role="menuitem"
              disabled={disabled}
              onClick={() => {
                setSubmenu(null);
                svgInput.current?.click();
              }}
            >
              SVG
            </button>
          )}
          {PRIMITIVE_SHAPES.map((shape: PrimitiveShape) => (
            <button
              key={shape}
              type="button"
              role="menuitem"
              disabled={disabled}
              onClick={() => {
                setSubmenu(null);
                onClose();
                void addPart(objectId, instance, shape, volumeType);
              }}
            >
              {shape}
            </button>
          ))}
        </div>
      )}
      <input
        ref={svgInput}
        type="file"
        accept=".svg"
        hidden
        onChange={(event) => {
          const file = event.target.files?.[0];
          event.target.value = "";
          if (!file) return;
          onClose();
          void addSvgVolume(objectId, volumeType as SvgVolumeType, file)
            .then((target) => {
              if (target) requestSvgOpen();
            })
            .catch(showToolError);
        }}
      />
      <input
        ref={fileInput}
        type="file"
        accept=".stl,.oltp,.obj,.amf,.drc"
        multiple
        hidden
        onChange={(event) => {
          const files = [...(event.target.files ?? [])];
          event.target.value = "";
          if (!files.length) return;
          setSubmenu(null);
          onClose();
          void addPartFiles(objectId, instance, volumeType, files);
        }}
      />
    </div>
  );
}
