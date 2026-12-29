# Detached settings-search oracle on OrcaSlicer 2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).
# Cuts original fts_fuzzy_match.h, ASCIIFolding.cpp fold_to_ascii and SettingsIndex/Search rules
# into a standalone C++ probe against the 2.5.5 PrintConfigDef + layout catalog.
#   ORCA_PROCGCODE_NIXPKGS=/nix/store/...-source \
#   ORCA_BUILD_TASKSET=0-3 nix-build --impure --no-out-link --file tools/chain-probe/settings-search.nix
let
  nixpkgs = builtins.getEnv "ORCA_PROCGCODE_NIXPKGS";
  pkgs = import nixpkgs {};
  cpus = builtins.getEnv "ORCA_BUILD_TASKSET";
  affinity = pkgs.lib.optionalAttrs (cpus != "") {
    realBuilder = "${pkgs.util-linux}/bin/taskset";
    args = [ "-c" cpus "${pkgs.bash}/bin/bash" "-e"
      "${pkgs.path}/pkgs/stdenv/generic/source-stdenv.sh"
      "${pkgs.path}/pkgs/stdenv/generic/default-builder.sh" ];
  };
  pin = "3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a";
  source = pkgs.fetchzip {
    name = pin;
    url = "https://codeload.github.com/SoftFever/OrcaSlicer/tar.gz/${pin}";
    extension = "tar.gz";
    hash = "sha256-ekzjq69gqryz6uIttHbKlT+MRdQIUgfu2HAGFQ2XEI8=";
  };
  # Existing generated layout/configdef sources: single source of 2.5.5 names.
  processLayout = builtins.path { path = ../../web/app/src/sidebar/processLayout.ts; name = "processLayout.ts"; };
  presetLayout = builtins.path { path = ../../web/app/src/sidebar/presetLayout.ts; name = "presetLayout.ts"; };
  configdef = builtins.path {
    path = ../../crates/ares-core/src/options/registry/definitions/print_config_def.json.deflate;
    name = "print_config_def.json.deflate";
  };
in
assert nixpkgs != "";
assert cpus == "" || builtins.match "[0-9]+-[0-9]+" cpus != null;
pkgs.stdenv.mkDerivation (affinity // {
  pname = "orca-settings-search-probe";
  version = pin;
  dontUnpack = true;
  nativeBuildInputs = [ pkgs.gcc pkgs.nodejs_22 ];
  buildInputs = [ pkgs.nlohmann_json ];
  buildPhase = ''
    runHook preBuild
    mkdir -p build
    node ${./extract-settings-search-options.mjs} \
      --orca ${source} --configdef ${configdef} \
      --process ${processLayout} --presets ${presetLayout} --out build
    g++ -std=c++17 -O2 -Ibuild -I${pkgs.nlohmann_json}/include \
      ${./settings-search-probe.cpp} build/Utils/ASCIIFolding_fold.cpp -o build/settings-search-probe
    ./build/settings-search-probe build/catalog.json build/queries.json build/oracle.json
    runHook postBuild
  '';
  installPhase = ''
    mkdir -p $out/bin $out/share/orca-settings-search
    install -m755 build/settings-search-probe $out/bin/
    cp build/catalog.json build/queries.json build/oracle.json $out/share/orca-settings-search/
    printf '%s\n' '${pin}' > $out/share/orca-settings-search/source-pin
  '';
})
