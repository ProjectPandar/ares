import type { PrimeTowerPreview, MeasureFeatureView, MeasureState, PlaterLayout } from "./types.js";
import { PlaterBrimEarsMethods } from "./platerBrimEars.js";

/** Measure tool session methods. */
export class PlaterMeasureMethods extends PlaterBrimEarsMethods {
  async primeTowerPreviews(overrides?: string): Promise<PrimeTowerPreview[]> {
    return JSON.parse(
      (await this.request({ kind: "platerPrimeTowerPreviews", sessionId: this.sessionId, overrides })) as string,
    ) as PrimeTowerPreview[];
  }

  /** Where the plate's tower stops when it is dragged to `position` (scene coordinates). */
  async clampPrimeTower({ plate, bounds }: PrimeTowerPreview, position: [number, number]): Promise<[number, number]> {
    const [x, y] = (await this.request({
      kind: "platerClampPrimeTower",
      sessionId: this.sessionId,
      plate,
      bounds,
      position,
    })) as Float64Array;
    return [x!, y!];
  }

  movePrimeTower({ plate, bounds }: PrimeTowerPreview, position: [number, number]): Promise<PlaterLayout> {
    return this.edit({ op: "movePrimeTower", plate, bounds, position });
  }

  async measureOpen(
    selected: number[],
    useInches: boolean,
    selectionMode: "instance" | "volume",
  ): Promise<MeasureState> {
    return (await this.request({
      kind: "platerMeasureOpen",
      sessionId: this.sessionId,
      selected,
      useInches,
      selectionMode,
    })) as MeasureState;
  }

  async measureSetSelection(selected: number[], selectionMode: "instance" | "volume"): Promise<MeasureState> {
    return (await this.request({
      kind: "platerMeasureSetSelection",
      sessionId: this.sessionId,
      selected,
      selectionMode,
    })) as MeasureState;
  }

  async measurePickCenter(slot: 0 | 1): Promise<MeasureState> {
    return (await this.request({
      kind: "platerMeasurePickCenter",
      sessionId: this.sessionId,
      slot,
    })) as MeasureState;
  }

  measureScale(ratio: number): Promise<PlaterLayout> {
    return this.edit({ op: "measureScale", ratio });
  }

  /** Closes the Measure tool and frees its cached partitions. */
  async measureClose(): Promise<void> {
    await this.request({ kind: "platerMeasureClose", sessionId: this.sessionId });
  }

  async measureState(): Promise<MeasureState> {
    return (await this.request({ kind: "platerMeasureState", sessionId: this.sessionId })) as MeasureState;
  }

  async measureSetInches(useInches: boolean): Promise<MeasureState> {
    return (await this.request({
      kind: "platerMeasureSetInches",
      sessionId: this.sessionId,
      useInches,
    })) as MeasureState;
  }

  async assembleOpen(
    selected: number[],
    useInches: boolean,
    selectionMode: "instance" | "volume",
  ): Promise<MeasureState> {
    return (await this.request({
      kind: "platerAssembleOpen",
      sessionId: this.sessionId,
      selected,
      useInches,
      selectionMode,
    })) as MeasureState;
  }

  async assembleSetSelection(selected: number[], selectionMode: "instance" | "volume"): Promise<MeasureState> {
    return (await this.request({
      kind: "platerAssembleSetSelection",
      sessionId: this.sessionId,
      selected,
      selectionMode,
    })) as MeasureState;
  }

  async assembleSetMode(mode: "face" | "point"): Promise<MeasureState> {
    return (await this.request({
      kind: "platerAssembleSetMode",
      sessionId: this.sessionId,
      mode,
    })) as MeasureState;
  }

  assembleAction(action: string, value: number): Promise<PlaterLayout> {
    return this.edit({ op: "assembleAction", action, value });
  }

  assembleSetXyz(axis: number, value: number): Promise<PlaterLayout> {
    return this.edit({ op: "assembleSetXyz", axis, value });
  }

  async assembleState(): Promise<MeasureState> {
    return (await this.request({ kind: "platerMeasureState", sessionId: this.sessionId })) as MeasureState;
  }

  /** Picks a mesh face at a world point; `pointSelection` selects the closest point on the feature. */
  async measurePick(
    target: [number, number, number],
    face: number,
    point: [number, number, number],
    pointSelection = false,
  ): Promise<MeasureState> {
    return (await this.request({
      kind: "platerMeasurePick",
      sessionId: this.sessionId,
      target,
      face,
      point,
      pointSelection,
    })) as MeasureState;
  }

  async measureHover(
    target: [number, number, number],
    face: number,
    point: [number, number, number],
  ): Promise<MeasureFeatureView | null> {
    return (await this.request({
      kind: "platerMeasureHover",
      sessionId: this.sessionId,
      target,
      face,
      point,
    })) as MeasureFeatureView | null;
  }

  async measureReset(which: 0 | 1 | 2): Promise<MeasureState> {
    return (await this.request({
      kind: "platerMeasureReset",
      sessionId: this.sessionId,
      which,
    })) as MeasureState;
  }

  async measureEscape(): Promise<{ handled: boolean; state: MeasureState }> {
    return (await this.request({
      kind: "platerMeasureEscape",
      sessionId: this.sessionId,
    })) as { handled: boolean; state: MeasureState };
  }
}
