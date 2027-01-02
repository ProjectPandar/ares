import { PlaterSession } from "./platerSession.js";
import { PresetCatalog } from "./presetCatalog.js";
import type { RequestBody } from "./protocol.js";
import { ProjectSliceSession } from "./projectSliceSession.js";
import type { AllPlatesInput, AllPlatesStats, SliceResult, ValidationOutcome } from "./toolpaths.js";
import type {
  AresSlicerOptions,
  CadImportOptions,
  CompatiblePresets,
  DirectProjectSliceOptions,
  GuideModel,
  OptionMap,
  ParsedPresetBundle,
  PresetImportResult,
  ModelFileDecisions,
  ModelFileInfo,
  ZipArchiveEntry,
  ProfileSelection,
  ProfileSliceOptions,
  ProjectPresetSelection,
  Scene,
  StlFile,
  StlImportOptions,
  ThreeMfImportInfo,
} from "./types.js";
import { profilePayload, stlBatchPayload, WorkerClient } from "./workerClient.js";
import { ConfigMethods } from "./configMethods.js";
import { bedShapeArgs, type BedShapeOperation, type BedShapeResponse, type BedShapeState } from "./bedShape.js";
import { createTextureImportClient } from "./textureImportClient.js";

function modelDecisions(decisions: ModelFileDecisions) {
  return { unitScale: decisions.unitScale ?? null, mergeMultipart: decisions.mergeMultipart ?? false };
}
export * from "./publicExports.js";

/**
 * Promise client for the Ares WebAssembly slicer. Every call runs in the
 * worker, so slicing never blocks the calling thread (the role of
 * OrcaSlicer's `BackgroundSlicingProcess`). Input bytes are copied before
 * transfer; callers keep ownership of their buffers.
 */
export class AresSlicer extends ConfigMethods {
  readonly #client: WorkerClient;
  #nextCatalogId = 0;
  #nextSessionId = 0;
  #nextModelFileId = 0;
  #nextTextureImportId = 0;
  readonly textureImport: ReturnType<typeof createTextureImportClient>;
  #nextZipArchiveId = 0;
  /** Reads the app's edited global process config for every plater session this slicer creates. */
  readGlobalProcessOverrides?: () => Promise<Record<string, string | string[]>>;

  constructor(options: AresSlicerOptions) {
    const client = new WorkerClient(options);
    super(client);
    this.#client = client;
    this.textureImport = createTextureImportClient(
      () => this.#nextTextureImportId++,
      (body) => this.#client.send(body),
    );
  }

  /** Resolves once the WebAssembly module is instantiated in the worker. */
  ready(): Promise<void> {
    return this.#client.ready();
  }

  /** True while any worker request is waiting for its response. */
  get busy(): boolean {
    return this.#client.busy;
  }

  /** Called when the last waiting worker request settles. */
  subscribeIdle(listener: () => void): () => void {
    return this.#client.subscribeIdle(listener);
  }

  /** The OrcaSlicer release whose behaviour the engine ports, such as `"2.5.0"`. */
  orcaSlicerVersion(): Promise<string> {
    return this.#client.call({ kind: "orcaSlicerVersion" });
  }

  /** Shaper types, firmware note and accepted limits for the input shaping dialogs. */
  inputShapingDialogInfo(
    flavor: string,
    damping: boolean,
  ): Promise<import("./calibrationProtocol.js").InputShapingDialogInfo> {
    return this.#client.call({ kind: "inputShapingDialogInfo", flavor, damping }) as Promise<
      import("./calibrationProtocol.js").InputShapingDialogInfo
    >;
  }

  /** `Input_Shaping_*_Test_Dlg::on_start` validation message, or null when accepted. */
  validateInputShaping(
    request: import("./calibrationProtocol.js").InputShapingValidationRequest,
  ): Promise<string | null> {
    return this.#client.call({
      kind: "validateInputShaping",
      damping: request.damping,
      reprap: request.reprap,
      freqStartX: request.freqStartX,
      freqEndX: request.freqEndX,
      freqStartY: request.freqStartY,
      freqEndY: request.freqEndY,
      start: request.start,
      end: request.end,
    }) as Promise<string | null>;
  }

  /** Cornering dialog defaults, notes and limits (`calib_dlg.cpp:1584-1770`). */
  corneringDialogInfo(
    flavor: string,
    maxJunctionDeviation: number,
  ): Promise<import("./calibrationProtocol.js").CorneringDialogInfo> {
    return this.#client.call({ kind: "corneringDialogInfo", flavor, maxJunctionDeviation }) as Promise<
      import("./calibrationProtocol.js").CorneringDialogInfo
    >;
  }

  /** `Cornering_Test_Dlg::on_start` validation error/warning (`calib_dlg.cpp:1727-1768`). */
  validateCornering(
    request: import("./calibrationProtocol.js").CorneringValidationRequest,
  ): Promise<import("./calibrationProtocol.js").CorneringValidation> {
    return this.#client.call({ kind: "validateCornering", ...request }) as Promise<
      import("./calibrationProtocol.js").CorneringValidation
    >;
  }

  /** Statistics of All Plates from the core slice results (`GCodeViewer.cpp:3452-3760`). */
  allPlatesStats(plates: AllPlatesInput[], useInches = false): Promise<AllPlatesStats> {
    return this.#client.call({ kind: "allPlatesStats", plates, useInches });
  }

  /** Opens the Bed Shape dialog state for a printable area (`BedShapeDialog.cpp`). */
  bedShapeCreate(points: readonly (readonly [number, number])[], texture = "", model = ""): Promise<BedShapeState> {
    return this.#client.call({ kind: "bedShapeCreate", points: JSON.stringify(points), texture, model });
  }

  /** Applies one Bed Shape dialog operation; returns its message and OK values. */
  bedShapeRequest(state: BedShapeState, operation: BedShapeOperation): Promise<BedShapeResponse> {
    const [op, a, b] = bedShapeArgs(operation);
    return this.#client.call({ kind: "bedShapeRequest", sessionId: state.sessionId, op, a, b });
  }

  /** Loads a custom bed contour from STL bytes (`BedShapePanel::load_stl`). */
  bedShapeLoadStl(state: BedShapeState, filename: string, input: Uint8Array): Promise<BedShapeResponse> {
    return this.#client.call({
      kind: "bedShapeLoadStl",
      sessionId: state.sessionId,
      filename,
      input: input.slice(),
    });
  }

  /** Releases the WASM Bed Shape dialog session. */
  bedShapeClose(sessionId: number): Promise<void> {
    return this.#client.call({ kind: "bedShapeClose", sessionId });
  }

  /** Preview facet count for a STEP CAD file (`Step::get_triangle_num`). */
  cadTriangleCount(
    input: Uint8Array,
    options?: Partial<Pick<CadImportOptions, "linearDeflection" | "angleDeflection">>,
  ): Promise<number> {
    return this.#client.call({
      kind: "cadTriangleCount",
      input: input.slice(),
      linearDeflection: options?.linearDeflection,
      angleDeflection: options?.angleDeflection,
    });
  }

  /**
   * Loads a 3MF project or a model file into plater scene data. The suffix of `filename` selects the format as
   * OrcaSlicer opens files; without a name the bytes tell 3MF, STEP and STL apart.
   */
  loadScene(input: Uint8Array, filename?: string): Promise<Scene> {
    return this.#client.call({ kind: "loadScene", input: input.slice(), filename });
  }

  /** Reads a named model file once and keeps its parsed value for questions. */
  async readModelFile(input: Uint8Array, filename: string): Promise<{ handleId: number; info: ModelFileInfo }> {
    await this.#client.ready();
    const handleId = this.#nextModelFileId++;
    const info = await this.#client.send<ModelFileInfo>({
      kind: "modelFileRead",
      handleId,
      input: input.slice(),
      filename,
    });
    return { handleId, info };
  }

  /** Reads a named model file as geometry for adding to the open plater. */
  async readModelFileGeometry(input: Uint8Array, filename: string): Promise<{ handleId: number; info: ModelFileInfo }> {
    await this.#client.ready();
    const handleId = this.#nextModelFileId++;
    const info = await this.#client.send<ModelFileInfo>({
      kind: "geometryFileRead",
      handleId,
      geometry: "model",
      input: input.slice(),
      filename,
    });
    return { handleId, info };
  }

  /** Reads a STEP file as geometry for adding to the open plater. */
  async readStepGeometry(
    input: Uint8Array,
    filename: string,
    options: CadImportOptions,
  ): Promise<{ handleId: number; info: ModelFileInfo }> {
    await this.#client.ready();
    const handleId = this.#nextModelFileId++;
    const info = await this.#client.send<ModelFileInfo>({
      kind: "geometryFileRead",
      handleId,
      geometry: "step",
      input: input.slice(),
      filename,
      linearDeflection: options.linearDeflection,
      angleDeflection: options.angleDeflection,
      splitCompound: options.splitCompound,
    });
    return { handleId, info };
  }

  /** Opens an empty plater session with selected presets for one geometry load on an empty page. */
  createPlaterSessionEmptyWithProfiles(
    catalog: string | PresetCatalog,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
  ): Promise<PlaterSession> {
    const ref = typeof catalog === "string" ? catalog : catalog.workerId;
    return this.#openSession((sessionId) => ({
      kind: "platerCreateEmptyWithProfiles",
      sessionId,
      catalog: ref,
      selection: JSON.stringify(selection),
      options: JSON.stringify(options),
    }));
  }

  /** Reads a 3MF geometry (`LoadStrategy::LoadModel`) for adding to the open plater. */
  async readThreeMfGeometry(
    input: Uint8Array,
    filename: string,
    catalog: string | PresetCatalog,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
    currentCatalog?: string,
  ): Promise<{ handleId: number; info: ModelFileInfo }> {
    await this.#client.ready();
    const handleId = this.#nextModelFileId++;
    const info = await this.#client.send<ModelFileInfo>({
      kind: "geometryFileRead",
      handleId,
      geometry: "threeMf",
      input: input.slice(),
      filename,
      catalog: typeof catalog === "string" ? catalog : catalog.workerId,
      selection: JSON.stringify(selection),
      options: JSON.stringify({ ...options, seed: options.seed ?? 0 }),
      currentCatalog,
    });
    return { handleId, info };
  }

  /** Finishes a read model file into scene data without reading the bytes again. */
  finishModelFile(
    handleId: number,
    decisions: ModelFileDecisions = {},
    preferredOrientation = 0,
    bedX = 0,
    bedY = 0,
  ): Promise<Scene> {
    return this.#client.call({
      kind: "modelFileFinish",
      handleId,
      decisions: JSON.stringify(modelDecisions(decisions)),
      preferredOrientation,
      bedX,
      bedY,
    });
  }

  /** Finishes a read model file with the selected presets and returns its plater session. */
  async finishModelFileWithProfiles(
    handleId: number,
    decisions: ModelFileDecisions,
    catalog: string | PresetCatalog,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
  ): Promise<{ scene: Scene; session: PlaterSession }> {
    await this.#client.ready();
    const sessionId = this.#nextSessionId++;
    const ref = typeof catalog === "string" ? catalog : catalog.workerId;
    const result = (await this.#client.send({
      kind: "modelFileFinishWithProfiles",
      handleId,
      sessionId,
      decisions: JSON.stringify(modelDecisions(decisions)),
      catalog: ref,
      selection: JSON.stringify(selection),
      options: JSON.stringify(options),
    })) as { scene: Scene };
    return { scene: result.scene, session: this.#newSession(sessionId) };
  }

  /** Releases a read model file whose questions were abandoned. */
  discardModelFile(handleId: number): Promise<void> {
    return this.#client.call({ kind: "modelFileDiscard", handleId });
  }

  /** Opens a ZIP archive for listing; entries stay compressed until `readZipArchiveEntry`. */
  async openZipArchive(input: Uint8Array): Promise<{ archiveId: number; entries: ZipArchiveEntry[] }> {
    await this.#client.ready();
    const archiveId = this.#nextZipArchiveId++;
    const entries = await this.#client.send<ZipArchiveEntry[]>({
      kind: "zipArchiveOpen",
      archiveId,
      input: input.slice(),
    });
    return { archiveId, entries };
  }

  /** Reads one chosen archive entry by its listing index. */
  readZipArchiveEntry(archiveId: number, index: number): Promise<Uint8Array> {
    return this.#client.send<Uint8Array>({ kind: "zipArchiveRead", archiveId, index });
  }

  /** Releases an opened archive handle in the worker. */
  closeZipArchive(archiveId: number): Promise<void> {
    return this.#client.call({ kind: "zipArchiveClose", archiveId });
  }

  /** Loads a named model file with presets and its question answers. */
  createPlaterSessionFromModelFileWithProfiles(
    input: Uint8Array,
    filename: string,
    decisions: ModelFileDecisions,
    catalog: string | PresetCatalog,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
  ): Promise<PlaterSession> {
    const ref = typeof catalog === "string" ? catalog : catalog.workerId;
    return this.#openSession((sessionId) => ({
      kind: "platerCreateFromModelFileWithProfiles",
      sessionId,
      input: input.slice(),
      filename,
      decisions: JSON.stringify(modelDecisions(decisions)),
      catalog: ref,
      selection: JSON.stringify(selection),
      options: JSON.stringify(options),
    }));
  }

  /** Loads several named model files through the multipart batch path. */
  createPlaterSessionFromModelFiles(files: readonly StlFile[], choices: StlImportOptions): Promise<PlaterSession> {
    return this.#openSession((sessionId) => ({
      kind: "platerCreateFromModelFiles",
      sessionId,
      ...stlBatchPayload(files, choices),
    }));
  }

  /** Loads several named model files onto the selected printer's bed. */
  createPlaterSessionFromModelFilesWithProfiles(
    files: readonly StlFile[],
    choices: StlImportOptions,
    catalog: string | PresetCatalog,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
  ): Promise<PlaterSession> {
    const ref = typeof catalog === "string" ? catalog : catalog.workerId;
    return this.#openSession((sessionId) => ({
      kind: "platerCreateFromModelFilesWithProfiles",
      sessionId,
      ...stlBatchPayload(files, choices),
      catalog: ref,
      selection: JSON.stringify(selection),
      options: JSON.stringify(options),
    }));
  }

  /**
   * Slices one plate of a 3MF project (first plate when omitted). `overrides`
   * are user edits applied over the project config, by option key: a
   * `ConfigOption::serialize()` string from `encodeConfigValues`, or one string
   * per element of a vector option. Rejects an unknown key or invalid value.
   */
  sliceProject(
    input: Uint8Array,
    plate?: number,
    overrides: Record<string, string | string[]> = {},
    options?: DirectProjectSliceOptions,
  ): Promise<SliceResult> {
    const plugin = options?.gcodePlugin;
    return this.#client.call({
      kind: "sliceProject",
      input: input.slice(),
      plate,
      overrides: JSON.stringify(overrides),
      catalog: options?.catalogJson,
      plugin: plugin && { wasm: plugin.wasm.slice(), declarationJson: plugin.declarationJson },
      jsPlugin: options?.jsGCodePlugin,
    });
  }

  /** Opens a resident direct-project session for one project, plate and catalog snapshot. */
  async openProjectSliceSession(
    input: Uint8Array,
    plate?: number,
    options?: Pick<DirectProjectSliceOptions, "catalogJson">,
  ): Promise<ProjectSliceSession> {
    const sessionId = this.#nextSessionId++;
    await this.#client.call({
      kind: "projectSessionOpen",
      sessionId,
      input: input.slice(),
      plate,
      catalogJson: options?.catalogJson,
    });
    return new ProjectSliceSession(<T>(body: RequestBody) => this.#client.call<T>(body), sessionId);
  }

  /**
   * Slices a model with selected OrcaSlicer presets, like the OrcaSlicer CLI's
   * `--load-settings` / `--load-filaments`. `filename` is the model's file name
   * (`File.name`); it names STL objects. `catalogJson` is the preset catalog
   * `{"vendors": [...], "imports": [...]}`; the engine resolves inheritance and
   * composes the config. Serialize a large catalog once and reuse the string.
   */
  validateWithProfiles(
    input: Uint8Array,
    filename: string,
    catalogJson: string,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
    allowMixTemp = false,
  ): Promise<ValidationOutcome> {
    return this.#client.call({
      kind: "validateWithProfiles",
      ...profilePayload(input, filename, catalogJson, selection, { ...options, allow_mix_temp: allowMixTemp }),
    });
  }

  sliceWithProfiles(
    input: Uint8Array,
    filename: string,
    catalogJson: string,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
  ): Promise<SliceResult> {
    return this.#client.call({
      kind: "sliceWithProfiles",
      ...profilePayload(input, filename, catalogJson, selection, options),
    });
  }

  /**
   * The scene `sliceWithProfiles` slices for the same arguments: the model
   * loaded with the selected presets and placed as `options.placement` asks
   * (an STL centered on the selected printer's bed), with the composed
   * config as `settings`. Rejects as `sliceWithProfiles` does.
   */
  placementScene(
    input: Uint8Array,
    filename: string,
    catalogJson: string,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
  ): Promise<Scene> {
    return this.#client.call({
      kind: "placementScene",
      ...profilePayload(input, filename, catalogJson, selection, options),
    });
  }

  /**
   * The config `sliceWithProfiles` slices with for the same arguments: the
   * selected presets composed over the input (`PresetBundle::full_config`) with
   * `options.overrides` applied, as one option map in the stored form of
   * `Scene.settings`. Rejects as `sliceWithProfiles` does on a bad catalog,
   * selection or override.
   */
  profileSettings(
    input: Uint8Array,
    filename: string,
    catalogJson: string,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
  ): Promise<OptionMap> {
    return this.#client.call({
      kind: "profileSettings",
      ...profilePayload(input, filename, catalogJson, selection, options),
    });
  }

  /**
   * Reads the presets of an OrcaSlicer preset JSON or an `.orca_printer` /
   * `.orca_filament` / `.orca_bundle` archive (`PresetBundle::import_presets`).
   * Add the result to the catalog's `imports`.
   */
  parsePresetBundle(input: Uint8Array, filename: string): Promise<ParsedPresetBundle> {
    return this.#client.call({ kind: "parsePresetBundle", input: input.slice(), filename });
  }

  /**
   * Imports a batch of config files (`PresetBundle::import_presets`): skips
   * unreadable or invalid files and returns the imported count used by the
   * `Import result` dialog.
   */
  parsePresetImport(inputs: Uint8Array[], names: string[]): Promise<PresetImportResult> {
    return this.#client.call({
      kind: "parsePresetImport",
      inputs: inputs.map((input) => input.slice()),
      names,
    });
  }

  /**
   * The setup guide's printer models (`VendorProfile::PrinterModel`) of vendor envelopes
   * `[{id, index, files}]` as JSON bytes, such as `loadPrinterModels()` of `@ares-slicer/profiles`.
   */
  guideModels(vendorsJson: Uint8Array): Promise<GuideModel[]> {
    return this.#client.call({ kind: "guideModels", input: vendorsJson.slice() });
  }

  /** An empty preset catalog in the worker; add vendors and imports, then filter. */
  async createPresetCatalog(): Promise<PresetCatalog> {
    await this.#client.ready();
    const catalogId = this.#nextCatalogId++;
    await this.#client.send({ kind: "catalogCreate", catalogId });
    return new PresetCatalog((body) => this.#client.send(body), catalogId);
  }

  /** Imports with Native LoadStrategy bits; `currentCatalog` can supplement the geometry fallback. */
  async importThreeMf(
    input: Uint8Array,
    filename: string,
    strategy: number,
    catalog: string | PresetCatalog,
    selection: ProfileSelection | null,
    options: ProfileSliceOptions = { seed: 0 },
    currentCatalog?: string,
  ): Promise<{ session: PlaterSession; info: ThreeMfImportInfo }> {
    await this.#client.ready();
    const sessionId = this.#nextSessionId++;
    const info = (await this.#client.send({
      kind: "importThreeMf",
      sessionId,
      input: input.slice(),
      filename,
      strategy,
      catalog: typeof catalog === "string" ? catalog : catalog.workerId,
      currentCatalog,
      selection: JSON.stringify(selection ?? { from_project: true }),
      options: JSON.stringify({ ...options, seed: options.seed ?? 0 }),
    })) as ThreeMfImportInfo;
    const session = this.#newSession(sessionId);
    return { session, info };
  }

  /**
   * Loads a 3MF project into an editable plater session in the worker
   * (`PartPlateList::load_from_3mf_structure`). `filename` names the file for preset slicing.
   * Rejects as `loadScene` does on a bad project.
   */
  createPlaterSession(input: Uint8Array, filename: string): Promise<PlaterSession> {
    return this.#openSession((sessionId) => ({ kind: "platerCreate", sessionId, input: input.slice(), filename }));
  }

  /**
   * Loads a model with selected presets into an editable plater session, the bed and plates from
   * the composed config: an STL lands on the bed centre as on an empty plate when
   * `options.placement` is "center" (`Plater::priv::load_model_objects`). Arguments and
   * rejections are those of `sliceWithProfiles`.
   */
  createPlaterSessionWithProfiles(
    input: Uint8Array,
    filename: string,
    catalog: string | PresetCatalog,
    selection: ProfileSelection | ProjectPresetSelection,
    options: ProfileSliceOptions,
  ): Promise<PlaterSession> {
    const ref = typeof catalog === "string" ? catalog : catalog.workerId;
    return this.#openSession((sessionId) => ({
      kind: "platerCreateWithProfiles",
      sessionId,
      ...profilePayload(input, filename, ref, selection, options),
    }));
  }

  /** Starts `Plater::calib_temp`: prepared tower bytes with active calibration params. */
  createTemperatureCalibrationSession(
    input: Uint8Array,
    filename: string,
    catalog: string | PresetCatalog,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
    start: number,
    end: number,
    resize: boolean,
    testModel = 0,
  ): Promise<PlaterSession> {
    const ref = typeof catalog === "string" ? catalog : catalog.workerId;
    return this.#openSession((sessionId) => ({
      kind: "platerCreateTemperatureCalibration",
      sessionId,
      ...profilePayload(input, filename, ref, selection, options),
      start,
      end,
      resize,
      testModel,
    }));
  }

  /** Starts `Plater::calib_pa` PA Tower/Line/Pattern: prepared bytes with active calibration params. */
  createPressureAdvanceCalibrationSession(
    input: Uint8Array,
    filename: string,
    catalog: string | PresetCatalog,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
    start: number,
    end: number,
    step: number,
    mode: "tower" | "line" | "pattern",
    printNumbers: boolean,
    accelerations: number[],
    speeds: number[],
  ): Promise<PlaterSession> {
    const ref = typeof catalog === "string" ? catalog : catalog.workerId;
    return this.#openSession((sessionId) => ({
      kind: "platerCreatePressureAdvanceCalibration",
      sessionId,
      ...profilePayload(input, filename, ref, selection, options),
      start,
      end,
      step,
      mode,
      printNumbers,
      accelerations,
      speeds,
    }));
  }

  /** Starts `Plater::calib_flowrate`: prepared flow-rate model bytes with its preset edits. */
  createFlowRateCalibrationSession(
    input: Uint8Array,
    filename: string,
    catalog: string | PresetCatalog,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
    linear: boolean,
    pass: number,
    pattern: "archimedean" | "monotonic",
  ): Promise<PlaterSession> {
    const ref = typeof catalog === "string" ? catalog : catalog.workerId;
    return this.#openSession((sessionId) => ({
      kind: "platerCreateFlowRateCalibration",
      sessionId,
      ...profilePayload(input, filename, ref, selection, options),
      linear,
      pass,
      pattern,
    }));
  }

  /** Starts `Plater::calib_retraction`: prepared retraction tower bytes with its preset edits. */
  createRetractionCalibrationSession(
    input: Uint8Array,
    filename: string,
    catalog: string | PresetCatalog,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
    start: number,
    end: number,
    step: number,
  ): Promise<PlaterSession> {
    const ref = typeof catalog === "string" ? catalog : catalog.workerId;
    return this.#openSession((sessionId) => ({
      kind: "platerCreateRetractionCalibration",
      sessionId,
      ...profilePayload(input, filename, ref, selection, options),
      start,
      end,
      step,
    }));
  }

  /** Starts `Plater::calib_max_vol_speed`: prepared max-flow tower bytes with its preset edits. */
  createMaxFlowCalibrationSession(
    input: Uint8Array,
    filename: string,
    catalog: string | PresetCatalog,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
    start: number,
    end: number,
    step: number,
  ): Promise<PlaterSession> {
    const ref = typeof catalog === "string" ? catalog : catalog.workerId;
    return this.#openSession((sessionId) => ({
      kind: "platerCreateMaxFlowCalibration",
      sessionId,
      ...profilePayload(input, filename, ref, selection, options),
      start,
      end,
      step,
    }));
  }

  createVfaCalibrationSession(
    input: Uint8Array,
    filename: string,
    catalog: string | PresetCatalog,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
    start: number,
    end: number,
    step: number,
    vfaLayerHeight: number,
    resize: boolean,
  ): Promise<PlaterSession> {
    const ref = typeof catalog === "string" ? catalog : catalog.workerId;
    return this.#openSession((sessionId) => ({
      kind: "platerCreateVfaCalibration",
      sessionId,
      ...profilePayload(input, filename, ref, selection, options),
      start,
      end,
      step,
      vfaLayerHeight,
      resize,
    }));
  }

  createInputShapingCalibrationSession(
    input: Uint8Array,
    filename: string,
    catalog: string | PresetCatalog,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
    params: import("./calibrationProtocol.js").InputShapingCalibrationParams,
  ): Promise<PlaterSession> {
    const ref = typeof catalog === "string" ? catalog : catalog.workerId;
    return this.#openSession((sessionId) => ({
      kind: "platerCreateInputShapingCalibration",
      sessionId,
      ...profilePayload(input, filename, ref, selection, options),
      ...params,
    }));
  }

  createCorneringCalibrationSession(
    input: Uint8Array,
    filename: string,
    catalog: string | PresetCatalog,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
    params: import("./calibrationProtocol.js").CorneringCalibrationParams,
  ): Promise<PlaterSession> {
    const ref = typeof catalog === "string" ? catalog : catalog.workerId;
    return this.#openSession((sessionId) => ({
      kind: "platerCreateCorneringCalibration",
      sessionId,
      ...profilePayload(input, filename, ref, selection, options),
      ...params,
    }));
  }

  /** Loads every named STL through the core's multipart load policy. */
  createPlaterSessionFromStlFiles(files: readonly StlFile[], choices: StlImportOptions): Promise<PlaterSession> {
    return this.#openSession((sessionId) => ({
      kind: "platerCreateFromStlFiles",
      sessionId,
      ...stlBatchPayload(files, choices),
    }));
  }

  /** Loads the complete STL batch onto the selected printer's bed. */
  createPlaterSessionFromStlFilesWithProfiles(
    files: readonly StlFile[],
    choices: StlImportOptions,
    catalog: string | PresetCatalog,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
  ): Promise<PlaterSession> {
    const ref = typeof catalog === "string" ? catalog : catalog.workerId;
    return this.#openSession((sessionId) => ({
      kind: "platerCreateFromStlFilesWithProfiles",
      sessionId,
      ...stlBatchPayload(files, choices),
      catalog: ref,
      selection: JSON.stringify(selection),
      options: JSON.stringify(options),
    }));
  }

  /** Loads a STEP CAD file with tessellation options (`Model::read_from_step`). */
  createPlaterSessionFromStep(
    input: Uint8Array,
    filename: string,
    cadOptions: CadImportOptions,
  ): Promise<PlaterSession> {
    return this.#openSession((sessionId) => ({
      kind: "platerCreateFromStep",
      sessionId,
      input: input.slice(),
      stepImport: JSON.stringify({ filename, ...cadOptions }),
    }));
  }

  /** Loads a STEP CAD file with tessellation options onto the selected printer's bed. */
  createPlaterSessionFromStepWithProfiles(
    input: Uint8Array,
    filename: string,
    cadOptions: CadImportOptions,
    catalog: string | PresetCatalog,
    selection: ProfileSelection,
    options: ProfileSliceOptions,
  ): Promise<PlaterSession> {
    const ref = typeof catalog === "string" ? catalog : catalog.workerId;
    return this.#openSession((sessionId) => ({
      kind: "platerCreateFromStepWithProfiles",
      sessionId,
      input: input.slice(),
      stepImport: JSON.stringify({ filename, ...cadOptions }),
      catalog: ref,
      selection: JSON.stringify(selection),
      options: JSON.stringify(options),
    }));
  }

  /**
   * Selectable processes and filaments of the catalog compatible with the
   * `printer` preset, and filaments also with the `process` preset when given
   * (`Preset::is_compatible_with_printer` / `is_compatible_with_print`).
   * `catalogJson` is the same catalog string `sliceWithProfiles` takes.
   * Rejects when a selected preset or one of its parents is not in the catalog.
   */
  filterCompatiblePresets(catalogJson: string, printer: string, process?: string): Promise<CompatiblePresets> {
    return this.#client.call({ kind: "filterCompatiblePresets", catalog: catalogJson, printer, process });
  }

  /**
   * Loads the presets of `catalog` (the `sliceWithProfiles` catalog string or a worker
   * `PresetCatalog` handle) once, as OrcaSlicer loads its `PresetBundle` at startup and after the
   * wizard; a later project load with the same catalog reuses them.
   */
  async loadPresetBundle(catalog: string | PresetCatalog): Promise<void> {
    await this.#client.call({
      kind: "loadPresetBundle",
      catalog: typeof catalog === "string" ? catalog : catalog.workerId,
    });
  }

  /**
   * The print-job `.gcode.3mf` of plate 1 of a saved single-plate project (the bytes
   * `saveProjectWithProfiles` returns), as OrcaSlicer `Plater::send_gcode` writes it:
   * the current sliced G-code without the model. `filename` is the project file name.
   */
  exportPlateSlicedFile(project: Uint8Array, filename: string, gcode: Uint8Array): Promise<Uint8Array> {
    return this.#client.call({ kind: "exportPlateSlicedFile", input: project.slice(), filename, gcode: gcode.slice() });
  }

  /** Slices an STL model with Ares slice options. */
  sliceStl(input: Uint8Array, options: Record<string, unknown> = {}): Promise<SliceResult> {
    return this.#client.call({ kind: "sliceStl", input: input.slice(), options: JSON.stringify(options) });
  }

  terminate(): void {
    this.#client.terminate();
  }

  #newSession(sessionId: number): PlaterSession {
    return new PlaterSession(
      (body, onStatus) => this.#client.send(body, onStatus),
      sessionId,
      this.readGlobalProcessOverrides,
    );
  }

  async #openSession(create: (sessionId: number) => RequestBody): Promise<PlaterSession> {
    await this.#client.ready();
    const sessionId = this.#nextSessionId++;
    await this.#client.send(create(sessionId));
    return this.#newSession(sessionId);
  }
}
