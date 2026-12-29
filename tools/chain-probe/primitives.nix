let
  nixpkgs = builtins.getEnv "ORCA_PROCGCODE_NIXPKGS";
  pkgs = import nixpkgs {};
  expat = pkgs.expat.overrideAttrs (old: {
    version = "2.10.0";
    src = pkgs.fetchurl {
      url = "https://github.com/libexpat/libexpat/releases/download/R_2_10_0/expat-2.10.0.tar.gz";
      hash = "sha256-VGajQfnGku96lYpogTEb5Zf44c40WYTPeEFPVHk96kw=";
    };
  });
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
  python = pkgs.stdenv.mkDerivation ({
    pname = "python-primitives-probe";
    version = "3.12.13";
    src = pkgs.fetchurl {
      url = "https://www.python.org/ftp/python/3.12.13/Python-3.12.13.tar.xz";
      hash = "sha256-wIvGWoGXHB3VeDGCgmUDNpRmx+ZzdNFkZRmt8FIHtoQ=";
    };
    configureFlags = [ "--enable-shared" "--without-ensurepip" ];
    buildInputs = [ pkgs.zlib pkgs.libffi pkgs.openssl ];
  } // affinity);
  slvs = pkgs.stdenv.mkDerivation ({
    pname = "libslvs-primitives-probe";
    version = "4d870452";
    src = pkgs.fetchurl {
      url = "https://github.com/JacobStoren/SolveSpaceLib/archive/4d8704523e4bf212fadf5189f92484244f670fea.zip";
      hash = "sha256-HEvd6cPG7yDqS1C3NgHeVnafLrExs2kn18ZInxAubDA=";
    };
    nativeBuildInputs = [ pkgs.cmake pkgs.unzip ];
    postPatch = "cp ${source}/deps/SLVS/CMakeLists.txt.in CMakeLists.txt";
  } // affinity);
  ilmBase = pkgs.writeTextDir "lib/cmake/IlmBase/IlmBaseConfig.cmake" ''
    if(NOT TARGET IlmBase::Half)
      add_library(IlmBase::Half INTERFACE IMPORTED)
    endif()
    set(IlmBase_FOUND TRUE)
  '';
  injection = pkgs.writeText "primitives-probe.cmake" ''
    if(PROJECT_NAME STREQUAL "libslic3r")
      function(orcaslicer_copy_sos target config postfix output_sos)
        set(''${output_sos} "" PARENT_SCOPE)
      endfunction()
    endif()
  '';
in
assert nixpkgs != "";
assert cpus == "" || builtins.match "[0-9]+-[0-9]+" cpus != null;
pkgs.orca-slicer.overrideAttrs (old: {
  pname = "orca-primitives-probe";
  version = pin;
  src = source;
  patches = [ ./primitives.patch ];
  prePatch = ''
    substituteInPlace src/libslic3r/Feature/FuzzySkin/FuzzySkin.cpp --replace-fail 'libnoise/' 'noise/'
  '';
  postPatch = ''
    cp ${./primitives.cpp} primitives.cpp
    ${python}/bin/python3 ${./primitives-cut.py} src/slic3r/GUI/GUI_ObjectList.cpp primitives-extracted.inc
    printf '#define ORCA_SOURCE_PIN "%s"\n' '${pin}' > primitives-source-pin.hpp
  '';
  buildInputs = (builtins.filter
    (p: !(builtins.elem (pkgs.lib.getName p) [ "cgal" "opencascade-occt" "expat" ]))
    old.buildInputs) ++ [ pkgs.cgal pkgs.opencascade-occt expat pkgs.assimp pkgs.libdatachannel slvs python ];
  nativeBuildInputs = old.nativeBuildInputs ++ [ python ];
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
    cmake --build . --target primitives.cpp.o
    cmake --build . --target primitives-probe --parallel "$NIX_BUILD_CORES"
    runHook postBuild
  '';
  postBuild = "";
  doCheck = false;
  installPhase = ''
    mkdir -p $out/bin $out/share/primitives-probe
    install -m755 primitives-probe $out/bin/primitives-probe
    cp -r ../resources $out/share/primitives-probe/resources
    printf '%s\n' '${pin}' > $out/share/primitives-probe/source-pin
  '';
  postInstall = "";
  preFixup = "";
  dontWrapGApps = true;
  dontStrip = true;
  separateDebugInfo = false;
} // affinity)
