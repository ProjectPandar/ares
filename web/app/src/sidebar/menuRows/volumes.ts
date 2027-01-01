import type { PartVolumeType, PrimitiveShape } from "@ares-slicer/wasm";
import type { MenuRow } from "../../shell/MenuRows";
import {
  addPart,
  addPartFiles,
  PRIMITIVE_SHAPES,
  CHANGE_TYPES,
  PRECISE_SEAM_TYPES,
  setPartType,
} from "../../state/parts";
import { chooseFiles } from "../filePicker";
import { addEmbossVolumeFromMenu } from "../../state/embossText";
import { requestEmbossOpen } from "../../state/embossController";
import { addSvgVolume } from "../../state/svgText";
import { requestSvgOpen } from "../../state/svgController";
import { showToolError } from "../../state/toolError";
import { selectedObject, targetsOf, targetVolume, type MenuContext } from "./context";

export function addVolumeRows(
  objectId: number,
  instance: number,
  volumeType: PartVolumeType,
  disabled: boolean,
): MenuRow[] {
  return [
    {
      label: "Load...",
      title: "Load a part from a file",
      disabled,
      run: () =>
        chooseFiles(
          ".stl,.oltp,.obj,.amf,.drc",
          true,
          (files) => void addPartFiles(objectId, instance, volumeType, files),
        ),
    },
    "-",
    ...PRIMITIVE_SHAPES.map((shape: PrimitiveShape) => ({
      label: shape,
      title: shape,
      disabled,
      run: () => void addPart(objectId, instance, shape, volumeType),
    })),
    {
      label: "Text",
      title: "Add text",
      disabled,
      run: () =>
        void addEmbossVolumeFromMenu(objectId, volumeType as "ModelPart" | "NegativeVolume" | "ParameterModifier")
          .then((target) => target && requestEmbossOpen())
          .catch(showToolError),
    },
    {
      label: "SVG",
      title: "Add SVG",
      disabled,
      run: () =>
        chooseFiles(".svg", false, ([file]) => {
          if (file)
            void addSvgVolume(objectId, volumeType as "ModelPart" | "NegativeVolume" | "ParameterModifier", file)
              .then((target) => target && requestSvgOpen())
              .catch(showToolError);
        }),
    },
  ];
}

export function changeTypeRows(ctx: MenuContext): MenuRow[] {
  const targets = targetsOf(ctx);
  const volumes = targets.map((t) => targetVolume(selectedObject(ctx.scene, t.object), t.volume));
  const anyTextOrSvg = volumes.some((v) => v?.isText || v?.isSvg);
  return CHANGE_TYPES.map(({ label, type }) => {
    const blocked = anyTextOrSvg && type !== "ModelPart" && type !== "NegativeVolume" && type !== "ParameterModifier";
    const checked =
      type === "PreciseSeam"
        ? volumes.some((v) => v?.preciseSeam !== undefined && v?.preciseSeam !== null)
        : volumes.some((v) => !v?.preciseSeam && v?.type === type);
    return {
      label,
      title: label,
      checked,
      disabled: ctx.busy || blocked,
      run: () => void setPartType(targets, type),
    };
  });
}

export function preciseSeamRows(ctx: MenuContext): MenuRow[] {
  const volumes = targetsOf(ctx).map((t) => targetVolume(selectedObject(ctx.scene, t.object), t.volume));
  if (!volumes.length || !volumes.every((v) => v?.preciseSeam !== undefined && v?.preciseSeam !== null)) return [];
  return PRECISE_SEAM_TYPES.map(({ label, type, wire }) => ({
    label,
    title: label,
    checked: volumes.some((v) => v?.preciseSeam === wire),
    disabled: ctx.busy,
    run: () => void setPartType(targetsOf(ctx), type),
  }));
}
