import { useApp } from "./store";

export type ModelFilePromptKind = "zeroVolume" | "unit" | "multipart" | "tooLarge" | "tooLargeMesh";

/** A model-file window question (`Plater.cpp:9908-9964`). */
export interface ModelFilePrompt {
  kind: ModelFilePromptKind;
  title: string;
  message: string;
  resolve: (yes: boolean) => void;
}

export function askModelFilePrompt(kind: ModelFilePromptKind, title: string, message: string): Promise<boolean> {
  return new Promise((resolve) => {
    useApp.setState({
      modelFilePrompt: {
        kind,
        title,
        message,
        resolve: (yes) => {
          useApp.setState({ modelFilePrompt: null });
          resolve(yes);
        },
      },
    });
  });
}
