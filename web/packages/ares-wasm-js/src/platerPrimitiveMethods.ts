import { PlaterNozzleCountMethods } from "./platerNozzleCount.js";
import type { PlaterSessionHandle } from "./platerSessionHandle.js";
import type { ModelFileDecisions, PartVolumeType, PlaterLayout, PrimitiveShape, PrimitiveSizeField } from "./types.js";

/** Add Primitive / Add Part and Change Type on a plater session (`GUI_ObjectList.cpp:2547-2805,6006-6193`). */
export class PlaterPrimitiveMethods extends PlaterNozzleCountMethods {
  protected constructor(...args: ConstructorParameters<typeof PlaterSessionHandle>) {
    super(...args);
  }

  /** `primitive_size_fields(type_name)` (`GUI_ObjectList.cpp:2547-2564`). */
  async primitiveSizeFields(shape: PrimitiveShape): Promise<PrimitiveSizeField[]> {
    return (await this.request({
      kind: "platerPrimitiveSizeFields",
      sessionId: this.sessionId,
      shape,
    })) as PrimitiveSizeField[];
  }

  addPrimitive = (shape: PrimitiveShape, size: readonly number[], selectionActive: boolean): Promise<PlaterLayout> =>
    this.edit({ op: "addPrimitive", shape, size: [...size], selectionActive });

  addPart = (
    object: number,
    instance: number,
    shape: PrimitiveShape,
    size: readonly number[],
    volumeType: PartVolumeType,
  ): Promise<PlaterLayout> => this.edit({ op: "addPart", object, instance, shape, size: [...size], volumeType });

  addModelFiles(
    handles: readonly { handleId: number; decisions: ModelFileDecisions }[],
    mergeFiles: boolean,
    autoDrop: boolean,
  ): Promise<PlaterLayout> {
    return this.request({
      kind: "platerAddModelFile",
      sessionId: this.sessionId,
      handles: [...handles],
      mergeFiles,
      autoDrop,
    }) as Promise<PlaterLayout>;
  }

  loadPartFile(
    object: number,
    instance: number,
    filename: string,
    input: Uint8Array,
    volumeType: PartVolumeType,
  ): Promise<PlaterLayout> {
    return this.request({
      kind: "platerLoadPartFile",
      sessionId: this.sessionId,
      object,
      instance,
      filename,
      input: input.slice(),
      volumeType,
    }) as Promise<PlaterLayout>;
  }

  async setPartType(
    selection: readonly (readonly [number, number])[],
    target: PartVolumeType,
  ): Promise<{ changed: boolean; layout: PlaterLayout }> {
    return (await this.request({
      kind: "platerSetPartType",
      sessionId: this.sessionId,
      selection,
      target,
    })) as { changed: boolean; layout: PlaterLayout };
  }
}
