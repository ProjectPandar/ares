let
  nixpkgs = builtins.getEnv "ORCA_PROCGCODE_NIXPKGS";
  source = builtins.getEnv "ORCA_255_UPSTREAM";
  pkgs = import nixpkgs {};
  tbbDev = pkgs.lib.getDev pkgs.onetbb;
  upstream = builtins.toPath source;
in
assert nixpkgs != "";
assert source != "";
pkgs.stdenv.mkDerivation {
  pname = "simplify-mesh-probe";
  version = "2.5.5";
  src = ./.;
  buildInputs = [ pkgs.eigen pkgs.onetbb ];
  unpackPhase = ":";
  buildPhase = ''
    runHook preBuild
    cp ${./simplify-mesh.cpp} simplify-mesh.cpp
    cp ${builtins.path { path = upstream + "/src/libslic3r/QuadricEdgeCollapse.cpp"; name = "QuadricEdgeCollapse.cpp"; }} QuadricEdgeCollapse.cpp
    cp ${builtins.path { path = upstream + "/src/libslic3r/QuadricEdgeCollapse.hpp"; name = "QuadricEdgeCollapse.hpp"; }} QuadricEdgeCollapse.hpp
    cp ${builtins.path { path = upstream + "/src/libslic3r/MutablePriorityQueue.hpp"; name = "MutablePriorityQueue.hpp"; }} MutablePriorityQueue.hpp
    g++ -std=c++17 -O2 -DNDEBUG \
      -I ${./simplify-mesh/shim} -I . \
      -I ${pkgs.eigen}/include/eigen3 -I ${tbbDev}/include \
      simplify-mesh.cpp QuadricEdgeCollapse.cpp \
      -L ${pkgs.onetbb}/lib -ltbb -Wl,-rpath,${pkgs.onetbb}/lib \
      -o simplify-mesh
    runHook postBuild
  '';
  installPhase = ''
    mkdir -p $out/bin
    install -m755 simplify-mesh $out/bin/simplify-mesh
  '';
  dontStrip = true;
}
