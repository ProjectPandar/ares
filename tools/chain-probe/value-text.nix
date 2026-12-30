# Real-source value-text probe: compiles the pinned ConfigValueFormatter
# get_string_value, the SettingsIndex variant rule and the label rule span
# with stub wx/GUI headers and libslic3r config sources.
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
  pname = "orca-value-text";
  version = pin;
  src = source;
  patches = [];
  prePatch = "";
  postPatch = ''
    cp ${./value-text.cpp} value-text.cpp
    mkdir -p value-text-src/stubs value-text-src/gen
    cp -r ${./value-text/stubs}/. value-text-src/stubs/
    version=$(sed -n 's/^set(SoftFever_VERSION "\(.*\)")$/\1/p' version.inc)
    slic3r_version=$(sed -n 's/^set(SLIC3R_VERSION "\(.*\)")$/\1/p' version.inc)
    cat > value-text-src/gen/libslic3r_version.h <<VERSION_H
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
    cut_fn() {
      awk -v pat="$1" '
        $0 ~ "^" pat {on=1; depth=0; seen=0}
        on {
          line=$0; o=gsub(/\{/,"{",line); c=gsub(/\}/,"}",line); depth+=o-c; print;
          if (o>0) seen=1;
          if (seen && depth==0) exit;
        }
      ' "$2"
    }
    {
      sed -n '1,20p' ${source}/src/slic3r/GUI/ConfigValueFormatter.cpp
      echo 'namespace Slic3r { namespace GUI {'
      cut_fn 'std::string get_pure_opt_key' ${source}/src/slic3r/GUI/ConfigValueFormatter.cpp
      cut_fn 'wxString get_string_from_enum' ${source}/src/slic3r/GUI/ConfigValueFormatter.cpp
      cut_fn 'wxString get_string_value' ${source}/src/slic3r/GUI/ConfigValueFormatter.cpp
      echo '}}'
    } > value-text-src/gen/ConfigValueFormatter.cpp
    {
      cut_fn 'wxString double_to_string' ${source}/src/slic3r/GUI/Field.cpp
      cut_fn 'wxString get_thumbnails_string' ${source}/src/slic3r/GUI/Field.cpp
    } > value-text-src/gen/field_helpers.inc
    awk '
      /^        auto variant_key      = Preset::get_iot_type_string/ {on=1}
      on {print}
      on && /^            m_presetitems.push_back\(pi\);/ {print "        }"; exit}
    ' ${source}/src/slic3r/GUI/UnsavedChangesDialog.cpp > value-text-src/gen/label_rule.inc
  '';
  buildInputs = builtins.filter
    (dep: !(pkgs.lib.isDerivation dep && pkgs.lib.getName dep == "expat"))
    old.buildInputs ++ [ shared.expat ];
  configurePhase = ":";
  buildPhase = ''
    runHook preBuild
    mkdir -p obj
    cxxflags=(
      -std=c++17 -O0 -ffunction-sections -fdata-sections -w -DBOOST_LOG_DLL
      -Ivalue-text-src/stubs
      -Ivalue-text-src/gen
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
    compile value-text.cpp value-text -O2
    compile value-text-src/gen/ConfigValueFormatter.cpp ConfigValueFormatter -O2
    compile ${source}/src/libslic3r/Config.cpp Config
    compile ${source}/src/libslic3r/PrintConfig.cpp PrintConfig
    compile ${source}/src/libslic3r/MaterialType.cpp MaterialType
    status=0
    for pid in "''${pids[@]}"; do
      wait "$pid" || status=1
    done
    if [ "$status" -ne 0 ]; then
      echo "value-text compile failed" >&2
      exit 1
    fi
    "$CXX" -Wl,--gc-sections obj/*.o \
      -L${boost}/lib \
      -Wl,--start-group \
      -lboost_log -lboost_log_setup -lboost_thread -lboost_filesystem \
      -lboost_nowide -lboost_chrono -lboost_atomic -lboost_date_time \
      -Wl,--end-group -lpthread -ldl \
      -o value-text
    runHook postBuild
  '';
  installPhase = ''
    mkdir -p $out/bin $out/share/value-text
    install -m755 value-text $out/bin/value-text
    printf '%s\n' '${pin}' > $out/share/value-text/source-pin
  '';
  postBuild = "";
  postInstall = "";
  preFixup = "";
  postFixup = ''
    ${pkgs.removeReferencesTo}/bin/remove-references-to -t ${source} $out/bin/value-text
  '';
  dontWrapGApps = true;
  dontStrip = true;
  separateDebugInfo = false;
} // affinity)
