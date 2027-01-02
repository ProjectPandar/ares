import { useRouter, useRouterState } from "@tanstack/react-router";
import { type DragEvent, lazy, Suspense, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { cancelPendingImport, importPathFiles, resolvePendingImport } from "../state/loadFiles";
import { useAutoReslice } from "../state/autoReslice";
import { cancelStepImport, resolveStepImport } from "../state/importSession";
import { attachShortcutDispatcher } from "../shortcuts/dispatcher";
import { registerShortcutHost } from "../shortcuts/host";
import { isProjectUpToDate } from "../state/projectDirty";
import { refreshRecentFiles } from "../state/recentFiles";
import { extractDroppedPathFiles } from "./dropEntries";
import { addSvgObject } from "../state/svgText";
import { requestSvgOpen } from "../state/svgController";
import { showToolError } from "../state/toolError";
import { PreparePage } from "../prepare/PreparePage";
import { PreviewPage } from "../preview/PreviewPage";
import { Sidebar } from "../sidebar/Sidebar";
import { PlateGroupingDialog } from "../sidebar/PlateGroupingDialog";
import { FlushingVolumesDialog } from "../sidebar/FlushingVolumesDialog";
import { PlateSettingsDialog } from "../sidebar/PlateSettingsDialog";
import { DevicesPage } from "../devices/DevicesPage";
import { useApp } from "../state/store";
import { usePlacedScene } from "../viewport/usePlacedScene";
import { AboutDialog } from "./AboutDialog";
import { ModelFilePromptDialog } from "./ModelFilePromptDialog";
import { CloudSignInDialog, PrintHostSendDialog } from "./PrintHostDialogs";
import { NoticeDialog } from "./NoticeDialog";
import { ConfirmDialog } from "./ConfirmDialog";
import { UnsavedChangesDialog } from "./UnsavedChangesDialog";
import { EngineCrashDialog } from "./EngineCrashDialog";
import { PreferencesDialog } from "./PreferencesDialog";
import { FlowRateCalibrationDialog } from "./FlowRateCalibrationDialog";
import { PressureAdvanceCalibrationDialog } from "./PressureAdvanceCalibrationDialog";
import { TemperatureCalibrationDialog } from "./TemperatureCalibrationDialog";
import { ProjectPresetWarningDialog } from "./ProjectPresetWarningDialog";
import { ShortcutsDialog } from "./ShortcutsDialog";
import { NotificationHost } from "./NotificationHost";
import { DailyTipsWindow } from "./DailyTipsWindow";
import { SlicingProgressPanel } from "./SlicingProgressPanel";
import { SpiralVaseDialog } from "./SpiralVaseDialog";
import { MixedSublayerDialog } from "./MixedSublayerDialog";
import { ObjectTableDialog } from "./ObjectTableDialog";
import { StatusBar } from "./StatusBar";
import { SplitAutoDropDialog } from "./SplitAutoDropDialog";
import { SplitMessageDialog } from "./SplitMessageDialog";
import { StepMeshDialog } from "./StepMeshDialog";
import { MessageDialog } from "./PartMessageDialog";
import { PrimitiveSizeDialog } from "./PrimitiveSizeDialog";
import { ModelFileQuestionDialog } from "./ModelFileQuestionDialog";
import { TextureImportDialog } from "./TextureImportDialog";
import { RenameDialog } from "./RenameDialog";
import { PlateNameDialog } from "./PlateNameDialog";
import { CloseProjectDialog, SaveProjectAsDialog } from "./ProjectDialogs";
import { ExportPresetBundleDialog } from "./ExportPresetBundleDialog";
import { FileArchiveDialog } from "./FileArchiveDialog";
import { ProjectDropDialog } from "./ProjectDropDialog";
import { CorneringCalibrationDialog } from "./CorneringCalibrationDialog";
import { InputShapingCalibrationDialog } from "./InputShapingCalibrationDialog";
import { MaxFlowCalibrationDialog } from "./MaxFlowCalibrationDialog";
import { RetractionCalibrationDialog } from "./RetractionCalibrationDialog";
import { VfaCalibrationDialog } from "./VfaCalibrationDialog";
import { TabBar, TitleBar } from "./TopBar";

const SetupWizard = lazy(() => import("../wizard/SetupWizard").then((module) => ({ default: module.SetupWizard })));

const hasFiles = (event: DragEvent) => event.dataTransfer.types.includes("Files");

export function Shell() {
  const theme = useApp((state) => state.theme);
  const engine = useApp((state) => state.engine);
  const importing = useApp((state) => state.loadingFile);
  const wizard = useApp((state) => state.wizard);
  const stepImport = useApp((state) => state.stepImport);
  const pendingImportFile = useApp((state) => state.pendingImportFile);
  const primitiveMessage = useApp((state) => state.primitiveMessage);
  const partMessage = useApp((state) => state.partMessage);
  const listSelectionConflict = useApp((state) => state.listSelectionConflict);
  const renameMessage = useApp((state) => state.renameMessage);
  const recentError = useApp((state) => state.recentError);
  const plateGroupingDialog = useApp((state) => state.plateGroupingDialog);
  const calibrationDialog = useApp((state) => state.calibrationDialog);
  const flushingVolumesDialog = useApp((state) => state.flushingVolumesDialog);
  const plateSequencesDialog = useApp((state) => state.plateSequencesDialog);
  const [dragging, setDragging] = useState(false);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const tipsOpen = useApp((state) => state.dailyTipsOpen);
  const closeTips = useCallback(() => useApp.setState({ dailyTipsOpen: false }), []);
  const [shortcutsPage, setShortcutsPage] = useState<import("../shortcuts/registry").ShortcutContext | undefined>();
  const [aboutOpen, setAboutOpen] = useState(false);
  const [preferencesOpen, setPreferencesOpen] = useState(false);
  const [preferencesTab, setPreferencesTab] = useState<"general" | "control" | "graphics">("general");
  const [cloudDialog, setCloudDialog] = useState<"sign-in" | "sign-in-to-send" | "send" | null>(null);
  const importInput = useRef<HTMLInputElement>(null);
  const zipInput = useRef<HTMLInputElement>(null);
  const projectInput = useRef<HTMLInputElement>(null);
  const router = useRouter();
  // One Sidebar and both tab panes, built once; the route shows one (Plater::priv::set_current_panel,
  // Plater.cpp:12564-12865).
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const preview = pathname === "/preview";
  useAutoReslice(preview);
  const signedIn = useApp((state) => state.cloud !== null);
  const placed = usePlacedScene();
  // Layout effect: CSS theme variables must be live before the viewport reads them.
  useLayoutEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  // Plater::select_view_3D("3D") resets the plate toolbar selection (`Plater.cpp:12729`).
  useEffect(() => {
    if (!preview && useApp.getState().allPlatesStats) useApp.setState({ allPlatesStats: false });
  }, [preview]);

  useEffect(() => {
    void refreshRecentFiles();
  }, []);

  // Only the browser's own beforeunload question, and only while the project is dirty.
  useEffect(() => {
    const onBeforeUnload = (event: BeforeUnloadEvent) => {
      if (isProjectUpToDate()) return;
      event.preventDefault();
      event.returnValue = "";
    };
    window.addEventListener("beforeunload", onBeforeUnload);
    return () => window.removeEventListener("beforeunload", onBeforeUnload);
  }, []);
  // GUI_App::request_user_logout drops the Device tab (MainFrame::show_device(false)): leave it first.
  useEffect(() => {
    if (!signedIn && pathname === "/devices") void router.navigate({ to: "/prepare" });
  }, [signedIn, pathname, router]);

  useEffect(
    () =>
      registerShortcutHost({
        openPreferences: () => {
          setPreferencesTab("general");
          setPreferencesOpen(true);
        },
        openShortcuts: (page) => {
          setShortcutsPage(page);
          setShortcutsOpen(true);
        },
        openProjectDialog: () => projectInput.current?.click(),
        openImportDialog: () => importInput.current?.click(),
        sendToPrinter: () => setCloudDialog(useApp.getState().cloud ? "send" : "sign-in-to-send"),
        navigate: (target) => void router.navigate({ to: target }),
      }),
    [router],
  );
  useEffect(() => attachShortcutDispatcher(), []);

  return (
    <div className="shell">
      <TitleBar
        importInput={importInput}
        zipInput={zipInput}
        projectInput={projectInput}
        onShortcuts={() => {
          setShortcutsPage(undefined);
          setShortcutsOpen(true);
        }}
        onAbout={() => setAboutOpen(true)}
        onTip={() => useApp.setState({ dailyTipsOpen: true })}
        onSignIn={() => setCloudDialog("sign-in")}
        onPreferences={() => {
          setPreferencesTab("general");
          setPreferencesOpen(true);
        }}
      />
      <TabBar onPrint={() => setCloudDialog(useApp.getState().cloud ? "send" : "sign-in-to-send")} />
      <main
        className="workspace"
        data-testid="workspace"
        inert={importing}
        onDragOver={(event) => {
          if (!hasFiles(event) || engine !== "ready") return;
          event.preventDefault();
          setDragging(true);
        }}
        onDragLeave={(event) => {
          if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setDragging(false);
        }}
        onDrop={(event) => {
          if (!hasFiles(event) || engine !== "ready") return;
          event.preventDefault();
          setDragging(false);
          const files = [...event.dataTransfer.files];
          if (files.length === 1 && /\.svg$/i.test(files[0].name)) {
            void addSvgObject(files[0])
              .then((target) => {
                if (target) requestSvgOpen();
              })
              .catch(showToolError);
          } else void extractDroppedPathFiles(event.dataTransfer).then((items) => importPathFiles(items, "drop"));
        }}
      >
        <div className="page" hidden={pathname === "/devices"}>
          <Sidebar />
          <PreparePage shown={!preview} placed={placed} />
          <PreviewPage shown={preview} placed={placed} />
        </div>
        {pathname === "/devices" && <DevicesPage />}
        <NotificationHost>
          <SlicingProgressPanel />
        </NotificationHost>
        {tipsOpen && <DailyTipsWindow onClose={closeTips} />}
        {dragging && (
          <div className="drop-overlay" data-testid="drop-overlay">
            Drop a 3MF project or model file to import
          </div>
        )}
      </main>
      <CloseProjectDialog />
      <SaveProjectAsDialog />
      {pendingImportFile && (
        <ProjectDropDialog
          key={pendingImportFile.name}
          filename={pendingImportFile.name}
          onClose={() => cancelPendingImport()}
          onPick={(strategy) => {
            void router.navigate({ to: "/prepare" });
            resolvePendingImport(strategy);
          }}
        />
      )}
      <StatusBar />
      <ModelFilePromptDialog />
      {stepImport && (
        <StepMeshDialog
          key={stepImport.id}
          file={stepImport}
          onConfirm={(_, options) => resolveStepImport(options)}
          onClose={() => cancelStepImport(stepImport.id)}
        />
      )}
      {shortcutsOpen && (
        <ShortcutsDialog
          onClose={() => setShortcutsOpen(false)}
          initialPage={shortcutsPage}
          onPreferences={(tab) => {
            setShortcutsOpen(false);
            setPreferencesTab(tab);
            setPreferencesOpen(true);
          }}
        />
      )}
      {preferencesOpen && (
        <PreferencesDialog
          initialTab={preferencesTab}
          onClose={() => setPreferencesOpen(false)}
          onShortcuts={() => setShortcutsOpen(true)}
        />
      )}
      <EngineCrashDialog />
      <UnsavedChangesDialog />
      <NoticeDialog />
      <ConfirmDialog />
      <SpiralVaseDialog />
      {calibrationDialog === "temperature" && <TemperatureCalibrationDialog />}
      {calibrationDialog === "pressureAdvance" && <PressureAdvanceCalibrationDialog />}
      {calibrationDialog === "flowRate" && <FlowRateCalibrationDialog />}
      <MixedSublayerDialog />
      <ProjectPresetWarningDialog />
      <ObjectTableDialog />
      {plateGroupingDialog && (
        <PlateGroupingDialog
          input={plateGroupingDialog}
          onClose={() => useApp.setState({ plateGroupingDialog: null })}
        />
      )}
      {calibrationDialog === "retraction" && <RetractionCalibrationDialog />}
      {calibrationDialog === "maxFlow" && <MaxFlowCalibrationDialog />}
      {calibrationDialog === "vfa" && <VfaCalibrationDialog />}
      {calibrationDialog === "inputShapingFreq" && <InputShapingCalibrationDialog damping={false} />}
      {calibrationDialog === "inputShapingDamp" && <InputShapingCalibrationDialog damping />}
      {calibrationDialog === "cornering" && <CorneringCalibrationDialog />}
      {flushingVolumesDialog && (
        <FlushingVolumesDialog
          data={flushingVolumesDialog}
          onClose={() => useApp.setState({ flushingVolumesDialog: null })}
        />
      )}
      {plateSequencesDialog && (
        <PlateSettingsDialog
          input={plateSequencesDialog}
          onClose={() => useApp.setState({ plateSequencesDialog: null })}
        />
      )}
      <SplitAutoDropDialog />
      <SplitMessageDialog />
      <PrimitiveSizeDialog />
      <MessageDialog
        label="Add Primitive"
        message={primitiveMessage}
        onClose={() => useApp.setState({ primitiveMessage: null })}
      />
      <MessageDialog
        label="Change part type"
        message={partMessage}
        onClose={() => useApp.setState({ partMessage: null })}
      />
      <ExportPresetBundleDialog />
      <MessageDialog
        label="Ares - Info"
        message={listSelectionConflict}
        onClose={() => useApp.setState({ listSelectionConflict: null })}
      />
      <FileArchiveDialog />
      <ModelFileQuestionDialog />
      <TextureImportDialog />
      <RenameDialog />
      <PlateNameDialog />
      <MessageDialog label="Error" message={renameMessage} onClose={() => useApp.setState({ renameMessage: null })} />
      <MessageDialog label="Error" message={recentError} onClose={() => useApp.setState({ recentError: null })} />
      <AboutDialog open={aboutOpen} onClose={() => setAboutOpen(false)} />
      {(cloudDialog === "sign-in" || cloudDialog === "sign-in-to-send") && (
        <CloudSignInDialog
          onClose={() => setCloudDialog((open) => (open === "send" ? open : null))}
          onSignedIn={() => setCloudDialog(cloudDialog === "sign-in-to-send" ? "send" : null)}
        />
      )}
      {cloudDialog === "send" && signedIn && (
        <PrintHostSendDialog onClose={() => setCloudDialog((open) => (open === "send" ? null : open))} />
      )}
      {wizard && (
        <Suspense>
          <SetupWizard
            key={wizard}
            firstRun={wizard === "first-run"}
            onClose={() => useApp.setState({ wizard: null })}
          />
        </Suspense>
      )}
    </div>
  );
}
