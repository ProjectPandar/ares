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
in
assert nixpkgs != "";
assert cpus == "" || builtins.match "[0-9]+-[0-9]+" cpus != null;
pkgs.clangStdenv.mkDerivation ({
  pname = "orca-measure-probe";
  version = pin;
  src = source;
  buildInputs = [ pkgs.boost186.dev pkgs.cereal pkgs.eigen_5 pkgs.onetbb ];
  env = {
    NIX_CFLAGS_COMPILE = toString [
      "-Wno-ignored-attributes"
      "-Wno-error=incompatible-pointer-types"
      "-Wno-error=format-security"
      "-Wno-uninitialized"
      "-Wno-unused-result"
      "-Wno-deprecated-declarations"
      "-Wno-format-overflow"
      "-DBOOST_ALLOW_DEPRECATED_HEADERS"
      "-DBOOST_MATH_DISABLE_STD_FPCLASSIFY"
      "-DBOOST_MATH_NO_LONG_DOUBLE_MATH_FUNCTIONS"
      "-DBOOST_MATH_DISABLE_FLOAT128"
      "-DBOOST_MATH_NO_QUAD_SUPPORT"
      "-DBOOST_MATH_MAX_FLOAT128_DIGITS=0"
      "-DBOOST_CSTDFLOAT_NO_LIBQUADMATH_SUPPORT"
      "-DBOOST_MATH_DISABLE_FLOAT128_BUILTIN_FPCLASSIFY"
    ];
  };
  buildPhase = ''
    runHook preBuild
    printf '%s\n' '#define SLIC3R_VERSION "2.5.5"' '#define SLIC3R_APP_NAME "OrcaSlicer"' > libslic3r_version.h
    CXXFLAGS="-std=c++17 -O3 -DNDEBUG -ffunction-sections -fdata-sections -I. -Isrc -Ideps_src -I${pkgs.eigen_5}/include/eigen3 -I${pkgs.lib.getDev pkgs.boost186}/include -I${pkgs.cereal}/include -I${pkgs.lib.getDev pkgs.onetbb}/include $NIX_CFLAGS_COMPILE"
    $CXX $CXXFLAGS -c src/libslic3r/Measure.cpp -o Measure.o
    $CXX $CXXFLAGS -c src/libslic3r/Geometry/Circle.cpp -o Circle.o
    cp ${./assembly-probe.hpp} assembly-probe.hpp
    $CXX $CXXFLAGS -c ${./measure-probe.cpp} -o Probe.o
    ${pkgs.python312}/bin/python3 ${./measure-probe-cut.py} src/libslic3r/TriangleMesh.cpp src/libslic3r/MeshSplitImpl.hpp measure-probe-cut.cpp
    $CXX $CXXFLAGS -I. -c measure-probe-cut.cpp -o Cut.o
    ${pkgs.python312}/bin/python3 ${./measure-probe-actions-cut.py} src/slic3r/GUI/Gizmos/GLGizmoMeasure.cpp src/libslic3r/Geometry.cpp measure-probe-actions-cut.cpp
    $CXX $CXXFLAGS -I. -c measure-probe-actions-cut.cpp -o Actions.o
    $CXX -Wl,--gc-sections -o measure-probe Measure.o Circle.o Probe.o Cut.o Actions.o -L${pkgs.onetbb}/lib -ltbb -pthread
    runHook postBuild
  '';
  doCheck = false;
  installPhase = ''
    mkdir -p $out/bin $out/share/measure-probe
    install -m755 measure-probe $out/bin/measure-probe
    printf '%s\n' '${pin}' > $out/share/measure-probe/source-pin
  '';
} // affinity)
