import { useEffect, useRef, useState } from "react";
import { PREVIEW_VIEW_TYPE_CHOICES } from "../preview/viewTypes";
import { setTheme } from "../state/actions";
import { pruneRecentProjects } from "../state/recentFiles";
import { saveConfig, storedConfig } from "../state/persistence";
import { setPreference, setUseInches } from "../state/preferenceActions";
import { setGcodeWindow } from "../state/previewActions";
import { useApp } from "../state/store";
import {
  parseDeflection,
  savedStepImportOptions,
  saveStepImportDefaults,
  STEP_ANGLE_MAX,
  STEP_ANGLE_MIN,
  STEP_ANGLE_STEP,
  STEP_LINEAR_MAX,
  STEP_LINEAR_MIN,
  STEP_LINEAR_STEP,
} from "../state/stepImport";
import { ClearChoices } from "./ClearChoices";
import { DialogHeader } from "./DialogHeader";

type Tab = "general" | "control" | "graphics";
const TABS: [Tab, string][] = [
  ["general", "General"],
  ["control", "Control"],
  ["graphics", "Graphics"],
];

/**
 * PreferencesDialog (Preferences.cpp:1695 `create_items`): the pages and groups of the 2.5.5 dialog, with only
 * the values the browser stores or has wired. Every control writes `StoredConfig` at once, as AppConfig does.
 */
export function PreferencesDialog({
  onClose,
  initialTab = "general",
  onShortcuts,
}: {
  onClose: () => void;
  initialTab?: Tab;
  onShortcuts?: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [tab, setTab] = useState<Tab>(initialTab);
  const theme = useApp((state) => state.theme);
  const gcodeWindow = useApp((state) => state.gcodeWindow);
  const preferences = useApp((state) => state.preferences);
  const useInches = useApp((state) => state.useInches);
  const [orbitText, setOrbitText] = useState(preferences.cameraOrbitMult);
  const [autoSliceDelayText, setAutoSliceDelayText] = useState(String(preferences.autoSliceChangeDelaySeconds));
  const [primitiveDialog, setPrimitiveDialog] = useState(storedConfig.enablePrimitiveSizeDialog !== false);
  const [maxRecentText, setMaxRecentText] = useState(String(preferences.maxRecentCount));
  const [drcBitsText, setDrcBitsText] = useState(String(preferences.drcBits));
  const [step, setStep] = useState(savedStepImportOptions);
  const [stepText, setStepText] = useState(() => ({
    linear: String(savedStepImportOptions().linearDeflection),
    angle: String(savedStepImportOptions().angleDeflection),
  }));

  useEffect(() => dialog.current!.showModal(), []);

  const editStepText = (key: "linear" | "angle", text: string) => {
    setStepText((current) => ({ ...current, [key]: text }));
    const value =
      key === "linear"
        ? parseDeflection(text, STEP_LINEAR_MIN, STEP_LINEAR_MAX)
        : parseDeflection(text, STEP_ANGLE_MIN, STEP_ANGLE_MAX);
    if (value === null) return;
    const next = { ...step, [key === "linear" ? "linearDeflection" : "angleDeflection"]: value };
    setStep(next);
    saveStepImportDefaults(next);
  };
  const resetStepText = (key: "linear" | "angle") => {
    const saved = savedStepImportOptions();
    setStepText((current) => ({
      ...current,
      [key]: String(key === "linear" ? saved.linearDeflection : saved.angleDeflection),
    }));
  };
  const commitOrbit = () => {
    const parsed = Number(orbitText);
    if (!Number.isFinite(parsed)) {
      setOrbitText(preferences.cameraOrbitMult);
      return;
    }
    const text = Math.min(2, Math.max(0.05, parsed)).toFixed(2);
    setOrbitText(text);
    setPreference({ cameraOrbitMult: text });
  };

  const editDrcBits = (text: string) => {
    setDrcBitsText(text);
    const bits = Number(text);
    if (text.trim() !== "" && Number.isInteger(bits) && (bits === 0 || (bits >= 8 && bits <= 30)))
      setPreference({ drcBits: bits });
  };

  const commitDrcBits = () => {
    const text = drcBitsText.trim();
    const parsed = /^[+-]?\d+$/.test(text) ? Number(text) : null;
    if (parsed === null) {
      setDrcBitsText(String(preferences.drcBits));
      return;
    }
    const bits = parsed === 0 ? 0 : Math.min(30, Math.max(8, parsed));
    setDrcBitsText(String(bits));
    setPreference({ drcBits: bits });
  };

  const commitMaxRecent = () => {
    const text = maxRecentText.trim();
    if (!/^[+-]?\d+$/.test(text)) {
      setMaxRecentText(String(preferences.maxRecentCount));
      return;
    }
    const count = Math.min(999, Math.max(0, Number(text)));
    setMaxRecentText(String(count));
    setPreference({ maxRecentCount: count });
    void pruneRecentProjects(count);
  };

  const commitAutoSliceDelay = () => {
    const parsed = Number(autoSliceDelayText.trim());
    const seconds = Number.isInteger(parsed) && parsed >= 0 ? Math.min(parsed, 2_147_483) : 0;
    setAutoSliceDelayText(String(seconds));
    setPreference({ autoSliceChangeDelaySeconds: seconds });
  };

  return (
    <dialog ref={dialog} className="dialog preferences-dialog" aria-labelledby="preferences-title" onClose={onClose}>
      <DialogHeader id="preferences-title" title="Preferences" close={() => dialog.current!.close()} />
      <div className="dialog-body preferences-body">
        <div role="tablist" aria-label="Preferences pages" className="preferences-tabs">
          {TABS.map(([id, label]) => (
            <button
              key={id}
              type="button"
              role="tab"
              id={`preferences-${id}-tab`}
              aria-selected={tab === id}
              aria-controls={`preferences-${id}-panel`}
              className={tab === id ? "preferences-tab active" : "preferences-tab"}
              onClick={() => setTab(id)}
            >
              {label}
            </button>
          ))}
        </div>
        <div
          role="tabpanel"
          id={`preferences-${tab}-panel`}
          aria-labelledby={`preferences-${tab}-tab`}
          className="preferences-page"
        >
          {tab === "general" && (
            <>
              <section className="preferences-group">
                <h2>Settings</h2>
                <label className="field">
                  <span>Units</span>
                  <select
                    aria-label="Units"
                    value={useInches ? "1" : "0"}
                    onChange={(event) => setUseInches(event.target.value === "1")}
                  >
                    <option value="0">Metric (mm, g)</option>
                    <option value="1">Imperial (in, oz)</option>
                  </select>
                </label>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={theme === "dark"}
                    onChange={(event) => setTheme(event.target.checked ? "dark" : "light")}
                  />
                  <span>Enable dark Mode</span>
                </label>
              </section>
              <section className="preferences-group">
                <h2>Project</h2>
                <label className="field">
                  <span>Load behavior</span>
                  <select
                    aria-label="Load behavior"
                    title="Should printer/filament/process settings be loaded when opening a 3MF file?"
                    value={preferences.projectLoadBehaviour}
                    onChange={(event) =>
                      setPreference({
                        projectLoadBehaviour: event.target.value as typeof preferences.projectLoadBehaviour,
                      })
                    }
                  >
                    <option value="load_all">Load All</option>
                    <option value="ask_when_relevant">Ask When Relevant</option>
                    <option value="always_ask">Always Ask</option>
                    <option value="load_geometry_only">Load Geometry Only</option>
                  </select>
                </label>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={preferences.noWarnWhenModifiedGcodes}
                    onChange={(event) => setPreference({ noWarnWhenModifiedGcodes: event.target.checked })}
                  />
                  <span>Don't warn when loading 3MF with modified G-code</span>
                </label>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={preferences.enableStepMeshSetting}
                    onChange={(event) => setPreference({ enableStepMeshSetting: event.target.checked })}
                  />
                  <span>Show options when importing STEP file</span>
                </label>
                <label className="field">
                  <span>STEP importing: linear deflection</span>
                  <div className="preferences-number">
                    <input
                      type="number"
                      aria-label="STEP importing: linear deflection"
                      min={STEP_LINEAR_MIN}
                      max={STEP_LINEAR_MAX}
                      step={STEP_LINEAR_STEP}
                      value={stepText.linear}
                      onChange={(event) => editStepText("linear", event.target.value)}
                      onBlur={() => resetStepText("linear")}
                    />
                    <span className="muted">mm</span>
                  </div>
                </label>
                <label className="field">
                  <span>STEP importing: angle deflection</span>
                  <input
                    type="number"
                    aria-label="STEP importing: angle deflection"
                    min={STEP_ANGLE_MIN}
                    max={STEP_ANGLE_MAX}
                    step={STEP_ANGLE_STEP}
                    value={stepText.angle}
                    onChange={(event) => editStepText("angle", event.target.value)}
                    onBlur={() => resetStepText("angle")}
                  />
                </label>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={step.splitCompound}
                    onChange={(event) => {
                      const next = { ...step, splitCompound: event.target.checked };
                      setStep(next);
                      saveStepImportDefaults(next);
                    }}
                  />
                  <span>STEP importing: Split into multiple objects</span>
                </label>
                <label className="field">
                  <span>Quality level for Draco export</span>
                  <div className="preferences-number">
                    <input
                      type="text"
                      inputMode="numeric"
                      aria-label="Quality level for Draco export"
                      title="Controls the quantization bit depth used when compressing the mesh to Draco format. 0 = lossless compression (geometry is preserved at full precision). Valid lossy values range from 8 to 30."
                      value={drcBitsText}
                      onChange={(event) => editDrcBits(event.target.value)}
                      onBlur={commitDrcBits}
                      onKeyDown={(event) => {
                        if (event.key === "Enter") commitDrcBits();
                      }}
                    />
                    <span className="muted">bits</span>
                  </div>
                </label>
                <label className="field">
                  <span>Maximum recent files</span>
                  <input
                    type="text"
                    inputMode="numeric"
                    aria-label="Maximum recent files"
                    title="Maximum count of recent files"
                    value={maxRecentText}
                    onChange={(event) => setMaxRecentText(event.target.value)}
                    onBlur={() => commitMaxRecent()}
                    onKeyDown={(event) => {
                      if (event.key === "Enter") commitMaxRecent();
                    }}
                  />
                </label>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={preferences.recentModels}
                    onChange={(event) => setPreference({ recentModels: event.target.checked })}
                  />
                  <span>Add STL/STEP files to recent files list</span>
                </label>
              </section>
              <section className="preferences-group">
                <h2>Preset</h2>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={preferences.rememberPrinterConfig}
                    onChange={(event) => setPreference({ rememberPrinterConfig: event.target.checked })}
                  />
                  <span>Remember printer configuration</span>
                </label>
                <label className="field">
                  <span>Group user filament presets</span>
                  <select
                    aria-label="Group user filament presets"
                    value={preferences.groupFilamentPresets}
                    onChange={(event) =>
                      setPreference({ groupFilamentPresets: event.target.value as "0" | "1" | "2" | "3" })
                    }
                  >
                    <option value="0">All</option>
                    <option value="1">None</option>
                    <option value="2">By type</option>
                    <option value="3">By vendor</option>
                  </select>
                </label>
              </section>
            </>
          )}
          {tab === "control" && (
            <>
              <section className="preferences-group">
                <h2>Behavior</h2>
                <label className="field">
                  <span>Auto flush after changing...</span>
                  <select
                    aria-label="Auto flush after changing..."
                    title="Auto calculate flushing volumes when selected values changed"
                    value={preferences.autoCalculateFlush}
                    onChange={(event) =>
                      setPreference({ autoCalculateFlush: event.target.value as typeof preferences.autoCalculateFlush })
                    }
                  >
                    <option value="all">All</option>
                    <option value="color change">Color</option>
                    <option value="disabled">None</option>
                  </select>
                </label>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={preferences.autoArrange}
                    onChange={(event) => setPreference({ autoArrange: event.target.checked })}
                  />
                  <span>Auto arrange plate after cloning</span>
                </label>
                <label className="check">
                  <input
                    type="checkbox"
                    title="If enabled, a dialog asks for the dimensions of a primitive shape before it is added."
                    checked={primitiveDialog}
                    onChange={(event) => {
                      setPrimitiveDialog(event.target.checked);
                      saveConfig({ enablePrimitiveSizeDialog: event.target.checked });
                    }}
                  />
                  <span>Show options when adding a primitive</span>
                </label>
              </section>
              <section className="preferences-group">
                <h2>Slicing</h2>
                <div className="field">
                  <span>Auto slice after changes</span>
                  <div className="preferences-number">
                    <input
                      type="checkbox"
                      aria-label="Auto slice after changes"
                      title="If enabled, OrcaSlicer will re-slice automatically whenever slicing-related settings change."
                      checked={preferences.autoSliceAfterChange}
                      onChange={(event) => setPreference({ autoSliceAfterChange: event.target.checked })}
                    />
                    <input
                      type="text"
                      inputMode="numeric"
                      aria-label="Auto slice change delay in seconds"
                      title="Delay in seconds before auto slicing starts, allowing multiple edits to be grouped. Use 0 to slice immediately."
                      disabled={!preferences.autoSliceAfterChange}
                      value={autoSliceDelayText}
                      onChange={(event) => setAutoSliceDelayText(event.target.value)}
                      onBlur={() => commitAutoSliceDelay()}
                      onKeyDown={(event) => {
                        if (event.key === "Enter") commitAutoSliceDelay();
                      }}
                    />
                    <span className="muted">sec</span>
                  </div>
                </div>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={preferences.enableHighLowTempMixedPrinting}
                    onChange={(event) => setPreference({ enableHighLowTempMixedPrinting: event.target.checked })}
                  />
                  <span>Remove mixed temperature restriction</span>
                </label>
                <label className="check">
                  <input
                    type="checkbox"
                    title="If enabled, OrcaSlicer will remember the last selected option in the print button's dropdown (e.g. Print, Export plate sliced file, Export G-code file) and use it as the default on next startup."
                    checked={preferences.rememberPrintAction}
                    onChange={(event) => setPreference({ rememberPrintAction: event.target.checked })}
                  />
                  <span>Remember last print action</span>
                </label>
              </section>
              <section className="preferences-group">
                <h2>Camera</h2>
                <label className="field">
                  <span>Camera style</span>
                  <select
                    aria-label="Camera style"
                    title="Select camera navigation style."
                    value={preferences.cameraNavigationStyle}
                    onChange={(event) => setPreference({ cameraNavigationStyle: event.target.value as "0" | "1" })}
                  >
                    <option value="0">Default</option>
                    <option value="1">Touchpad</option>
                  </select>
                </label>
                <label className="field">
                  <span>Orbit speed multiplier</span>
                  <input
                    type="text"
                    inputMode="decimal"
                    aria-label="Orbit speed multiplier"
                    title="Multiplies the orbit speed for finer or coarser camera movement."
                    value={orbitText}
                    onChange={(event) => setOrbitText(event.target.value)}
                    onBlur={commitOrbit}
                    onKeyDown={(event) => {
                      if (event.key === "Enter") commitOrbit();
                    }}
                  />
                </label>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={preferences.zoomToMouse}
                    onChange={(event) => setPreference({ zoomToMouse: event.target.checked })}
                  />
                  <span>Zoom to mouse position</span>
                </label>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={preferences.useFreeCamera}
                    onChange={(event) => setPreference({ useFreeCamera: event.target.checked })}
                  />
                  <span>Use free camera</span>
                </label>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={preferences.reverseMouseWheelZoom}
                    onChange={(event) => setPreference({ reverseMouseWheelZoom: event.target.checked })}
                  />
                  <span>Reverse mouse zoom</span>
                </label>
                {(
                  [
                    ["Left Mouse Drag", "leftMouseDragAction"],
                    ["Middle Mouse Drag", "middleMouseDragAction"],
                    ["Right Mouse Drag", "rightMouseDragAction"],
                  ] as const
                ).map(([label, key]) => (
                  <label key={key} className="field">
                    <span>{label}</span>
                    <select
                      aria-label={label}
                      value={preferences[key]}
                      onChange={(event) => setPreference({ [key]: Number(event.target.value) as 0 | 1 | 2 })}
                    >
                      <option value={0}>None</option>
                      <option value={1}>Pan</option>
                      <option value={2}>Rotate</option>
                    </select>
                  </label>
                ))}
              </section>
              <section className="preferences-group">
                <h2>Keyboard</h2>
                <div className="field">
                  <span>Keyboard shortcuts</span>
                  <button
                    type="button"
                    className="button"
                    title="Choose the key for each action."
                    onClick={onShortcuts}
                  >
                    Edit…
                  </button>
                </div>
              </section>
              <ClearChoices />
            </>
          )}
          {tab === "graphics" && (
            <>
              <section className="preferences-group">
                <h2>General</h2>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={preferences.smoothNormals}
                    title={
                      'Applies smooth normals to the model.\n\nRequires manual scene reload to take effect (right-click on 3D view → "Reload All").'
                    }
                    onChange={(event) => setPreference({ smoothNormals: event.target.checked })}
                  />
                  <span>Smooth normals</span>
                </label>
              </section>
              <section className="preferences-group">
                <h2>Realistic View</h2>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={preferences.phongShading}
                    title="Uses Phong shading inside realistic view."
                    onChange={(event) => setPreference({ phongShading: event.target.checked })}
                  />
                  <span>Phong shading</span>
                </label>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={preferences.realisticPreview}
                    title={
                      "Also applies realistic view to the Preview canvas, not just Prepare.\nPreview draws the full toolpath geometry, so shadows and SSAO cost considerably more there than on a plain model."
                    }
                    onChange={(event) => setPreference({ realisticPreview: event.target.checked })}
                  />
                  <span>Enable in Preview</span>
                </label>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={preferences.phongSsao}
                    title="Applies SSAO in realistic view."
                    onChange={(event) => setPreference({ phongSsao: event.target.checked })}
                  />
                  <span>SSAO ambient occlusion</span>
                </label>
                <label className="field">
                  <span>Shadows</span>
                  <select
                    aria-label="Shadows"
                    title={
                      "Renders cast shadows on the plate, other objects, and each object onto itself in realistic view.\nStatic: the light stays fixed in the world, so the shadows are only recomputed when the scene changes.\nOrbit: the light turns with the camera, recomputing the shadows every frame the camera moves."
                    }
                    value={preferences.shadows}
                    onChange={(event) => setPreference({ shadows: event.target.value as typeof preferences.shadows })}
                  >
                    <option value="off">Off</option>
                    <option value="static">Static</option>
                    <option value="orbit">Orbit</option>
                  </select>
                </label>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={preferences.realisticGloss}
                    title={
                      "Highlights the toolpaths in Preview as glossy plastic in realistic view.\nOff, a translucent filament is matte and an opaque one keeps the highlight of the plain view."
                    }
                    onChange={(event) => setPreference({ realisticGloss: event.target.checked })}
                  />
                  <span>Glossy toolpaths</span>
                </label>
              </section>
              <section className="preferences-group">
                <h2>Anti-aliasing</h2>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={preferences.fxaaEnabled}
                    title={
                      "Applies Fast Approximate Anti-Aliasing as a screen-space pass.\nUseful for disabling or reducing the MSAA setting to improve performance.\n\nTakes effect immediately."
                    }
                    onChange={(event) => setPreference({ fxaaEnabled: event.target.checked })}
                  />
                  <span>FXAA post-processing</span>
                </label>
              </section>
              <section className="preferences-group">
                <h2>G-code Preview</h2>
                <label className="field">
                  <span>Default view type</span>
                  <select
                    aria-label="Default view type"
                    title="The color scheme the sliced preview opens with."
                    value={preferences.previewDefaultViewType}
                    onChange={(event) => setPreference({ previewDefaultViewType: event.target.value })}
                  >
                    {PREVIEW_VIEW_TYPE_CHOICES.map(({ value, label }) => (
                      <option key={value} value={value}>
                        {label}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={preferences.previewDimPreviousLayers}
                    onChange={(event) => setPreference({ previewDimPreviousLayers: event.target.checked })}
                  />
                  <span>Dim lower layers</span>
                </label>
                <label className="field">
                  <span>Dimmed layer brightness</span>
                  <div className="preferences-number">
                    <input
                      type="number"
                      aria-label="Dimmed layer brightness"
                      min={0}
                      max={99}
                      step={1}
                      disabled={!preferences.previewDimPreviousLayers}
                      value={preferences.previewDimPreviousLayersBrightness}
                      onChange={(event) => {
                        const value = Number(event.target.value);
                        if (Number.isInteger(value) && value >= 0 && value <= 99)
                          setPreference({ previewDimPreviousLayersBrightness: value });
                      }}
                    />
                    <span className="muted">%</span>
                  </div>
                </label>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={preferences.previewTranslucentFilaments}
                    onChange={(event) => setPreference({ previewTranslucentFilaments: event.target.checked })}
                  />
                  <span>Translucent filaments</span>
                </label>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={gcodeWindow}
                    onChange={(event) => setGcodeWindow(event.target.checked)}
                  />
                  <span>Show G-code window</span>
                </label>
              </section>
            </>
          )}
        </div>
      </div>
    </dialog>
  );
}
