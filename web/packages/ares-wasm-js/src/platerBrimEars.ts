import type { BrimEarsOperation, BrimEarsResponse } from "./brimEarsProtocol.js";
import { PlaterSliceExportMethods } from "./platerSliceExportMethods.js";
import type { PlaterSessionHandle } from "./platerSessionHandle.js";

/** Brim Ears editing session calls (`GLGizmoBrimEars`). */
export class PlaterBrimEarsMethods extends PlaterSliceExportMethods {
  protected constructor(...args: ConstructorParameters<typeof PlaterSessionHandle>) {
    super(...args);
  }

  async brimEars(operation: BrimEarsOperation): Promise<BrimEarsResponse> {
    const globalOverrides = await this.globalOverrides();
    const request = {
      kind: "platerBrimEars",
      sessionId: this.sessionId,
      operation,
      ...(globalOverrides === undefined ? {} : { globalOverrides }),
    } as const;
    return (await this.request(request)) as BrimEarsResponse;
  }
}
