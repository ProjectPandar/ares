# Compiled config-definition probe: prints Slic3r::print_config_def.options as JSON lines.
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
  boost = (pkgs.boost186.override {
    enableShared = true;
    enableStatic = false;
    extraFeatures = [ "log" "thread" "filesystem" ];
  });
  shared = import ./common.nix { inherit pkgs affinity source; };
in
assert nixpkgs != "";
assert cpus == "" || builtins.match "[0-9]+-[0-9]+" cpus != null;
pkgs.orca-slicer.overrideAttrs (old: {
  pname = "orca-config-def";
  version = pin;
  src = source;
  patches = [];
  prePatch = "";
  postPatch = ''
    cp ${./config-def.cpp} config-def.cpp
    mkdir -p config-def-src/gen
    version=$(sed -n 's/^set(SoftFever_VERSION "\(.*\)")$/\1/p' version.inc)
    slic3r_version=$(sed -n 's/^set(SLIC3R_VERSION "\(.*\)")$/\1/p' version.inc)
    cat > config-def-src/gen/libslic3r_version.h <<VERSION_H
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
  '';
  buildInputs = builtins.filter
    (dep: !(pkgs.lib.isDerivation dep && pkgs.lib.getName dep == "expat"))
    old.buildInputs ++ [ shared.expat ];
  configurePhase = ":";
  buildPhase = ''
    runHook preBuild
    mkdir -p obj
    cxxflags=(
      -std=c++17 -g -O0 -ffunction-sections -fdata-sections -w -DBOOST_LOG_DLL
      -Iconfig-def-src/gen
      -I${source}/src
      -I${source}/src/libslic3r
      -I${source}/deps_src
      -I${source}/deps_src/semver
      -I${source}/deps_src/libigl
      -I${boost.dev}/include
      -I${pkgs.eigen_5}/include/eigen3
      -I${pkgs.onetbb}/include
      -I${pkgs.opencascade-occt}/include/opencascade
    )
    compile() {
      local src="$1" obj="$2"
      shift 2
      "$CXX" "''${cxxflags[@]}" "$@" -c "$src" -o "obj/$obj.o" &
      pids+=("$!")
    }
    pids=()
    compile config-def.cpp config-def -O2
    compile ${source}/src/libslic3r/Config.cpp Config
    compile ${source}/src/libslic3r/PrintConfig.cpp PrintConfig
    compile ${source}/src/libslic3r/MaterialType.cpp MaterialType
    compile ${source}/src/libslic3r/GCode/AdaptivePAProcessor.cpp AdaptivePAProcessor
    compile ${source}/src/libslic3r/GCode/AdaptivePAInterpolator.cpp AdaptivePAInterpolator
    compile ${source}/src/libslic3r/GCode/PchipInterpolatorHelper.cpp PchipInterpolatorHelper
    status=0
    for pid in "''${pids[@]}"; do
      wait "$pid" || status=1
    done
    if [ "$status" -ne 0 ]; then
      echo "config-def compile failed" >&2
      exit 1
    fi
    "$CXX" -Wl,--gc-sections obj/*.o \
      -L${boost}/lib \
      -Wl,--start-group \
      -lboost_log -lboost_log_setup -lboost_thread -lboost_filesystem \
      -lboost_nowide -lboost_chrono -lboost_atomic -lboost_date_time \
      -Wl,--end-group -lpthread -ldl \
      -o config-def
    runHook postBuild
  '';
  installPhase = ''
    mkdir -p $out/bin $out/share/config-def
    install -m755 config-def $out/bin/config-def
    ${pkgs.removeReferencesTo}/bin/remove-references-to -t ${source} $out/bin/config-def
    printf '%s\n' '${pin}' > $out/share/config-def/source-pin
  '';
  postBuild = "";
  postInstall = "";
  preFixup = "";
  dontWrapGApps = true;
  dontStrip = true;
  separateDebugInfo = false;
} // affinity)
