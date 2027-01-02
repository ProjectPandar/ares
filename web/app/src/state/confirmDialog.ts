import { useApp } from "./store";

export interface ConfirmDialogState {
  title: string;
  text: string;
  resolve: (confirmed: boolean) => void;
}

/** The original `WarningDialog(..., wxYES_NO)` modal question. */
export function confirmWarning(text: string, title = "OrcaSlicer warning"): Promise<boolean> {
  return new Promise((resolve) => {
    useApp.setState({
      confirmDialog: {
        title,
        text,
        resolve: (confirmed) => {
          useApp.setState({ confirmDialog: null });
          resolve(confirmed);
        },
      },
    });
  });
}
