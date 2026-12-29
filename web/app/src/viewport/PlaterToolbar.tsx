import { type ReactNode, type RefObject, useRef, useState } from "react";
import { OrcaIcon } from "../shell/icons";
import { ctrlLabel } from "../shell/keys";
import { addModels } from "../state/modelFiles";
import { addPlate, autoOrient, changeInstances, MAX_PLATES } from "../state/plates";
import { cutAvailability } from "../state/cutOps";
import { splitToObjects, splitToParts } from "../state/platerOps";
import { splitAvailability } from "../state/split";
import { useApp } from "../state/store";
import { useMenuDismiss } from "../shell/useMenuDismiss";
import { instanceEdits } from "../sidebar/ObjectMenu";
import { AddPrimitiveMenu } from "../sidebar/AddPrimitiveMenu";
import { filamentNames } from "../sidebar/options";
import { ArrangeButton, ArrangePopup } from "./ArrangeMenu";
import { ColorPaintingPanel } from "./ColorPaintingPanel";
import { CutPanel } from "./CutPanel";
import { type LayerHeightControls, LayerHeightPopup } from "./LayerHeightPopup";
import type { GizmoMode } from "./gizmos";

/** `GLGizmosManager::init` (GLGizmosManager.cpp:243-260): the selectable gizmos' names, keys and icons. */
const GIZMOS: [name: string, key: string, icon: string][] = [
  ["Move", "M", "toolbar_move"],
  ["Rotate", "R", "toolbar_rotate"],
  ["Scale", "S", "toolbar_scale"],
  ["Lay on Face", "F", "toolbar_flatten"],
  ["Cut", "C", "toolbar_cut"],
  ["Mesh Boolean", "B", "toolbar_meshboolean"],
  ["Support Painting", "L", "toolbar_support"],
  ["Seam painting", "P", "toolbar_seam"],
  ["Paint-on fuzzy skin", "H", "toolbar_fuzzy_skin_paint"],
  ["Color Painting", "N", "mmu_segmentation"],
  ["Texture displacement", "D", "toolbar_texture_displacement"],
  ["Emboss", "T", "toolbar_text"],
  ["Measure", "U", "toolbar_measure"],
  ["Assemble", "Y", "toolbar_assembly"],
  ["Brim Ears", "E", "toolbar_brimears"],
];

/** The gizmos this app opens. */
const MODES: Record<string, GizmoMode> = {
  Move: "move",
  Rotate: "rotate",
  Scale: "scale",
  Cut: "cut",
  "Lay on Face": "flatten",
  "Color Painting": "mmuSegmentation",
};

function Item({
  name,
  title,
  icon,
  themePair,
  enabled,
  pressed,
  onClick,
}: {
  name: string;
  title: string;
  icon: string;
  themePair?: boolean;
  enabled: boolean;
  pressed?: boolean;
  onClick?: () => void;
}) {
  return (
    <button
      type="button"
      className="toolbar-item"
      aria-label={name}
      title={title}
      aria-pressed={pressed}
      disabled={!enabled}
      onClick={onClick}
    >
      <OrcaIcon name={icon} size={24} themePair={themePair} />
    </button>
  );
}

function Bar({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div className="toolbar-group" role="toolbar" aria-label={name}>
      {children}
    </div>
  );
}

/**
 * The Prepare canvas's overlay toolbars side by side at its top centre (`_render_overlay_toolbars`,
 * GLCanvas3D.cpp:10150-10165): the main toolbar (`_init_main_toolbar`, :7491-7664), the gizmo
 * toolbar (GLGizmosManager) and the assembly view toolbar (`_init_assemble_view_toolbar`,
 * :7730-7778). Items without a port show disabled with their tooltip.
 */
export function PlaterToolbar({
  gizmo,
  onGizmo,
  brushWidth,
  layerHeightControls,
}: {
  gizmo: GizmoMode | null;
  brushWidth: RefObject<number>;
  layerHeightControls: LayerHeightControls;
  onGizmo: (mode: GizmoMode | null) => void;
}) {
  const scene = useApp((state) => state.scene);
  const selected = useApp((state) => state.selectedObject);
  const selection = useApp((state) => state.filamentSelection);
  const slicing = useApp((state) => state.slice.status === "slicing");
  const splitReady = useApp(
    ({ plater, loadingFile, arranging, orienting, slice }) =>
      !!plater && !loadingFile && !arranging && !orienting && slice.status !== "slicing",
  );
  const canAutoOrient = useApp(
    ({ plater, scene: currentScene, loadingFile, arranging, orienting, slice }) =>
      !!plater &&
      !!currentScene?.objects.length &&
      !loadingFile &&
      !arranging &&
      !orienting &&
      slice.status !== "slicing",
  );
  const layerHeightBlocked = useApp(
    ({ plater, loadingFile, arranging, orienting }) => !plater || loadingFile || arranging || orienting,
  );
  const [popup, setPopup] = useState<"arrange" | "layerHeight" | null>(null);
  const [addMenu, setAddMenu] = useState(false);
  const addRoot = useRef<HTMLDivElement>(null);
  const addButton = useRef<HTMLButtonElement>(null);
  const input = useRef<HTMLInputElement>(null);
  useMenuDismiss(addMenu, addRoot, addButton, () => setAddMenu(false));
  const index = scene?.objects.findIndex(({ id }) => id === selected) ?? -1;
  const canEditLayerHeight = index >= 0 && !slicing && !layerHeightBlocked;
  const canFlatten = index >= 0 && scene!.objects[index].instances.length === 1;
  const selectedObject = index >= 0 ? scene!.objects[index] : undefined;
  const splitTargets =
    selection.length === 1 ? selection : selection.length === 0 && selected !== null ? [{ object: selected }] : [];
  const split = splitReady ? splitAvailability(scene ?? null, splitTargets) : null;
  const canSplitObjects = !!split?.toObjects;
  const canSplitParts = !!split?.toParts;
  const cut = splitReady ? cutAvailability(scene ?? null, selected, selection) : null;
  const canCut = cut !== null;
  const edits = instanceEdits(selectedObject);
  const plates = scene?.plates.length ?? 0;
  const gizmos =
    filamentNames(scene?.settings ?? null).length > 1 ? GIZMOS : GIZMOS.filter(([name]) => name !== "Color Painting");
  return (
    <>
      <div className="plater-toolbar" data-testid="plater-toolbar">
        <Bar name="Main toolbar">
          <div ref={addRoot} className="file-menu">
            <button
              ref={addButton}
              type="button"
              className="toolbar-item"
              aria-label="Add"
              aria-haspopup="menu"
              aria-expanded={addMenu}
              title={`Add [${ctrlLabel}I]`}
              disabled={slicing}
              onClick={() => setAddMenu(!addMenu)}
            >
              <OrcaIcon name="toolbar_open" size={24} themePair />
            </button>
            {addMenu && (
              <div className="context-menu" role="menu" aria-label="Add">
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setAddMenu(false);
                    input.current?.click();
                    addButton.current?.focus();
                  }}
                >
                  <span className="menu-label">Add Models</span>
                </button>
                <AddPrimitiveMenu disabled={slicing} onClose={() => setAddMenu(false)} />
              </div>
            )}
          </div>
          <input
            ref={input}
            type="file"
            accept=".3mf,.stl,.oltp,.obj,.amf,.drc,.step,.stp,.scad,.zip"
            multiple
            hidden
            onChange={(event) => {
              const files = [...(event.target.files ?? [])];
              event.target.value = "";
              addButton.current?.focus();
              void addModels(files);
            }}
          />
          <Item
            name="Add plate"
            title="Add plate"
            icon="toolbar_add_plate"
            themePair
            enabled={!slicing && plates < MAX_PLATES}
            onClick={() => void addPlate()}
          />
          <Item
            name="Auto orient"
            icon="toolbar_orient"
            themePair
            enabled={canAutoOrient}
            title={"Auto orient all/selected objects [Q]\nAuto orient all objects on current plate [Shift+Q]"}
            onClick={() => void autoOrient()}
          />
          <ArrangeButton open={popup === "arrange"} onToggle={(open) => setPopup(open ? "arrange" : null)} />
          <span className="toolbar-separator" />
          <Item
            name="Add instance"
            title="Add instance [+]"
            icon="instance_add"
            themePair
            enabled={!slicing && edits.add}
            onClick={() => void changeInstances(index, true)}
          />
          <Item
            name="Remove instance"
            title="Remove instance [-]"
            icon="instance_remove"
            themePair
            enabled={!slicing && edits.remove}
            onClick={() => void changeInstances(index, false)}
          />
          <Item
            name="Split to objects"
            title="Split to objects"
            icon="split_objects"
            themePair
            enabled={canSplitObjects}
            onClick={() => split && void splitToObjects(split.object)}
          />
          <Item
            name="Split to parts"
            title="Split to parts"
            icon="split_parts"
            themePair
            enabled={canSplitParts}
            onClick={() => split && void splitToParts(split.object, split.volumeIndex)}
          />
          <Item
            name="Variable layer height"
            title="Variable layer height"
            icon="toolbar_variable_layer_height"
            themePair
            enabled={canEditLayerHeight}
            pressed={canEditLayerHeight && popup === "layerHeight"}
            onClick={() => setPopup(popup === "layerHeight" ? null : "layerHeight")}
          />
        </Bar>
        <span className="toolbar-separator" />
        <Bar name="Gizmos">
          {gizmos.map(([name, key, file]) => {
            const mode = MODES[name];
            const transform = mode === "move" || mode === "rotate" || mode === "scale";
            // GLGizmoMove3D / Rotate3D / Scale3D::on_get_name without a selection.
            const title =
              transform && index < 0 ? `${name}:\nPlease select at least one object. [${key}]` : `${name} [${key}]`;
            // GLToolbar::render picks the `_dark` icons in the dark theme; Texture displacement has one.
            const themePair = file !== "toolbar_texture_displacement";
            return (
              <Item
                key={name}
                name={name}
                title={title}
                icon={file}
                themePair={themePair}
                enabled={!!mode && index >= 0 && (transform || (mode === "cut" ? canCut : canFlatten))}
                pressed={gizmo === mode && !!mode}
                onClick={() => onGizmo(gizmo === mode ? null : mode)}
              />
            );
          })}
        </Bar>
        <span className="toolbar-separator" />
        <Bar name="Assembly view">
          <Item name="Assembly View" title="Assembly View" icon="toolbar_assemble" themePair enabled={false} />
        </Bar>
      </div>
      {popup === "arrange" && <ArrangePopup onClose={() => setPopup(null)} />}
      {gizmo === "mmuSegmentation" && index >= 0 && (
        <ColorPaintingPanel key={scene!.objects[index].id} object={scene!.objects[index]} />
      )}
      {gizmo === "cut" && cut && (
        <CutPanel
          key={`${scene!.objects[cut.object].id}:${cut.instance}`}
          object={cut.object}
          instance={cut.instance}
          onClose={() => onGizmo(null)}
        />
      )}
      {popup === "layerHeight" && canEditLayerHeight && (
        <LayerHeightPopup onClose={() => setPopup(null)} brushWidth={brushWidth} controls={layerHeightControls} />
      )}
    </>
  );
}
