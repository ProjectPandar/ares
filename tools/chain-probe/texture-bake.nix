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
  tbbDev = pkgs.lib.getDev pkgs.onetbb;
  boostDev = pkgs.lib.getDev pkgs.boost;
  cerealDev = pkgs.lib.getDev pkgs.cereal;
  opensslDev = pkgs.lib.getDev pkgs.openssl;
in
assert nixpkgs != "";
assert cpus == "" || builtins.match "[0-9]+-[0-9]+" cpus != null;
pkgs.stdenv.mkDerivation ({
  pname = "texture-bake-probe";
  version = pin;
  src = source;
  buildInputs = [ pkgs.eigen pkgs.onetbb pkgs.libpng pkgs.zlib pkgs.boost pkgs.cereal pkgs.openssl ];
  postPatch = ''
    cp ${./texture-bake.cpp} texture-bake.cpp
    cp ${./texture-displacement-slice3.cpp} texture-displacement-slice3.cpp
    cp ${./texture-displacement-paint.cpp} texture-displacement-paint.cpp
    cp ${./texture-displacement-stubs.cpp} texture-displacement-stubs.cpp
    cp ${./libslic3r_version.h} libslic3r_version.h
  '';
  buildPhase = ''
    runHook preBuild
    mkdir -p libslic3r
    cp -r ${source}/src/libslic3r/TextureBake libslic3r/
    cp ${./texture-bake/shim/libslic3r/Point.hpp} libslic3r/Point.hpp
    cp ${./texture-bake/shim/libslic3r/TriangleMesh.hpp} libslic3r/TriangleMesh.hpp
    cp ${./texture-bake/shim/libslic3r/libslic3r.h} libslic3r/libslic3r.h
    cp ${source}/src/libslic3r/PNGReadWrite.hpp libslic3r/PNGReadWrite.hpp
    cp ${source}/src/libslic3r/PNGReadWrite.cpp libslic3r/PNGReadWrite.cpp
    sed -n '55,132p;134,431p;433,641p;643,746p;748,886p;1179,1185p;2163,2455p;2499,2518p;2563,2620p;2622,2712p;3549,3601p' \
      ${source}/src/libslic3r/TextureDisplacement.cpp > oracle-functions.inc
    sed -n '148,215p' ${source}/src/slic3r/Utils/ColorSpaceConvert.cpp > oracle-deltae.inc
    { sed -n '377,387p;5855,5925p;5927,6008p;6010,6026p;6063,6113p' ${source}/src/slic3r/GUI/Gizmos/GLGizmoTextureDisplacement.cpp; } > oracle-palette.inc
    mkdir -p paint-shim/boost/log
    cp ${./texture-bake/shim/boost/log/trivial.hpp} paint-shim/boost/log/trivial.hpp
    REAL_FLAGS="-std=c++17 -O2 -DNDEBUG -ffp-contract=off -I paint-shim -I . -I ${source}/src -I ${source}/src/libslic3r -I ${source}/deps_src -I ${source}/deps_src/libigl -I ${boostDev}/include -I ${cerealDev}/include -I ${tbbDev}/include -I ${opensslDev}/include -I ${pkgs.eigen}/include/eigen3"
    g++ $REAL_FLAGS -c ${source}/src/libslic3r/TriangleSelector.cpp -o TriangleSelector.o
    g++ $REAL_FLAGS -c texture-displacement-paint.cpp -o texture-displacement-paint.o
    g++ $REAL_FLAGS -c texture-displacement-stubs.cpp -o texture-displacement-stubs.o
    g++ $REAL_FLAGS -c ${source}/src/libslic3r/FilamentMixer.cpp -o FilamentMixer.o
    g++ $REAL_FLAGS -c ${source}/src/libslic3r/ColorDecomposeRecipe.cpp -o ColorDecomposeRecipe.o
    g++ -std=c++17 -O2 -DNDEBUG -ffp-contract=off \
      -I . -I ${./texture-bake/shim} -I ${pkgs.eigen}/include/eigen3 -I ${tbbDev}/include \
      texture-bake.cpp libslic3r/TextureBake/TextureBakeIndex.cpp \
      libslic3r/TextureBake/TextureBakeMesh.cpp libslic3r/TextureBake/TextureBakeDisplace.cpp \
      libslic3r/TextureBake/TextureBakeSubdivide.cpp libslic3r/TextureBake/TextureBakeRegularize.cpp \
      libslic3r/TextureBake/TextureBakeRelocate.cpp libslic3r/TextureBake/TextureBakeFlip.cpp \
      libslic3r/TextureBake/TextureBakeRepair.cpp libslic3r/TextureBake/TextureBakeDecimate.cpp \
      libslic3r/TextureBake/TextureBakePipeline.cpp libslic3r/TextureBake/TextureBakeDebug.cpp \
      libslic3r/PNGReadWrite.cpp texture-displacement-slice3.cpp \
      TriangleSelector.o texture-displacement-paint.o texture-displacement-stubs.o FilamentMixer.o ColorDecomposeRecipe.o \
      -L ${pkgs.onetbb}/lib -ltbb -Wl,-rpath,${pkgs.onetbb}/lib \
      -L ${pkgs.libpng}/lib -L ${pkgs.zlib}/lib -lpng -lz -Wl,-rpath,${pkgs.libpng}/lib -Wl,-rpath,${pkgs.zlib}/lib \
      -o texture-bake
    runHook postBuild
  '';
  installPhase = ''
    mkdir -p $out/bin $out/share/texture-bake
    install -m755 texture-bake $out/bin/texture-bake
    mkdir -p $out/bin/resources/filament_mixing
    cp ${source}/resources/filament_mixing/standard_color_recipes.json $out/bin/resources/filament_mixing/standard_color_recipes.json
    ${pkgs.removeReferencesTo}/bin/remove-references-to -t ${source} $out/bin/texture-bake
    printf '%s\n' '${pin}' > $out/share/texture-bake/source-pin
  '';
  dontStrip = true;
  separateDebugInfo = false;
} // affinity)
