import type {
  MovesSlider,
  MovesView,
  ToolpathsObjFile,
  ViewColors,
  ViewRange,
  ViewerRenderSettings,
  ViewerTextureOptions,
} from "./toolpaths.js";
import type { RequestBody } from "./protocol.js";
import type { SlicingStatus } from "./types.js";

export interface ViewerChannel {
  call<T>(
    body: RequestBody,
    onStatus?: (status: SlicingStatus) => void,
    onChunk?: (chunk: Uint8Array<ArrayBuffer>) => void,
  ): Promise<T>;
  send(body: RequestBody): Promise<unknown>;
}

export class ViewerMethods {
  readonly #client: ViewerChannel;
  #movesColorEpoch = "";
  readonly #movesColors = new Map<string, { colors: Uint8Array<ArrayBuffer>; colorsProbe?: string }>();

  protected constructor(client: ViewerChannel) {
    this.#client = client;
  }

  /**
   * libvgcode `ViewerImpl` view range of the latest `sliceProject` toolpaths,
   * as GCodeViewer computes it for the legend and layer slider: shows the
   * extrusion roles with bit `i` of `visibleRoles` set (`EXTRUSION_ROLES`
   * order) and the options with bit `i` of `visibleOptions` set
   * (`Toolpaths.optionTypes` order), then sets the inclusive 0-based `layers` range.
   * Returns vertex indices `[first, last, current]`; `current` is the vertex
   * whose G-code line the G-code window marks.
   */
  viewRange(layers: [number, number], visibleRoles: number, visibleOptions: number): Promise<ViewRange> {
    return this.#client.call({ kind: "viewRange", layers, visibleRoles, visibleOptions });
  }

  /**
   * libvgcode `ViewerImpl` toolpath colors of the latest `sliceProject`
   * toolpaths in the `viewType` view (one of `Toolpaths.viewTypes`), as
   * GCodeViewer colors them after the legend's view type combo: with the
   * extrusion roles and options of `visibleRoles` / `visibleOptions` shown
   * (see `viewRange`), which the color ranges cover. Also returns the view's
   * color range for the legend.
   */
  viewColors(
    viewType: string,
    visibleRoles: number,
    visibleOptions: number,
    settings: ViewerRenderSettings = {},
  ): Promise<ViewColors> {
    return this.#client.call({
      kind: "viewColors",
      viewType,
      visibleRoles,
      visibleOptions,
      ...settings,
    });
  }

  /**
   * `GCodeViewer::can_export_toolpaths` (`GCodeViewer.cpp:2589-2598`): whether the
   * current visible range contains an extrusion; asked once when the File menu opens.
   */
  canExportToolpaths(): Promise<boolean> {
    return this.#client.call({ kind: "canExportToolpaths" });
  }

  /**
   * File > Export toolpaths as OBJ (`GCodeViewer::export_toolpaths_to_obj`):
   * the current viewer paths, colors and visible range as a deflate ZIP of
   * `filename` and its `.mtl`; compressed pieces arrive through `onChunk`.
   */
  exportToolpathsObj(filename: string, onChunk: (chunk: Uint8Array<ArrayBuffer>) => void): Promise<ToolpathsObjFile> {
    return this.#client.call({ kind: "exportToolpathsObj", filename }, undefined, onChunk);
  }

  /** From now on the worker packs `Toolpaths.textures` of each slice result, in rows of up to `maxTextureSize` texels. */
  async prepareViewerTextures(maxTextureSize: number, options?: ViewerTextureOptions): Promise<void> {
    await this.#client.send({
      kind: "prepareViewerTextures",
      maxTextureSize,
      probes: options?.probes,
      includeRawArrays: options?.includeRawArrays,
    });
  }

  /**
   * Moves slider of the latest `sliceProject` toolpaths (GCodeViewer
   * `update_moves_slider`): sets the view as `viewRange` does, then returns
   * one stop per G-code line of the top layer's moves and the thumbs. With
   * `higher`, the higher thumb moves there first (`movesHigher`). A changed
   * layer range (`set_layers_z_range`) puts the higher thumb at the first
   * stop when it was there, else at the last; otherwise both thumbs span the
   * visible range.
   */
  movesSlider(
    layers: [number, number],
    visibleRoles: number,
    visibleOptions: number,
    higher?: number,
  ): Promise<MovesSlider> {
    return this.#client.call({ kind: "movesSlider", layers, visibleRoles, visibleOptions, higher });
  }

  /**
   * Moves the higher thumb of the latest `movesSlider` to stop `higher`,
   * clamped to the stops (`IMSlider::SetHigherValue`), and shows the moves
   * between the thumbs (libvgcode `set_view_visible_range`). Returns the view
   * range, the thumbs, the enabled segments and option markers, and the
   * `viewType` colors with the layers below the top one grayed while the
   * higher thumb is not at the last stop, and the tool marker once the view
   * ended before the last move since the slice.
   */
  async movesHigher(
    higher: number,
    viewType: string,
    visibleRoles: number,
    visibleOptions: number,
    settings: ViewerRenderSettings = {},
  ): Promise<MovesView> {
    const raw = await this.#client.call<
      Omit<MovesView, "colors"> & { colorKey?: string; colors?: Uint8Array<ArrayBuffer> }
    >({
      kind: "movesHigher",
      higher,
      viewType,
      visibleRoles,
      visibleOptions,
      cachedColors: true,
      ...settings,
    });
    const { colorKey, colors, colorsProbe, ...rest } = raw;
    if (colorKey !== undefined) {
      const epoch = colorKey.slice(0, colorKey.indexOf(":"));
      if (epoch !== this.#movesColorEpoch) {
        this.#movesColors.clear();
        this.#movesColorEpoch = epoch;
      }
      if (colors !== undefined) {
        this.#movesColors.set(colorKey, { colors, colorsProbe });
      }
      const cached = this.#movesColors.get(colorKey)!;
      return { ...rest, colors: cached.colors, colorsProbe: cached.colorsProbe };
    }
    return { ...rest, colors: colors!, colorsProbe };
  }
}
