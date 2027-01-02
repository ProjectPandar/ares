import { useEffect, useState } from "react";
import { loadPublishDialogData, type PublishDialogData } from "../state/publishDialogData";
import { useApp } from "../state/store";
import { PublishDialogBody } from "./PublishDialog";

/** The modal `Publish 3MF...` window (`PublishSettingsDialog.cpp:645-2488`). */
export function PublishDialog() {
  const open = useApp((state) => state.publishDialogOpen);
  return open ? <PublishDialogLoader /> : null;
}

function PublishDialogLoader() {
  const [data, setData] = useState<PublishDialogData | null>(null);
  useEffect(() => {
    let stale = false;
    void loadPublishDialogData().then(
      (loaded) => {
        if (!stale) setData(loaded);
      },
      (error: Error) => {
        if (!stale) useApp.setState({ exportNotices: [error.message] });
      },
    );
    return () => {
      stale = true;
    };
  }, []);
  return data ? <PublishDialogBody data={data} /> : null;
}
