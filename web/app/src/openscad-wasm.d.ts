declare module "openscad-wasm" {
  export interface InitOptions {
    noInitialRun?: boolean;
    print?: (text: string) => void;
    printErr?: (text: string) => void;
  }

  export interface EmscriptenFS {
    mkdir(path: string): void;
    chdir(path: string): void;
    symlink(target: string, path: string): void;
    readdir(path: string): string[];
    readFile(path: string, opts: { encoding: "binary" }): Uint8Array;
    readFile(path: string, opts: { encoding: "utf8" }): string;
    writeFile(path: string, data: string | ArrayBufferView): void;
    unlink(path: string): void;
  }

  export interface OpenSCADRuntime {
    callMain(args: string[]): number;
    FS: EmscriptenFS;
    ENV?: Record<string, string>;
    formatException?: (ptr: number) => string;
  }

  export interface OpenSCADInstance {
    renderToStl(code: string): Promise<string>;
    getInstance(): OpenSCADRuntime;
  }

  export function createOpenSCAD(options?: InitOptions): Promise<OpenSCADInstance>;
}
