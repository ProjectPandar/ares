# TODO 732 oracle: runs the pinned CreatePresetsDialog.cpp choice/id functions
# linked against the complete libslic3r (recipe structure from w41 published-load.nix).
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
  common = import ./common.nix { inherit pkgs source; };
  expat = common.expat;
  python = common.python;
  slvs = common.slvs;
  ilmBase = common.ilmBase;
  injection = pkgs.writeText "create-presets.cmake" ''
    if(PROJECT_NAME STREQUAL "libslic3r")
      function(orcaslicer_copy_sos target config postfix output_sos)
        set(''${output_sos} "" PARENT_SCOPE)
      endfunction()
    endif()
    if(CMAKE_SOURCE_DIR STREQUAL CMAKE_CURRENT_SOURCE_DIR)
      function(ares_add_create_presets_probe)
        find_package(OpenCV REQUIRED COMPONENTS core imgproc imgcodecs)
        if(NOT TARGET opencv_world)
          add_library(opencv_world INTERFACE)
          target_link_libraries(opencv_world INTERFACE opencv_core opencv_imgproc opencv_imgcodecs)
        endif()
        find_package(EXPAT REQUIRED MODULE)
        find_package(OpenSSL REQUIRED)
        add_executable(create-presets-probe ${./create-presets-probe.cpp})
        target_compile_features(create-presets-probe PRIVATE cxx_std_17)
        target_include_directories(create-presets-probe PRIVATE
          "''${CMAKE_SOURCE_DIR}/src" "''${CMAKE_SOURCE_DIR}/deps_src"
          "''${CMAKE_SOURCE_DIR}/gen" "''${CMAKE_BINARY_DIR}/gen"
          "''${CMAKE_BINARY_DIR}/create-presets-gen" "create-presets-gen")
        target_compile_options(create-presets-probe PRIVATE -O2 -ferror-limit=0)
        target_link_libraries(create-presets-probe PRIVATE libslic3r EXPAT::EXPAT
          OpenSSL::Crypto)
      endfunction()
      cmake_language(DEFER CALL ares_add_create_presets_probe)
    endif()
  '';
in
assert nixpkgs != "";
assert cpus == "" || builtins.match "[0-9]+-[0-9]+" cpus != null;
pkgs.orca-slicer.overrideAttrs (old: {
  pname = "orca-create-presets-actions";
  version = pin;
  src = source;
  patches = [];
  prePatch = ''
    substituteInPlace src/libslic3r/Feature/FuzzySkin/FuzzySkin.cpp --replace-fail 'libnoise/' 'noise/'
    substituteInPlace CMakeLists.txt --replace-fail 'set(_bundled_python_version "3.12.13")' 'set(_bundled_python_version "${python.version}")'
  '';
  postPatch = ''
    cp ${./create-presets-probe.cpp} create-presets-probe.cpp
    cp ${./cut_create_presets.py} cut_create_presets.py
    cp ${./cut_custom_filaments.py} cut_custom_filaments.py
    cp ${./cut_printer_page2.py} cut_printer_page2.py
    mkdir -p create-presets-gen
    ${python}/bin/python3 cut_create_presets.py src/slic3r/GUI/CreatePresetsDialog.cpp > create-presets-gen/OriginalChoices.inc
    ${python}/bin/python3 cut_custom_filaments.py src/slic3r/GUI/WebGuideDialog.cpp > create-presets-gen/CustomFilaments.inc
    ${python}/bin/python3 cut_printer_page2.py src/slic3r/GUI/CreatePresetsDialog.cpp > create-presets-gen/PrinterPage2.inc
    sed -n '232,278p;420,438p;464,475p' src/slic3r/GUI/CreatePresetsDialog.cpp \
      > create-presets-gen/CreatePresetHelpers.inc
    sed -n '2369,2447p' src/slic3r/GUI/CreatePresetsDialog.cpp \
      > create-presets-gen/CreateProcess.inc
  '';
  buildInputs = (builtins.filter
    (p: !(builtins.elem (pkgs.lib.getName p) [ "cgal" "opencascade-occt" "expat" ]))
    old.buildInputs) ++ [ pkgs.cgal pkgs.opencascade-occt expat pkgs.assimp pkgs.libdatachannel slvs python ];
  nativeBuildInputs = old.nativeBuildInputs ++ [ python pkgs.removeReferencesTo ];
  cmakeFlags = old.cmakeFlags ++ [
    "-DSLIC3R_GUI=OFF" "-DSLIC3R_CAD=OFF" "-DSLIC3R_PCH=OFF"
    "-DORCA_BUILD_PYTHON_STUBGEN_MODULE=OFF"
    "-DPython3_ROOT_DIR=${python}"
    "-DORCA_BUNDLED_UV_EXECUTABLE=${pkgs.uv}/bin/uv"
    "-DCMAKE_PROJECT_INCLUDE=${injection}"
    "-DIlmBase_DIR=${ilmBase}/lib/cmake/IlmBase"
    "-DCMAKE_FIND_PACKAGE_PREFER_CONFIG=ON"
    "-DEXPAT_INCLUDE_DIR=${expat.dev}/include"
    "-DEXPAT_LIBRARY=${expat}/lib/libexpat.so"
  ];
  buildPhase = ''
    runHook preBuild
    cmake --build . --target create-presets-probe --parallel "$NIX_BUILD_CORES"
    runHook postBuild
  '';
  postBuild = "";
  doCheck = false;
  installPhase = ''
    mkdir -p $out/bin $out/share/create-presets
    install -m755 create-presets-probe $out/bin/create-presets-probe
    printf '%s\n' '${pin}' > $out/share/create-presets/source-pin
  '';
  postInstall = "";
  postFixup = ''
    remove-references-to -t ${source} $out/bin/create-presets-probe
  '';
  preFixup = "";
  dontWrapGApps = true;
  dontStrip = true;
  separateDebugInfo = false;
} // affinity)
