/**
 * Plate spiral-vase settings and moved-object notices (`PartPlate.cpp:423-440,575-596,7273-7305`;
 * `ConfigManipulation.cpp:1449-1467`). The worker applies moved-object settings and returns notices;
 * enabling a plate asks Yes/No before the worker call, as `PlateSettingsDialog` does.
 */
import { applyLayout } from "./plates";
import { useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

/** `PartPlate::set_spiral_vase_mode` (`PartPlate.cpp:575-596`): `undefined` erases the plate key. */
export async function applyPlateSpiralMode(plate: number, value: boolean | undefined): Promise<boolean> {
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return false;
  takeSnapshot("Spiral vase mode");
  try {
    const layout = await plater.setPlateSpiralMode(plate, value);
    if (useApp.getState().plater !== plater) return false;
    if (!layout) {
      await discardSnapshot();
      return false;
    }
    applyLayout(layout, currentPlate);
    return true;
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}

export function dismissSpiralVasePrompt() {
  useApp.setState({ spiralVasePrompt: null });
}
