# Shared packages for recipes that build libslic3r with OrcaSlicer 2.5.5.
{ pkgs, affinity ? { }, source }:
let
  expat = import ./expat.nix { inherit pkgs; };
  python = pkgs.python312;
  slvs = pkgs.stdenv.mkDerivation (affinity // {
    pname = "libslvs-orca-250";
    version = "4d870452";
    src = pkgs.fetchurl {
      url = "https://github.com/JacobStoren/SolveSpaceLib/archive/4d8704523e4bf212fadf5189f92484244f670fea.zip";
      hash = "sha256-HEvd6cPG7yDqS1C3NgHeVnafLrExs2kn18ZInxAubDA=";
    };
    nativeBuildInputs = [ pkgs.cmake pkgs.unzip ];
    postPatch = "cp ${source}/deps/SLVS/CMakeLists.txt.in CMakeLists.txt";
  });
  ilmBase = pkgs.writeTextDir "lib/cmake/IlmBase/IlmBaseConfig.cmake" ''
    if(NOT TARGET IlmBase::Half)
      add_library(IlmBase::Half INTERFACE IMPORTED)
    endif()
    set(IlmBase_FOUND TRUE)
  '';
in
{ inherit expat python slvs ilmBase; }
