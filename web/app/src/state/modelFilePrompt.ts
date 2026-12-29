import { useApp } from "./store";

export interface ModelFileQuestionResult {
  yes: boolean;
  autoDrop: boolean;
}

export interface ModelFileQuestion {
  title: string;
  message: string;
  showAutoDrop: boolean;
  resolve: (result: ModelFileQuestionResult | null) => void;
}

/** One model-file window question (`Plater::load_files` / `load_model_objects`). */
export function askModelFileQuestion(
  title: string,
  message: string,
  showAutoDrop = false,
): Promise<ModelFileQuestionResult | null> {
  return new Promise((resolve) => {
    useApp.setState({
      modelFileQuestion: {
        title,
        message,
        showAutoDrop,
        resolve: (result) => {
          useApp.setState({ modelFileQuestion: null });
          resolve(result);
        },
      },
    });
  });
}
