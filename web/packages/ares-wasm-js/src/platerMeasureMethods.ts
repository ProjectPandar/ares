import type { MeasureFeatureView, MeasureState, PlaterLayout } from "./types.js";
import { PlaterSliceExportMethods } from "./platerSliceExportMethods.js";
import type { PlaterSessionHandle } from "./platerSessionHandle.js";

/** Measure tool session methods (`GLGizmoMeasure` / `measure_*` bindings). */
export class PlaterMeasureMethods extends PlaterSliceExportMethods {
  protected constructor(...args: ConstructorParameters<typeof PlaterSessionHandle>) {
    super(...args);
  }

  /** Opens the Measure tool: clears selections and previously cached volume partitions. */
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
