# Runtime Model::read_from_archive observer. Uses the existing chain-probe
# nixpkgs selector; upstream sources are fetched by immutable revision/hash.
let
  nixpkgs = builtins.getEnv "ORCA_PROCGCODE_NIXPKGS";
  pkgs = import nixpkgs {};
  pin = "3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a";
  source = pkgs.fetchzip {
    name = pin;
    url = "https://codeload.github.com/SoftFever/OrcaSlicer/tar.gz/${pin}";
    extension = "tar.gz";
    hash = "sha256-ekzjq69gqryz6uIttHbKlT+MRdQIUgfu2HAGFQ2XEI8=";
  };
  expat = pkgs.expat.overrideAttrs (old: {
    version = "2.10.0";
    src = pkgs.fetchurl {
      url = "https://github.com/libexpat/libexpat/releases/download/R_2_10_0/expat-2.10.0.tar.gz";
      hash = "sha256-VGajQfnGku96lYpogTEb5Zf44c40WYTPeEFPVHk96kw=";
    };
  });
  python = pkgs.stdenv.mkDerivation {
    pname = "python-triangle-paint";
    version = "3.12.13";
    src = pkgs.fetchurl {
      url = "https://www.python.org/ftp/python/3.12.13/Python-3.12.13.tar.xz";
      sha256 = "c08bc65a81971c1dd5783182826503369466c7e67374d1646519adf05207b684";
    };
    configureFlags = [ "--enable-shared" "--without-ensurepip" ];
    buildInputs = [ pkgs.zlib pkgs.libffi pkgs.openssl ];
  };
  slvs = pkgs.stdenv.mkDerivation {
    pname = "libslvs-triangle-paint";
    version = "4d870452";
    src = pkgs.fetchurl {
      url = "https://github.com/JacobStoren/SolveSpaceLib/archive/4d8704523e4bf212fadf5189f92484244f670fea.zip";
      hash = "sha256-HEvd6cPG7yDqS1C3NgHeVnafLrExs2kn18ZInxAubDA=";
    };
    nativeBuildInputs = [ pkgs.cmake pkgs.unzip ];
    postPatch = "cp ${source}/deps/SLVS/CMakeLists.txt.in CMakeLists.txt";
  };
  ilmBase = pkgs.writeTextDir "lib/cmake/IlmBase/IlmBaseConfig.cmake" ''
    # OpenVDB12 no longer depends on IlmBase; satisfy the bundled old finder.
    if(NOT TARGET IlmBase::Half)
      add_library(IlmBase::Half INTERFACE IMPORTED)
    endif()
    set(IlmBase_FOUND TRUE)
  '';
  injection = pkgs.writeText "triangle-paint.cmake" ''
    if(PROJECT_NAME STREQUAL "libslic3r")
      function(orcaslicer_copy_sos target config postfix output_sos)
        set(''${output_sos} "" PARENT_SCOPE)
      endfunction()
    endif()
    if(CMAKE_SOURCE_DIR STREQUAL CMAKE_CURRENT_SOURCE_DIR)
      function(ares_add_triangle_paint_probe)
        find_package(OpenCV REQUIRED COMPONENTS core imgproc imgcodecs)
        if(NOT TARGET opencv_world)
          add_library(opencv_world INTERFACE)
          target_link_libraries(opencv_world INTERFACE opencv_core opencv_imgproc opencv_imgcodecs)
        endif()
        find_package(EXPAT REQUIRED MODULE)
        add_executable(triangle-paint "''${CMAKE_SOURCE_DIR}/triangle-paint.cpp")
        target_compile_features(triangle-paint PRIVATE cxx_std_17)
        target_include_directories(triangle-paint PRIVATE
          "''${CMAKE_SOURCE_DIR}/src" "''${CMAKE_SOURCE_DIR}/deps_src")
        target_link_libraries(triangle-paint PRIVATE libslic3r EXPAT::EXPAT)
      endfunction()
      cmake_language(DEFER CALL ares_add_triangle_paint_probe)
    endif()
  '';
in
assert nixpkgs != "";
pkgs.orca-slicer.overrideAttrs (old: {
  pname = "orca-triangle-paint";
  version = pin;
  src = source;
  patches = [];
  prePatch = ''
    substituteInPlace src/libslic3r/Feature/FuzzySkin/FuzzySkin.cpp --replace-fail 'libnoise/' 'noise/'
  '';
  postPatch = ''
    cp ${./triangle-paint.cpp} triangle-paint.cpp
    ${python}/bin/python3 ${./triangle-paint-cut.py} src/slic3r/GUI/Gizmos/GLGizmoPainterBase.cpp triangle-paint-extracted.inc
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
    cmake --build . --target triangle-paint --parallel "$NIX_BUILD_CORES"
    runHook postBuild
  '';
  postBuild = "";
  doCheck = false;
  installPhase = ''
    mkdir -p $out/bin $out/share/triangle-paint
    install -m755 triangle-paint $out/bin/triangle-paint
    cp -r ../resources $out/share/triangle-paint/resources
    printf '%s\n' '${pin}' > $out/share/triangle-paint/source-pin
  '';
  postInstall = "";
  preFixup = "";
  dontWrapGApps = true;
  dontStrip = true;
  separateDebugInfo = false;
})
