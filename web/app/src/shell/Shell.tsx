import { useRouter, useRouterState } from "@tanstack/react-router";
import { type DragEvent, lazy, Suspense, useEffect, useLayoutEffect, useRef, useState } from "react";
import { exportGcode, importFile, importPathFiles, slicePlate } from "../state/actions";
import { isProjectUpToDate } from "../state/projectDirty";
import { withUnsavedProjectConfirm } from "../state/projectClose";
import { refreshRecentFiles } from "../state/recentFiles";
import { promptSaveProjectAs, saveProject } from "../state/saveProject";
import { extractDroppedPathFiles } from "./dropEntries";
import { PreparePage } from "../prepare/PreparePage";
import { PreviewPage } from "../preview/PreviewPage";
import { Sidebar } from "../sidebar/Sidebar";
import { DevicesPage } from "../devices/DevicesPage";
import { deselectAll } from "../state/selection";
import { useApp } from "../state/store";
import { usePlacedScene } from "../viewport/usePlacedScene";
import { AboutDialog } from "./AboutDialog";
import { cmdDown, isShortcut } from "./keys";
import { LoadWarning } from "./LoadWarning";
import { TowerNotices } from "./TowerNotices";
import { MultipartDialog } from "./MultipartDialog";
import { ModelFilePromptDialog } from "./ModelFilePromptDialog";
import { CloudSignInDialog, PrintHostSendDialog } from "./PrintHostDialogs";
import { DiscardProcessDialog } from "./DiscardProcessDialog";
import { EngineCrashDialog } from "./EngineCrashDialog";
import { ShortcutsDialog } from "./ShortcutsDialog";
import { SliceConflictNotice } from "./SliceConflictNotice";
import { SliceCheckNotice } from "./SliceCheckNotice";
import { SpiralVaseDialog } from "./SpiralVaseDialog";
import { SliceWarnings } from "./SliceWarnings";
import { StatusBar } from "./StatusBar";
import { SplitAutoDropDialog } from "./SplitAutoDropDialog";
import { SplitMessageDialog } from "./SplitMessageDialog";
import { StepMeshDialog } from "./StepMeshDialog";
import { MessageDialog } from "./PartMessageDialog";
import { PrimitiveSizeDialog } from "./PrimitiveSizeDialog";
import { ModelFileQuestionDialog } from "./ModelFileQuestionDialog";
import { RenameDialog } from "./RenameDialog";
import { PlateNameDialog } from "./PlateNameDialog";
import { CloseProjectDialog, SaveProjectAsDialog } from "./ProjectDialogs";
import { ThreeMfImportDialog } from "./ThreeMfImportDialog";
import { TabBar, TitleBar } from "./TopBar";

const SetupWizard = lazy(() => import("../wizard/SetupWizard").then((module) => ({ default: module.SetupWizard })));

const hasFiles = (event: DragEvent) => event.dataTransfer.types.includes("Files");

export function Shell() {
  const theme = useApp((state) => state.theme);
  const engine = useApp((state) => state.engine);
  const importing = useApp((state) => state.loadingFile);
  const wizard = useApp((state) => state.wizard);
  const stlImport = useApp((state) => state.stlImport);
  const stepImport = useApp((state) => state.stepImport);
  const pendingImportFile = useApp((state) => state.pendingImportFile);
  const primitiveMessage = useApp((state) => state.primitiveMessage);
  const partMessage = useApp((state) => state.partMessage);
  const renameMessage = useApp((state) => state.renameMessage);
  const recentError = useApp((state) => state.recentError);
  const [dragging, setDragging] = useState(false);
  const [dropFile, setDropFile] = useState<File | null>(null);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [cloudDialog, setCloudDialog] = useState<"sign-in" | "sign-in-to-send" | "send" | null>(null);
  const importInput = useRef<HTMLInputElement>(null);
  const projectInput = useRef<HTMLInputElement>(null);
  const router = useRouter();
  // One Sidebar and both tab panes, built once; the route shows one (Plater::priv::set_current_panel,
  // Plater.cpp:12564-12865).
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const preview = pathname === "/preview";
  const signedIn = useApp((state) => state.cloud !== null);
  const placed = usePlacedScene();
  // Layout effect: CSS theme variables must be live before the viewport reads them.
  useLayoutEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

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

  // MainFrame key handler (Ctrl+O/I/R/G) and plater keys: ? list, Esc deselect, Tab switches tabs.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!isShortcut(event) || event.altKey) return;
      const { engine: status, loadingFile, scene, slice } = useApp.getState();
      if (cmdDown(event)) {
        const key = event.key.toLowerCase();
        if (key === "s") {
          if (status !== "ready" || loadingFile || slice.status === "slicing") return;
          event.preventDefault();
          if (event.shiftKey) void promptSaveProjectAs();
          else void saveProject();
          return;
        }
        if (event.shiftKey || !["o", "i", "r", "g"].includes(key)) return;
        event.preventDefault();
        if (key === "o" && status === "ready" && !loadingFile && slice.status !== "slicing")
          projectInput.current!.click();
        else if (key === "i" && status === "ready" && !loadingFile) importInput.current!.click();
        else if (key === "r" && status === "ready" && scene) {
          void slicePlate();
          void router.navigate({ to: "/preview" });
        } else if (key === "g") exportGcode();
      } else if (event.key === "?") setShortcutsOpen(true);
      else if (event.key === "Escape") deselectAll();
      // GLCanvas3D::on_key: plain Tab on the canvas, i.e. while no control has focus.
      else if (event.key === "Tab" && !event.shiftKey && event.target === document.body) {
        event.preventDefault();
        void router.navigate({ to: router.state.location.pathname === "/preview" ? "/prepare" : "/preview" });
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [router]);

  return (
    <div className="shell">
      <TitleBar
        importInput={importInput}
        projectInput={projectInput}
        onShortcuts={() => setShortcutsOpen(true)}
        onAbout={() => setAboutOpen(true)}
        onSignIn={() => setCloudDialog("sign-in")}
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
          if (files.length === 1 && /\.3mf$/i.test(files[0].name) && useApp.getState().scene?.objects.length)
            setDropFile(files[0]);
          else void extractDroppedPathFiles(event.dataTransfer).then(importPathFiles);
        }}
      >
        <div className="page" hidden={pathname === "/devices"}>
          <Sidebar />
          <PreparePage shown={!preview} placed={placed} />
          <PreviewPage shown={preview} placed={placed} />
        </div>
        {pathname === "/devices" && <DevicesPage />}
        <div className="notifications">
          <LoadWarning />
          <TowerNotices />
          <SliceWarnings />
          <SliceConflictNotice />
          <SliceCheckNotice />
        </div>
        {dragging && (
          <div className="drop-overlay" data-testid="drop-overlay">
            Drop a 3MF project or model file to import
          </div>
        )}
      </main>
      <CloseProjectDialog />
      <SaveProjectAsDialog />
      {pendingImportFile && (
        <ThreeMfImportDialog
          filename={pendingImportFile.name}
          onClose={() => useApp.setState({ pendingImportFile: null })}
          onPick={(strategy) => {
            useApp.setState({ pendingImportFile: null });
            if (strategy === 30) void withUnsavedProjectConfirm(() => importFile(pendingImportFile, strategy));
            else void importFile(pendingImportFile, strategy);
          }}
        />
      )}
      {dropFile && (
        <ThreeMfImportDialog
          filename={dropFile.name}
          onClose={() => setDropFile(null)}
          onPick={(strategy) => {
            setDropFile(null);
            // Plater.cpp:18936–18942 selects Prepare after confirmation, before loading.
            void router.navigate({ to: "/prepare" });
            if (strategy === 30) void withUnsavedProjectConfirm(() => importFile(dropFile, strategy));
            else void importFile(dropFile, strategy);
          }}
        />
      )}
      <StatusBar />
      {stlImport && (
        // A replaced dialog's late close event must not clear the import that replaced it.
        <MultipartDialog
          key={stlImport.id}
          files={stlImport.files}
          onClose={() => useApp.setState((state) => (state.stlImport?.id === stlImport.id ? { stlImport: null } : {}))}
        />
      )}
      <ModelFilePromptDialog />
      {stepImport && (
        <StepMeshDialog
          key={stepImport.id}
          file={stepImport}
          onClose={() =>
            useApp.setState((state) => (state.stepImport?.id === stepImport.id ? { stepImport: null } : {}))
          }
        />
      )}
      <ShortcutsDialog open={shortcutsOpen} onClose={() => setShortcutsOpen(false)} />
      <EngineCrashDialog />
      <DiscardProcessDialog />
      <SpiralVaseDialog />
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
      <ModelFileQuestionDialog />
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
