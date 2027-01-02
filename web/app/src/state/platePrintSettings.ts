/**
 * The Plate Settings bed type and print sequence rows (`PartPlate.cpp:286-358`,
 * `Plater.cpp:23296-23334`): OK writes both on the plate, drops only that plate's result when
 * either REAL value changed, and updates the By Object notice.
 */
import { notifications } from "../notifications/center";
import { applyLayoutKeepingSlices } from "./plates";
import { sessionConfigApplied } from "./sessionConfig";
import { useApp } from "./store";

const BY_OBJECT_NOTICE = "Print By Object:\nWe suggest using auto-arrange to avoid collisions when printing.";

export async function applyPlatePrintSettings(
  plate: number,
  bedType: string | undefined,
  sequence: "by layer" | "by object" | undefined,
): Promise<boolean> {
  await sessionConfigApplied();
  const { plater, currentPlate } = useApp.getState();
  if (!plater) return false;
  const result = await plater.setPlatePrintSettings(plate, bedType, sequence);
  if (useApp.getState().plater !== plater) return false;
  applyLayoutKeepingSlices(result.layout, currentPlate);
  if (result.changed) {
    useApp.setState(({ plateSlices, slice, currentPlate: current }) => {
      const kept = { ...plateSlices };
      delete kept[plate];
      const idle = plate === current && slice.status !== "slicing";
      return { plateSlices: kept, ...(idle ? { slice: { status: "idle" as const } } : {}) };
    });
  }
  if (sequence === "by object") {
    notifications.publish({
      type: "seq-print-info",
      level: "print-info",
      text: BY_OBJECT_NOTICE,
      role: "status",
      testId: "seq-print-info-notice",
      durationMs: 864_000_000,
      closable: true,
    });
  } else if (sequence === "by layer") {
    notifications.closeType("seq-print-info");
  }
  return result.changed;
}
