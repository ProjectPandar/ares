import { PlaterPaintMethods } from "./platerPaint.js";
import type { PlaterSessionHandle } from "./platerSessionHandle.js";
import type { PlaterLayout, SlicingStatus } from "./types.js";
import type {
  TextureBakeOutcome,
  TextureDisplacementState,
  TextureLayerJson,
  TextureLibraryAsset,
  TextureOptionsJson,
  TexturePreview,
  TextureFastPalette,
} from "./textureDisplacementProtocol.js";

/** A plater session's texture-displacement layer, picture, paint and bake actions. */
export class PlaterTextureDisplacementMethods extends PlaterPaintMethods {
  protected constructor(...args: ConstructorParameters<typeof PlaterSessionHandle>) {
    super(...args);
  }

  /** The stored layers and options JSON, without picture bytes. */
  async textureDisplacement(object: number): Promise<TextureDisplacementState> {
    const json = (await this.request({
      kind: "platerTextureDisplacement",
      sessionId: this.sessionId,
      object,
    })) as string;
    return JSON.parse(json) as TextureDisplacementState;
  }

  /** The picture bytes of layer `slot`, if it has one. */
  async texturePicture(object: number, slot: number): Promise<Uint8Array | undefined> {
    return (await this.request({
      kind: "platerTexturePicture",
      sessionId: this.sessionId,
      object,
      slot,
    })) as Uint8Array | undefined;
  }

  addTextureLayer(object: number, texture?: TextureLibraryAsset): Promise<PlaterLayout> {
    return this.edit({ op: "addTextureLayer", object, ...(texture ? { texture } : {}) });
  }

  setTextureLayerTexture(object: number, slot: number, texture: TextureLibraryAsset): Promise<PlaterLayout> {
    return this.edit({
      op: "setTextureLayerTexture",
      object,
      slot,
      name: texture.name,
      path: texture.path,
      imageData: texture.imageData,
    });
  }

  importCustomTexture(object: number, slot: number, texture: TextureLibraryAsset): Promise<PlaterLayout> {
    return this.edit({
      op: "importCustomTexture",
      object,
      slot,
      name: texture.name,
      path: texture.path,
      imageData: texture.imageData,
    });
  }

  removeTextureLayer(object: number, slot: number): Promise<PlaterLayout> {
    return this.edit({ op: "removeTextureLayer", object, slot });
  }

  moveTextureLayer(object: number, slot: number, toIndex: number): Promise<PlaterLayout> {
    return this.edit({ op: "moveTextureLayer", object, slot, toIndex });
  }

  setTextureLayerSettings(object: number, layer: TextureLayerJson): Promise<PlaterLayout> {
    return this.edit({ op: "setTextureLayerSettings", object, layer });
  }

  captureTextureViewProjection(
    object: number,
    instance: number,
    slot: number,
    right: [number, number, number],
    up: [number, number, number],
    setMethod: boolean,
  ): Promise<PlaterLayout> {
    return this.edit({
      op: "captureTextureViewProjection",
      object,
      instance,
      slot,
      right,
      up,
      setMethod,
    });
  }

  selectTextureVisibleFaces(
    object: number,
    instance: number,
    slot: number,
    eye: [number, number, number],
    forward: [number, number, number],
    ortho: boolean,
  ): Promise<PlaterLayout> {
    return this.edit({
      op: "selectTextureVisibleFaces",
      object,
      instance,
      slot,
      eye,
      forward,
      ortho,
    });
  }

  setTextureOptions(object: number, options: TextureOptionsJson): Promise<PlaterLayout> {
    return this.edit({ op: "setTextureOptions", object, options });
  }

  selectWholeModelTexture(object: number, slot: number): Promise<PlaterLayout> {
    return this.edit({ op: "selectWholeModelTexture", object, slot });
  }

  eraseWholeModelTexture(object: number, slot: number): Promise<PlaterLayout> {
    return this.edit({ op: "eraseWholeModelTexture", object, slot });
  }

  /** The Normal preview's displaced meshes as typed arrays, never written back to the project. */
  async previewTextureDisplacement(object: number, cancel?: Int32Array): Promise<TexturePreview> {
    return (await this.request({
      kind: "platerPreviewTextureDisplacement",
      sessionId: this.sessionId,
      object,
      ...(cancel ? { cancel } : {}),
    })) as TexturePreview;
  }

  /** The active layer's image for the Fast shader: `[width, height, RGBA]`; empty when missing/grey. */
  async textureLayerImage(object: number, slot: number, color = false): Promise<Uint8Array> {
    return (await this.request({
      kind: "platerTextureLayerImage",
      sessionId: this.sessionId,
      object,
      slot,
      color,
    })) as Uint8Array;
  }

  /** The Fast shader's printable palette and flat-colour flag. */
  async textureFastPalette(object: number): Promise<TextureFastPalette> {
    return (await this.request({
      kind: "platerTextureFastPalette",
      sessionId: this.sessionId,
      object,
    })) as TextureFastPalette;
  }

  /** The active layer's cylindrical/spherical projection frame for the Fast shader. */
  async textureLayerFrame(
    object: number,
    slot: number,
  ): Promise<{ mode: number; center: [number, number, number]; axis: [number, number, number] }> {
    return (await this.request({
      kind: "platerTextureLayerFrame",
      sessionId: this.sessionId,
      object,
      slot,
    })) as { mode: number; center: [number, number, number]; axis: [number, number, number] };
  }

  /** Bakes every painted part, reporting progress statuses and stopping when `cancel[0]` becomes nonzero. */
  async bakeTextureDisplacement(
    object: number,
    cancel?: Int32Array,
    onStatus?: (status: SlicingStatus) => void,
  ): Promise<{ outcome: TextureBakeOutcome; layout: PlaterLayout }> {
    return (await this.request(
      {
        kind: "platerBakeTextureDisplacement",
        sessionId: this.sessionId,
        object,
        ...(cancel ? { cancel } : {}),
      },
      onStatus,
    )) as { outcome: TextureBakeOutcome; layout: PlaterLayout };
  }
}
