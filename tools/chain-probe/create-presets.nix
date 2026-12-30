# Upstream CreatePresetsDialog/Preset.cpp oracle for preset creation. Cuts
# helpers and generate_process_presets_data from the pinned CreatePresetsDialog.cpp.
let
  nixpkgs = builtins.getEnv "ORCA_PROCGCODE_NIXPKGS";
  pkgs = import nixpkgs {};
  pin = "3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a";
  cpus = builtins.getEnv "ORCA_BUILD_TASKSET";
  affinity = pkgs.lib.optionalAttrs (cpus != "") {
    realBuilder = "${pkgs.util-linux}/bin/taskset";
    args = [ "-c" cpus "${pkgs.bash}/bin/bash" "-e"
      "${pkgs.path}/pkgs/stdenv/generic/source-stdenv.sh"
      "${pkgs.path}/pkgs/stdenv/generic/default-builder.sh" ];
  };
  source = pkgs.fetchzip {
    name = pin;
    url = "https://codeload.github.com/SoftFever/OrcaSlicer/tar.gz/${pin}";
    extension = "tar.gz";
    hash = "sha256-ekzjq69gqryz6uIttHbKlT+MRdQIUgfu2HAGFQ2XEI8=";
  };
  wx = builtins.head (builtins.filter
    (dep: pkgs.lib.isDerivation dep && pkgs.lib.hasPrefix "wxwidgets" (pkgs.lib.getName dep))
    pkgs.orca-slicer.nativeBuildInputs);
  boost = (pkgs.boost186.override {
    enableShared = true;
    enableStatic = false;
    extraFeatures = [ "log" "thread" "filesystem" ];
  });
in
assert nixpkgs != "";
assert cpus == "" || builtins.match "[0-9]+-[0-9]+" cpus != null;
pkgs.orca-slicer.overrideAttrs (old: {
  pname = "orca-create-presets-actions";
  version = pin;
  src = source;
  patches = [];
  prePatch = "";
  postPatch = ''
    cp ${./create-presets-probe.cpp} create-presets-probe.cpp
    mkdir -p create-presets-gen
    version=$(sed -n 's/^set(SoftFever_VERSION "\(.*\)")$/\1/p' version.inc)
    slic3r_version=$(sed -n 's/^set(SLIC3R_VERSION "\(.*\)")$/\1/p' version.inc)
    cat > create-presets-gen/libslic3r_version.h <<VERSION_H
    #ifndef __SLIC3R_VERSION_H
    #define __SLIC3R_VERSION_H
    #define SLIC3R_APP_NAME "OrcaSlicer"
    #define SLIC3R_APP_KEY "OrcaSlicer"
    #define SLIC3R_VERSION "$slic3r_version"
    #define SoftFever_VERSION "$version"
    #define SLIC3R_BUILD_ID ""
    #define BBL_INTERNAL_TESTING FALSE
    #define ORCA_CHECK_GCODE_PLACEHOLDERS 0
    #endif
    VERSION_H
    sed -n '232,278p;420,438p;464,475p;528,545p;674,699p' ${source}/src/slic3r/GUI/CreatePresetsDialog.cpp \
      > create-presets-gen/CreatePresetHelpers.inc
    sed -n '2369,2447p' ${source}/src/slic3r/GUI/CreatePresetsDialog.cpp \
      > create-presets-gen/CreateProcess.inc
    awk '/^const char \*PresetBundle::ORCA_/ {print}' ${source}/src/libslic3r/PresetBundle.cpp \
      > create-presets-gen/CreatePresetDefs.inc
  '';
  configurePhase = ":";
  buildPhase = ''
    runHook preBuild
    mkdir -p obj
    cxxflags=(
      -std=c++17 -g -O1 -ffunction-sections -fdata-sections -w -DBOOST_LOG_DLL
      -Icreate-presets-gen
      -I${source}/src
      -I${source}/src/slic3r/GUI
      -I${source}/src/libslic3r
      -I${source}/deps_src
      -I${source}/deps_src/semver
      -I${source}/deps_src/libigl
      -I${source}/deps_src/miniz
      -I${boost.dev}/include
      -I${pkgs.eigen_5}/include/eigen3
      -I${pkgs.onetbb}/include
      -I${pkgs.opencascade-occt}/include/opencascade
      -I${wx}/include -I${wx}/lib/wx/include/gtk3-unicode-3.3
      -I${pkgs.openssl.dev}/include
    )
    compile() {
      local src="$1" obj="$2"
      shift 2
      "$CXX" "''${cxxflags[@]}" "$@" -c "$src" -o "obj/$obj.o" &
      pids+=("$!")
    }
    pids=()
    compile create-presets-probe.cpp create-presets-probe -O2
    compile ${source}/src/libslic3r/Preset.cpp Preset
    compile ${source}/src/libslic3r/Config.cpp Config
    compile ${source}/src/libslic3r/PrintConfig.cpp PrintConfig
    compile ${source}/src/libslic3r/MaterialType.cpp MaterialType
    compile ${source}/src/libslic3r/LocalesUtils.cpp LocalesUtils
    compile ${source}/src/libslic3r/GCode/Thumbnails.cpp Thumbnails
    compile ${source}/src/libslic3r/utils.cpp Utils
    compile ${source}/src/libslic3r/InstanceLock.cpp InstanceLock
    $CC -O1 -ffunction-sections -fdata-sections -I${source}/deps_src/semver -c ${source}/deps_src/semver/semver.c -o obj/Semver.o &
    $CC -O1 -ffunction-sections -fdata-sections -I${source}/deps_src/miniz -c ${source}/deps_src/miniz/miniz.c -o obj/miniz.o &
    status=0
    for pid in "''${pids[@]}"; do wait "$pid" || status=1; done
    if [ "$status" -ne 0 ]; then echo "create-presets compile failed" >&2; exit 1; fi
    "$CXX" -Wl,--gc-sections obj/*.o \
      -L${boost}/lib -Wl,--start-group \
      -lboost_log -lboost_log_setup -lboost_thread -lboost_filesystem \
      -lboost_nowide -lboost_chrono -lboost_atomic -lboost_date_time -lboost_locale \
      -Wl,--end-group -L${pkgs.onetbb}/lib -ltbb -L${pkgs.openssl}/lib -lcrypto -lpthread -ldl -o create-presets-probe
    runHook postBuild
  '';
  installPhase = ''
    mkdir -p $out/bin $out/share/create-presets
    install -m755 create-presets-probe $out/bin/create-presets-probe
    printf '%s\n' '${pin}' > $out/share/create-presets/source-pin
  '';
  postBuild = "";
  postInstall = "";
  preFixup = "";
  dontWrapGApps = true;
  dontStrip = true;
  separateDebugInfo = false;
} // affinity)
