# Real-source config-rule probe: compiles the pinned ConfigManipulation.cpp with
# stub wx/GUI headers and the pinned libslic3r config sources. The ConfigManipulation.cpp
# link, the Tab.cpp change-handler span and the version header are extracted from the
# pinned tree by the recipe; no copy of the upstream source is stored here.
let
  nixpkgs = builtins.getEnv "ORCA_PROCGCODE_NIXPKGS";
  pkgs = import nixpkgs {};
  # Single source pin for the probe; the shared chain-probe pin move updates it here.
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
  pname = "orca-config-rules-actions";
  version = pin;
  src = source;
  patches = [];
  prePatch = "";
  postPatch = ''
    cp ${./config-rules.cpp} config-rules.cpp
    mkdir -p config-rules-src/stubs config-rules-src/gen
    cp -r ${./config-rules/stubs}/. config-rules-src/stubs/
    version=$(sed -n 's/^set(SoftFever_VERSION "\(.*\)")$/\1/p' version.inc)
    slic3r_version=$(sed -n 's/^set(SLIC3R_VERSION "\(.*\)")$/\1/p' version.inc)
    cat > config-rules-src/gen/libslic3r_version.h <<VERSION_H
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
    ln -s ${source}/src/slic3r/GUI/ConfigManipulation.cpp config-rules-src/gen/ConfigManipulation.cpp
    awk '
      /if \(opt_key == "enable_prime_tower"\) \{/ {on=1}
      on {print}
      on && /std::string opt_key_without_idx = opt_key\.substr/ {exit}
    ' ${source}/src/slic3r/GUI/Tab.cpp | awk '/std::string opt_key_without_idx = opt_key\.substr/{exit} {print}' > config-rules-src/gen/tab_change_span.inc
    # Slice (d) filament page spans from the same pinned Tab.cpp.
    awk 'NR>=6760 && NR<=7124' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/printer_toggle_span.inc
    awk 'NR>=6651 && NR<=6685' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/printer_input_shaper_types_span.inc
    awk 'NR>=6690 && NR<=6747' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/printer_update_input_shaper_span.inc
    awk 'NR>=6752 && NR<=6755' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/printer_on_gcode_flavor_changed_span.inc
    awk 'NR>=7230 && NR<=7251' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/printer_update_fff_span.inc
    awk 'NR>=7130 && NR<=7183' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/printer_on_value_change_span.inc
    { awk 'NR>=2125 && NR<=2151' ${source}/src/slic3r/GUI/Tab.cpp; awk 'NR>=2170 && NR<=2192' ${source}/src/slic3r/GUI/Tab.cpp; awk 'NR>=2231 && NR<=2253' ${source}/src/slic3r/GUI/Tab.cpp; awk 'NR>=2575 && NR<=2656' ${source}/src/slic3r/GUI/Tab.cpp; } > config-rules-src/gen/printer_tab_change_span.inc
    awk 'NR>=4651 && NR<=4780' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/filament_overrides_span.inc
    awk 'NR>=5200 && NR<=5349' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/filament_toggle_span.inc
    awk 'NR>=5354 && NR<=5372' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/filament_update_span.inc
    awk 'NR>=5389 && NR<=5446' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/filament_on_value_change_span.inc
    awk 'NR>=2235 && NR<=2244' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/filament_tab_diameter_span.inc
    awk 'NR>=2559 && NR<=2571' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/filament_tab_long_retractions_span.inc
    # Slice (e) printer page spans from the same pinned Tab.cpp.
    awk 'NR>=6651 && NR<=6685' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/printer_input_shaper_types_span.inc
    awk 'NR>=6690 && NR<=6747' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/printer_input_shaper_menu_span.inc
    awk 'NR>=6760 && NR<=7124' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/printer_toggle_span.inc
    awk 'NR>=7130 && NR<=7183' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/printer_on_value_change_span.inc
    awk 'NR>=7203 && NR<=7253' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/printer_update_fff_span.inc
    awk 'NR>=5912 && NR<=5935' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/printer_extruders_count_changed_span.inc
    awk 'NR>=2125 && NR<=2664' ${source}/src/slic3r/GUI/Tab.cpp > config-rules-src/gen/printer_tab_change_span.inc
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
      -Iconfig-rules-src/stubs
      -Iconfig-rules-src/gen
      -I${source}/src
      -I${source}/src/slic3r/GUI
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
    compile config-rules.cpp config-rules -O2
    compile config-rules-src/gen/ConfigManipulation.cpp ConfigManipulation -O2
    compile ${source}/src/libslic3r/Polygon.cpp Polygon -O2
    compile ${source}/src/libslic3r/LocalesUtils.cpp LocalesUtils -O2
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
      echo "config-rules compile failed" >&2
      exit 1
    fi
    "$CXX" -Wl,--gc-sections obj/*.o \
      -L${boost}/lib \
      -Wl,--start-group \
      -lboost_log -lboost_log_setup -lboost_thread -lboost_filesystem \
      -lboost_nowide -lboost_chrono -lboost_atomic -lboost_date_time \
      -Wl,--end-group -lpthread -ldl \
      -o config-rules-actions
    runHook postBuild
  '';
  installPhase = ''
    mkdir -p $out/bin $out/share/config-rules
    install -m755 config-rules-actions $out/bin/config-rules-actions
    # Lambda names carry the path of the source, which would put the whole tree into the CI image.
    ${pkgs.removeReferencesTo}/bin/remove-references-to -t ${source} $out/bin/config-rules-actions
    printf '%s\n' '${pin}' > $out/share/config-rules/source-pin
  '';
  postBuild = "";
  postInstall = "";
  preFixup = "";
  dontWrapGApps = true;
  dontStrip = true;
  separateDebugInfo = false;
} // affinity)
