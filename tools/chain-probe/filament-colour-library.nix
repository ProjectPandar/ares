# Upstream FilamentColorCodeQuery oracle: compiles the pinned 2.5.5
# EncodedFilament.cpp against wxWidgets and small app-config stubs, then dumps
# every id's FilamentColor2CodeMap order, swatch colours and localized names.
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
pkgs.orca-slicer.overrideAttrs (old: {
  pname = "orca-filament-colour-library";
  version = pin;
  src = source;
  patches = [];
  prePatch = "";
  postPatch = ''
    cp ${./filament-colour-probe.cpp} filament-colour-probe.cpp
    cp ${source}/src/slic3r/GUI/EncodedFilament.cpp probe-encoded-filament.cpp
    cp ${source}/src/slic3r/GUI/EncodedFilament.hpp EncodedFilament.hpp
    # Probe access to the raw localized-name map (the original stores it private).
    sed -i 's/^private:/public:/' EncodedFilament.hpp
    cp ${source}/src/slic3r/GUI/FilamentBitmapUtils.hpp FilamentBitmapUtils.hpp
    {
      sed -n '93,153p' ${source}/src/slic3r/GUI/FilamentBitmapUtils.cpp
      sed -n '300,334p' ${source}/src/slic3r/GUI/FilamentBitmapUtils.cpp
      sed -n '349,471p' ${source}/src/slic3r/GUI/FilamentBitmapUtils.cpp
    } > probe-swatch.inc
    mkdir -p probe-stubs/libslic3r probe-stubs/slic3r/Utils
    cp ${./filament-colour-stubs/GUI_App.hpp} probe-stubs/GUI_App.hpp
    cp ${./filament-colour-stubs/I18N.hpp} probe-stubs/I18N.hpp
    cp ${./filament-colour-stubs/libslic3r/Utils.hpp} probe-stubs/libslic3r/Utils.hpp
    cp ${./filament-colour-stubs/slic3r/Utils/BBLPrinterAgent.hpp} probe-stubs/slic3r/Utils/BBLPrinterAgent.hpp
  '';
  configurePhase = ":";
  buildPhase = ''
    runHook preBuild
    mkdir -p obj
    wxflags=$( ${wx}/bin/wx-config --cxxflags --libs core,base )
    cxxflags=(
      -std=c++17 -O2 -w -DBOOST_LOG_DLL
      -Iprobe-stubs -I. -I${source}/src -I${source}/src/slic3r/GUI -I${source}/src/libslic3r
      -I${source}/deps_src -I${boost.dev}/include -I${pkgs.nlohmann_json}/include
      ''${wxflags}
    )
    "$CXX" "''${cxxflags[@]}" -c filament-colour-probe.cpp -o obj/probe.o &
    p1=$!
    "$CXX" "''${cxxflags[@]}" -c probe-encoded-filament.cpp -o obj/encoded.o &
    p2=$!
    wait "$p1" && wait "$p2"
    "$CXX" obj/probe.o obj/encoded.o \
      -L${boost}/lib -Wl,--start-group \
      -lboost_log -lboost_log_setup -lboost_thread -lboost_filesystem \
      -lboost_nowide -lboost_chrono -lboost_atomic -lboost_date_time -lboost_locale \
      -Wl,--end-group \
      -L${wx}/lib -lwx_gtk3u_core-3.3 -lwx_baseu-3.3 -lpthread -ldl -o filament-colour-probe
    runHook postBuild
  '';
  installPhase = ''
    mkdir -p $out/bin $out/share/filament-colour-library
    install -m755 filament-colour-probe $out/bin/filament-colour-probe
    printf '%s\n' '${pin}' > $out/share/filament-colour-library/source-pin
  '';
  postBuild = "";
  postInstall = "";
  preFixup = "";
  dontWrapGApps = true;
  dontStrip = true;
  separateDebugInfo = false;
} // affinity)
