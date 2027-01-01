import { describe, expect, mock, test } from "bun:test";

/**
 * Failure inventory for WASM handle cleanup on overwrite and exception unwind:
 * 1. `workerPlaterSource.ts` `platerCreate*` overwrites `sessions.set(sessionId, ...)` without freeing the prior `PlaterSession`.
 * 2. `archiveImport.ts` `importArchive` leaks the newly allocated `PlaterSession` if `importInfoJson()` throws or is invalid JSON,
 *    and leaks any prior `PlaterSession` on duplicate `sessionId`.
 * 3. `workerProjectSession.ts` `projectSessionOpen` overwrites `sessions.set(sessionId, ...)` without freeing the prior `ResidentProject`.
 * 4. `workerScene.ts` `sceneResult` and `workerViewer.ts` `processedResult` leak `SceneData` / `SliceOutput` if unpacking throws.
 */
describe("WASM handle cleanup on overwrite and exception unwind", () => {
  test("platerCreate, importArchive, projectSessionOpen, sceneResult, and processedResult free handles cleanly", async () => {
    let platerFreed = 0;
    let residentFreed = 0;
    let importJson = "{}";

    class FakePlaterSession {
      importInfoJson() {
        return importJson;
      }
      free() {
        platerFreed++;
      }
    }
    class FakeResidentProject {
      free() {
        residentFreed++;
      }
    }

    mock.module("../packages/ares-wasm-js/src/wasm/ares_wasm.js", () => ({
      default: async () => undefined,
      PlaterSession: FakePlaterSession,
      PresetCatalog: class {
        static fromJson() {
          return new this();
        }
        free() {}
      },
      ResidentProject: FakeResidentProject,
      createPlaterSessionWithProfiles: () => new FakePlaterSession(),
      createPlaterSessionFromStep: () => new FakePlaterSession(),
      createPlaterSessionFromStepWithProfiles: () => new FakePlaterSession(),
      createPlaterSessionFromStlFiles: () => new FakePlaterSession(),
      createPlaterSessionFromStlFilesWithProfiles: () => new FakePlaterSession(),
      importThreeMfWithCatalog: () => new FakePlaterSession(),
      optionColors: () => new Uint8Array(0),
      optionTypes: () => [],
      roleColors: () => new Uint8Array(0),
      viewTypes: () => [],
    }));

    const { handlePlaterSource } = await import("../packages/ares-wasm-js/src/workerPlaterSource.ts");
    const { importArchive } = await import("../packages/ares-wasm-js/src/archiveImport.ts");
    const { handleProjectSession } = await import("../packages/ares-wasm-js/src/workerProjectSession.ts");
    const { sceneResult } = await import("../packages/ares-wasm-js/src/workerScene.ts");
    const { processedResult } = await import("../packages/ares-wasm-js/src/workerViewer.ts");

    // 1. Duplicate sessionId in handlePlaterSource must free the prior PlaterSession.
    const sessions = new Map();
    const catalogs = new Map();
    handlePlaterSource(
      { id: 1, kind: "platerCreate", sessionId: 5, input: new Uint8Array(0), filename: "a.3mf" },
      sessions,
      catalogs,
    );
    handlePlaterSource(
      { id: 2, kind: "platerCreateFromStep", sessionId: 5, input: new Uint8Array(0), stepImport: "{}" },
      sessions,
      catalogs,
    );
    expect(platerFreed).toBe(1);

    // 2. importArchive frees newly created session if importInfoJson parsing throws,
    //    and leaves the existing session untouched.
    importJson = "{not valid json";
    expect(() =>
      importArchive(
        {
          id: 3,
          kind: "importThreeMf",
          sessionId: 5,
          input: new Uint8Array(0),
          filename: "bad.3mf",
          strategy: 0,
          catalog: "{}",
          selection: "{}",
          options: "{}",
        },
        sessions,
        catalogs,
      ),
    ).toThrow();
    expect(platerFreed).toBe(2);

    // Valid importArchive onto existing sessionId 5 frees the replaced session.
    importJson = '{"strategy":"geometry"}';
    importArchive(
      {
        id: 4,
        kind: "importThreeMf",
        sessionId: 5,
        input: new Uint8Array(0),
        filename: "ok.3mf",
        strategy: 0,
        catalog: "{}",
        selection: "{}",
        options: "{}",
      },
      sessions,
      catalogs,
    );
    expect(platerFreed).toBe(3);

    // 3. Duplicate sessionId in projectSessionOpen must free the prior ResidentProject.
    handleProjectSession({ id: 5, kind: "projectSessionOpen", sessionId: 9, input: new Uint8Array(0), plate: 1 });
    handleProjectSession({ id: 6, kind: "projectSessionOpen", sessionId: 9, input: new Uint8Array(0), plate: 1 });
    expect(residentFreed).toBe(1);
    handleProjectSession({ id: 7, kind: "projectSessionClose", sessionId: 9 });
    expect(residentFreed).toBe(2);

    // 4. sceneResult frees SceneData on exception unwind.
    let sceneFreed = 0;
    expect(() =>
      sceneResult({
        takePositions: () => new Float32Array(0),
        takeIndices: () => new Uint32Array(0),
        metadata: "{bad json",
        free() {
          sceneFreed++;
        },
      }),
    ).toThrow();
    expect(sceneFreed).toBe(1);

    // 5. processedResult frees both SliceOutput and VertexBuffers if unpacking throws.
    let outputFreed = 0;
    let vertsFreed = 0;
    expect(() =>
      processedResult({
        filamentMap: [],
        filamentChangeStats:
          '{"single":{"filament_flush_weight":0,"flush_filament_change_count":0,"filament_change_count":0},"best":{"filament_flush_weight":0,"flush_filament_change_count":0,"filament_change_count":0},"curr":{"filament_flush_weight":0,"flush_filament_change_count":0,"filament_change_count":0}}',
        settingsIds: '{"printer":"","print":"","filament":[]}',
        bedType: "",
        beltTiltAngle: 0,
        onlyGcode: false,
        takeGcode: () => new Uint8Array(0),
        takeVertices: () => ({
          free() {
            vertsFreed++;
          },
        }),
        estimation: "{bad json",
        pathConflict: undefined,
        warnings: "[]",
        customGcodeOverview: () => "[]",
        free() {
          outputFreed++;
        },
      }),
    ).toThrow();
    expect(outputFreed).toBe(1);
    expect(vertsFreed).toBe(1);
  });
});
