import { PlaterMeasureMethods } from "./platerMeasureMethods.js";
import type { PlaterSessionHandle } from "./platerSessionHandle.js";
import type {
  ModelFileDecisions,
  PartVolumeType,
  PlaterLayout,
  PreparedGeometry,
  PrimitiveShape,
  PrimitiveSizeField,
  ReplaceAllStatus,
} from "./types.js";

/** Add Primitive / Add Part and Change Type on a plater session (`GUI_ObjectList.cpp:2547-2805,6006-6193`). */
export class PlaterPrimitiveMethods extends PlaterMeasureMethods {
  private nextGeometryId = 0;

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

  async checkPrimitiveSize(shape: PrimitiveShape, size: readonly number[]): Promise<void> {
    await this.edit({ op: "checkPrimitiveSize", shape, size: [...size] });
  }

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

  prepareGeometryFiles(
    handles: readonly { handleId: number; decisions: ModelFileDecisions }[],
    mergeFiles: boolean,
    autoDrop: boolean,
  ): Promise<PreparedGeometry> {
    return this.request({
      kind: "platerPrepareGeometryFiles",
      sessionId: this.sessionId,
      preparedId: this.nextGeometryId++,
      handles: [...handles],
      mergeFiles,
      autoDrop,
    }) as Promise<PreparedGeometry>;
  }

  addGeometryFiles(prepared: PreparedGeometry, answers: readonly boolean[]): Promise<PlaterLayout> {
    return this.request({
      kind: "platerAddGeometryFiles",
      sessionId: this.sessionId,
      preparedId: prepared.preparedId,
      answers: [...answers],
    }) as Promise<PlaterLayout>;
  }

  discardGeometryFiles(prepared: PreparedGeometry): Promise<void> {
    return this.request({
      kind: "platerDiscardGeometryFiles",
      sessionId: this.sessionId,
      preparedId: prepared.preparedId,
    }) as Promise<void>;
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

  replaceVolumeWithModelFile(
    object: number,
    volume: number,
    handleId: number,
    filename: string,
    keepPainting: boolean,
  ): Promise<{ outcome: "replaced" | "tooManyVolumes"; layout: PlaterLayout }> {
    return this.request({
      kind: "platerReplaceVolumeWithModelFile",
      sessionId: this.sessionId,
      object,
      volume,
      handleId,
      filename,
      keepPainting,
    }) as Promise<{ outcome: "replaced" | "tooManyVolumes"; layout: PlaterLayout }>;
  }

  replaceAllVolumesWithModelFiles(
    targets: readonly (readonly [number, number])[],
    handles: readonly { handleId: number; filename: string }[],
    keepPainting: boolean,
  ): Promise<{ statuses: ReplaceAllStatus[]; layout: PlaterLayout }> {
    return this.request({
      kind: "platerReplaceAllVolumesWithModelFiles",
      sessionId: this.sessionId,
      targets,
      handles: handles.map(({ handleId }) => ({ handleId, decisions: {} })),
      filenames: handles.map(({ filename }) => filename),
      keepPainting,
    }) as Promise<{ statuses: ReplaceAllStatus[]; layout: PlaterLayout }>;
  }

  async checkPartType(selection: readonly (readonly [number, number])[], target: PartVolumeType): Promise<boolean> {
    return (await this.request({
      kind: "platerSetPartType",
      sessionId: this.sessionId,
      selection,
      target,
      check: true,
    })) as boolean;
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
