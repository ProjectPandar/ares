import { PlaterPaintMethods } from "./platerPaint.js";
import type { PlaterSessionHandle } from "./platerSessionHandle.js";
import type { PlaterLayout, SlicingStatus } from "./types.js";
import type {
  TextureBakeOutcome,
  TextureDisplacementState,
  TextureLayerJson,
  TextureLibraryAsset,
  TextureOptionsJson,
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

  setTextureOptions(object: number, options: TextureOptionsJson): Promise<PlaterLayout> {
    return this.edit({ op: "setTextureOptions", object, options });
  }

  selectWholeModelTexture(object: number, slot: number): Promise<PlaterLayout> {
    return this.edit({ op: "selectWholeModelTexture", object, slot });
  }

  eraseWholeModelTexture(object: number, slot: number): Promise<PlaterLayout> {
    return this.edit({ op: "eraseWholeModelTexture", object, slot });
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
