import type {
  ObjectTableEditResult,
  ObjectTablePastePlan,
  ObjectTableRowRef,
  ObjectTableSidePanel,
  ObjectTableSnapshot,
  ObjectTableSort,
} from "./objectTable.js";
import { PlaterObjectConfigMethods } from "./platerObjectConfig.js";

/** Object/Part Parameter Table queries and edits (`GUI_ObjectTable.cpp`). */
export class PlaterObjectTableMethods extends PlaterObjectConfigMethods {
  /** The dialog rows, columns and filament choices; the default order is `sort_by_default`. */
  async objectTable(sort?: ObjectTableSort): Promise<ObjectTableSnapshot> {
    return (await this.request({
      kind: "platerObjectTable",
      sessionId: this.sessionId,
      ...(sort === undefined ? {} : { sort }),
    })) as ObjectTableSnapshot;
  }

  /** The selected cell's side settings and effective option maps. */
  async objectTableSidePanel(row: ObjectTableRowRef, category: string): Promise<ObjectTableSidePanel> {
    return (await this.request({
      kind: "platerObjectTableSidePanel",
      sessionId: this.sessionId,
      row,
      category,
    })) as ObjectTableSidePanel;
  }

  /** Applies one table request (cell, apply, reset, paste) and returns its outcome and layout. */
  objectTableEdit(request: object): Promise<ObjectTableEditResult> {
    return this.request({
      kind: "platerObjectTableEdit",
      sessionId: this.sessionId,
      request: JSON.stringify(request),
    }) as Promise<ObjectTableEditResult>;
  }

  /** The paste warning or typed cells before applying, so each row's rules can run first. */
  async objectTablePastePlan(request: object): Promise<ObjectTablePastePlan> {
    return (await this.request({
      kind: "platerObjectTablePastePlan",
      sessionId: this.sessionId,
      request: JSON.stringify(request),
    })) as ObjectTablePastePlan;
  }
}
