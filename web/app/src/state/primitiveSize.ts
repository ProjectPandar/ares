import type { PrimitiveShape, PrimitiveSizeField } from "@ares-slicer/wasm";
import { storedConfig, saveConfig } from "./persistence";
import { applyRefreshed } from "./platerOps";
import { useApp } from "./store";
import { discardSnapshot, structuralEdit, takeSnapshot } from "./undoRedo";

/** The primitive shapes in `MenuFactory::append_submenu_add_generic` order (`GUI_Factories.cpp:619-637`). */
export const PRIMITIVE_SHAPES: readonly PrimitiveShape[] = ["Cube", "Cylinder", "Sphere", "Cone", "Disc", "Torus"];

export interface PrimitiveSizeAnswer {
  values: number[];
  saveDefault: boolean;
  dontShowAgain: boolean;
}

export interface PrimitivePrompt {
  shape: PrimitiveShape;
  fields: PrimitiveSizeField[];
  resolve: (result: PrimitiveSizeAnswer | null) => void;
}

/** `parse_input` (`PrimitiveSizeDialog.cpp:32-39`): either decimal separator, a finite number. */
export function parsePrimitiveInput(text: string): { ok: true; value: number } | { ok: false; message: string } {
  const normalized = text.trim().replace(",", ".");
  const value = normalized === "" ? Number.NaN : Number(normalized);
  if (!Number.isFinite(value) || !/^[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?$/.test(normalized))
    return { ok: false, message: "Invalid numeric input." };
  if (value <= 0) return { ok: false, message: "The size must be greater than zero" };
  return { ok: true, value };
}

/** `apply_saved_primitive_size` (`GUI_ObjectList.cpp:2566-2582`). */
export function applySavedPrimitiveSize(fields: readonly PrimitiveSizeField[], saved: string | undefined) {
  const tokens = (saved ?? "").trim().split(/\s+/).filter(Boolean);
  if (tokens.length !== fields.length) return fields.map((field) => ({ ...field }));
  const values: number[] = [];
  for (const token of tokens) {
    const parsed = parsePrimitiveInput(token);
    if (!parsed.ok) return fields.map((field) => ({ ...field }));
    values.push(parsed.value);
  }
  return fields.map((field, index) => ({ ...field, value: values[index] }));
}

export function formatSavedSize(values: readonly number[]) {
  return values.map((value) => String(value)).join(" ");
}

/** `double_to_string(value, 2)` (`Field.cpp:100-127`): fixed 2 decimals, trailing zeroes removed. */
export function formatPrimitiveSize(value: number) {
  const text = value.toFixed(2);
  if (/[eE]/.test(text)) return text;
  const trimmed = text.replace(/\.?0+$/, "");
  return trimmed === "-0" || trimmed === "" ? "0" : trimmed;
}

export function askPrimitiveSize(
  shape: PrimitiveShape,
  fields: PrimitiveSizeField[],
): Promise<PrimitiveSizeAnswer | null> {
  return new Promise((resolve) => {
    useApp.setState({
      primitiveSizePrompt: {
        shape,
        fields,
        resolve: (result) => {
          useApp.setState({ primitiveSizePrompt: null });
          resolve(result);
        },
      },
    });
  });
}

/**
 * The "Add Primitive" action (`ObjectList::load_shape_object`,
 * `GUI_ObjectList.cpp:2755-2787`): only with no selected object, optional size
 * dialog from `PrimitiveSizeDialog`, the core add and a full scene refresh.
 */
export async function addPrimitive(shape: PrimitiveShape) {
  const { plater, scene, currentPlate, selectedObject, filamentSelection } = useApp.getState();
  if (!plater || !scene) return;
  const selectedObjects = new Set(filamentSelection.map(({ object }) => object)).size;
  const selectionActive = selectedObjects === 1 || (filamentSelection.length === 0 && selectedObject !== null);
  if (selectionActive) return;
  let fields: PrimitiveSizeField[];
  try {
    fields = await plater.primitiveSizeFields(shape);
  } catch (error) {
    useApp.setState({ primitiveMessage: error instanceof Error ? error.message : String(error) });
    return;
  }
  if (useApp.getState().plater !== plater) return;
  const offered = applySavedPrimitiveSize(fields, storedConfig.primitiveSize?.[shape]);
  let values = offered.map((field) => field.value);
  if (storedConfig.enablePrimitiveSizeDialog !== false) {
    const result = await askPrimitiveSize(shape, offered);
    if (!result || useApp.getState().plater !== plater) return;
    values = result.values;
    if (result.dontShowAgain) saveConfig({ enablePrimitiveSizeDialog: false });
    if (result.saveDefault)
      saveConfig({ primitiveSize: { ...(storedConfig.primitiveSize ?? {}), [shape]: formatSavedSize(values) } });
  }
  try {
    await plater.checkPrimitiveSize(shape, values);
  } catch (error) {
    if (useApp.getState().plater === plater)
      useApp.setState({ primitiveMessage: error instanceof Error ? error.message : String(error) });
    return;
  }
  const previous = new Set(scene.objects.map(({ id }) => id));
  takeSnapshot("Add Primitive");
  try {
    const edit = await structuralEdit(plater.addPrimitive(shape, values, selectionActive));
    if (useApp.getState().plater !== plater) return;
    const refreshed = applyRefreshed(plater, edit, currentPlate);
    if (!refreshed) return;
    const created = refreshed.objects.find(({ id }) => !previous.has(id));
    if (!created) {
      await discardSnapshot();
      return;
    }
    useApp.setState({
      selectedObject: created.id,
      selectedInstance: null,
      filamentSelection: [{ object: created.id }],
    });
  } catch (error) {
    await discardSnapshot();
    if (useApp.getState().plater === plater)
      useApp.setState({ primitiveMessage: error instanceof Error ? error.message : String(error) });
  }
}
