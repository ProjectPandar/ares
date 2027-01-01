import { shortcutHost } from "../shortcuts/host";

async function appState() {
  return (await import("../state/store")).useApp.getState();
}

function selectedObjectIndex(state: Awaited<ReturnType<typeof appState>>) {
  const first = state.filamentSelection[0];
  const id = first?.object ?? state.selectedObject;
  if (id === null || id === undefined || !state.scene) return null;
  const object = state.scene.objects.findIndex((candidate) => candidate.id === id);
  return object < 0 ? null : object;
}

export const speedDialRuns = {
  async sliceAndPreview() {
    const [{ slicePlate }, { router }] = await Promise.all([import("../state/actions"), import("../router")]);
    void slicePlate();
    void router.navigate({ to: "/preview" });
  },
  loadProject: () => shortcutHost().openProjectDialog?.(),
  saveProject: async () => {
    const { saveProject } = await import("../state/saveProject");
    void saveProject();
  },
  saveProjectAs: async () => {
    const { promptSaveProjectAs } = await import("../state/saveProject");
    void promptSaveProjectAs();
  },
  openPreferences: () => shortcutHost().openPreferences?.(),
  openShortcuts: () => shortcutHost().openShortcuts?.(),
  openAbout: () => shortcutHost().openAbout?.(),
  openSetupWizard: async () => {
    const { useApp } = await import("../state/store");
    useApp.setState({ wizard: "first-run" });
  },
  async setMode(mode: "simple" | "advanced" | "expert") {
    const { setMode } = await import("../state/appearance");
    setMode(mode);
  },
  exportGcode: async () => {
    const { exportGcode } = await import("../state/gcodeExport");
    exportGcode();
  },
  exportStl: async () => {
    const { exportStl } = await import("../state/exports");
    const state = await appState();
    void exportStl(null, false, state.filamentSelection);
  },
  exportStlMulti: async () => {
    const { exportStl } = await import("../state/exports");
    const state = await appState();
    void exportStl(null, true, state.filamentSelection);
  },
  export3mf: async () => {
    const { exportGeneric3mf } = await import("../state/exports");
    void exportGeneric3mf();
  },
  exportSliced: async () => {
    const { exportSlicedFile } = await import("../state/exports");
    void exportSlicedFile(false);
  },
  exportAllSliced: async () => {
    const { exportSlicedFile } = await import("../state/exports");
    void exportSlicedFile(true);
  },
  exportToolpathsObj: async () => {
    const { exportToolpathsObj } = await import("../state/toolpathExport");
    void exportToolpathsObj();
  },
  view: (preset: "plate" | "top" | "bottom" | "front" | "rear" | "left" | "right" | "iso") =>
    shortcutHost().setView?.(preset),
  fitBed: () => shortcutHost().fitBed?.(),
  async addPrimitive(shape: "Cube" | "Cylinder" | "Sphere" | "Cone" | "Disc" | "Torus") {
    const { addPrimitive } = await import("../state/primitiveSize");
    void addPrimitive(shape);
  },
  async deleteSelected() {
    const { deleteSelection } = await import("../state/clipboard");
    void deleteSelection();
  },
  async deleteAll() {
    const { deleteAllObjects } = await import("../state/plates");
    void deleteAllObjects();
  },
  async mirror(axis: 0 | 1 | 2) {
    const state = await appState();
    const index = selectedObjectIndex(state);
    if (index === null) return;
    const { mirrorInstance } = await import("../state/plates");
    void mirrorInstance({ object: index, instance: 0 }, axis);
  },
  async splitObjects() {
    const state = await appState();
    const index = selectedObjectIndex(state);
    if (index === null) return;
    const { splitToObjects } = await import("../state/platerOps");
    void splitToObjects(index);
  },
  async splitParts() {
    const state = await appState();
    const index = selectedObjectIndex(state);
    if (index === null) return;
    const { splitToParts } = await import("../state/platerOps");
    const volume = state.filamentSelection[0]?.volume ?? 0;
    void splitToParts(index, volume);
  },
  async center() {
    const state = await appState();
    const index = selectedObjectIndex(state);
    if (index === null) return;
    const { centerObjects } = await import("../state/plates");
    void centerObjects([index]);
  },
  async drop() {
    const state = await appState();
    const { selectedInstanceKeys } = await import("../state/clipboard");
    const keys = selectedInstanceKeys(state);
    if (!keys.length) return;
    const { dropObjects } = await import("../state/plates");
    void dropObjects(keys);
  },
  async fitVolume() {
    const state = await appState();
    const index = selectedObjectIndex(state);
    if (index === null) return;
    const { scaleToFit } = await import("../state/plates");
    const instance = state.filamentSelection[0]?.instance ?? state.selectedInstance ?? 0;
    void scaleToFit({ object: index, instance });
  },
  async instances(more: boolean) {
    const state = await appState();
    const index = selectedObjectIndex(state);
    if (index === null) return;
    const { changeInstances } = await import("../state/plates");
    void changeInstances(index, more);
  },
  async arrange() {
    const { arrange } = await import("../state/arrange");
    void arrange();
  },
  async orient() {
    const { autoOrient } = await import("../state/plates");
    void autoOrient();
  },
  async addPlate() {
    const { addPlate } = await import("../state/plates");
    void addPlate();
  },
  async duplicatePlate() {
    const { duplicatePlate } = await import("../state/plates");
    void duplicatePlate();
  },
  async deletePlate() {
    const state = await appState();
    const { deletePlate } = await import("../state/plates");
    void deletePlate(state.currentPlate);
  },
  async renamePlate() {
    const state = await appState();
    const { useApp } = await import("../state/store");
    useApp.setState({
      plateNameDialog: {
        plate: state.currentPlate,
        name: state.scene?.plates[state.currentPlate]?.name ?? "",
      },
    });
  },
  async togglePlateLock() {
    const state = await appState();
    const plate = state.scene?.plates[state.currentPlate];
    if (!plate) return;
    const { lockPlate } = await import("../state/plates");
    void lockPlate(state.currentPlate, !plate.locked);
  },
  async gotoPlate() {
    const { selectPlate } = await import("../state/plates");
    void selectPlate(0);
  },
  openImport: () => shortcutHost().openImportDialog?.(),
  openZipImport: () => document.querySelector<HTMLInputElement>('[data-testid="zip-import-input"]')?.click(),
  openConfigImport: () => document.querySelector<HTMLInputElement>('[data-testid="preset-import-input"]')?.click(),
};
