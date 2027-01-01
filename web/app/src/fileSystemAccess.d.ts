interface FileDialogOptions {
  id?: string;
  suggestedName?: string;
  types?: { description?: string; accept: Record<string, string[]> }[];
}
interface Window {
  showOpenFilePicker?(options?: FileDialogOptions): Promise<FileSystemFileHandle[]>;
  showSaveFilePicker?(options?: FileDialogOptions): Promise<FileSystemFileHandle>;
}

interface FileSystemHandle {
  requestPermission(options: { mode: "read" | "readwrite" }): Promise<PermissionState>;
}

interface DataTransferItem {
  getAsFileSystemHandle?(): Promise<FileSystemHandle | null>;
}
