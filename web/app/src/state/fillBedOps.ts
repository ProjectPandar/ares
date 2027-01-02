import { applyLayout } from "./plates";
import { useApp } from "./store";
import { discardSnapshot, structuralEdit, takeSnapshot } from "./undoRedo";

function sameIdentity(identity: readonly number[], target: readonly number[]) {
  return identity.length === target.length && identity.every((value, index) => value === target[index]);
}

async function fillBed(kind: "copies" | "instances", object: number, instance: number) {
  const state = useApp.getState();
  const plater = state.plater;
  if (!plater) return;
  const target = state.scene?.objects[object]?.instances[instance]?.id;
  const settings = state.arrange?.settings ?? (await plater.arrangeSettings()).defaults;
  if (useApp.getState().plater !== plater) return;
  takeSnapshot("Arrange");
  try {
    const { layout, scene: refreshed } =
      kind === "copies"
        ? await structuralEdit(plater.fillBedWithCopies(object, instance, settings))
        : await structuralEdit(plater.fillBedWithInstances(object, instance, settings));
    if (useApp.getState().plater !== plater) return;
    const plate = target
      ? layout.plates.findIndex(({ instances }) => instances.some((identity) => sameIdentity(identity, target)))
      : -1;
    applyLayout(layout, plate >= 0 ? plate : state.currentPlate, refreshed.objects, refreshed);
  } catch (error) {
    if (useApp.getState().plater === plater) {
      await discardSnapshot();
      useApp.setState({ arrangeError: (error as Error).message });
    }
  }
}

/** `Plater::fill_bed_with_copies` (`Plater.cpp:19417-19424`). */
export async function fillBedWithCopies(object: number, instance: number) {
  await fillBed("copies", object, instance);
}

/** `Plater::fill_bed_with_instances` (`Plater.cpp:19426-19433`). */
export async function fillBedWithInstances(object: number, instance: number) {
  await fillBed("instances", object, instance);
}
