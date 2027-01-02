{
  description = "Ares development shell";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    { nixpkgs, rust-overlay, ... }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs {
        inherit system;
        overlays = [ rust-overlay.overlays.default ];
      };
      inherit (pkgs) lib;

      # Same pins as the CI toolchain image (scripts/ci/toolchain-image.env).
      pins = lib.pipe ./scripts/ci/toolchain-image.env [
        builtins.readFile
        (lib.splitString "\n")
        (map (builtins.match ''([A-Z0-9_]+)="([^"]*)"''))
        (builtins.filter (m: m != null))
        (map (m: lib.nameValuePair (builtins.elemAt m 0) (builtins.elemAt m 1)))
        builtins.listToAttrs
      ];

      rust = (pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml).override {
        targets = [
          "wasm32-unknown-unknown"
          "x86_64-pc-windows-msvc"
          "aarch64-apple-darwin"
        ];
      };

      prebuilt =
        {
          pname,
          version,
          url,
          sha256,
          install,
        }:
        pkgs.stdenv.mkDerivation {
          inherit pname version;
          src = pkgs.fetchurl { inherit url sha256; };
          sourceRoot = ".";
          nativeBuildInputs = [ pkgs.autoPatchelfHook ];
          buildInputs = [ pkgs.stdenv.cc.cc.lib ];
          dontStrip = true;
          installPhase = install;
        };

      bun = prebuilt {
        pname = "bun";
        version = pins.BUN_CANARY_VERSION;
        url = "https://registry.npmjs.org/@oven/bun-linux-x64/-/bun-linux-x64-${pins.BUN_CANARY_VERSION}.tgz";
        sha256 = pins.BUN_CANARY_SHA256;
        install = ''
          install -Dm755 package/bin/bun $out/bin/bun
          ln -s bun $out/bin/bunx
        '';
      };

      cargo-nextest = prebuilt {
        pname = "cargo-nextest";
        version = pins.NEXTEST_VERSION;
        url = "https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-${pins.NEXTEST_VERSION}/cargo-nextest-${pins.NEXTEST_VERSION}-x86_64-unknown-linux-gnu.tar.gz";
        sha256 = pins.NEXTEST_SHA256;
        install = "install -Dm755 cargo-nextest $out/bin/cargo-nextest";
      };

      wasm-bindgen = prebuilt {
        pname = "wasm-bindgen";
        version = pins.WASM_BINDGEN_VERSION;
        url = "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/${pins.WASM_BINDGEN_VERSION}/wasm-bindgen-${pins.WASM_BINDGEN_VERSION}-x86_64-unknown-linux-musl.tar.gz";
        sha256 = pins.WASM_BINDGEN_SHA256;
        install = ''
          install -Dm755 -t $out/bin \
            wasm-bindgen-${pins.WASM_BINDGEN_VERSION}-x86_64-unknown-linux-musl/wasm-bindgen \
            wasm-bindgen-${pins.WASM_BINDGEN_VERSION}-x86_64-unknown-linux-musl/wasm-bindgen-test-runner
        '';
      };

      wasm-opt = prebuilt {
        pname = "binaryen";
        version = pins.WASM_OPT_VERSION;
        url = "https://github.com/WebAssembly/binaryen/releases/download/version_${pins.WASM_OPT_VERSION}/binaryen-version_${pins.WASM_OPT_VERSION}-x86_64-linux.tar.gz";
        sha256 = pins.WASM_OPT_SHA256;
        install = ''
          install -Dm755 binaryen-version_${pins.WASM_OPT_VERSION}/bin/wasm-opt $out/bin/wasm-opt
        '';
      };

      hk = prebuilt {
        pname = "hk";
        version = pins.HK_VERSION;
        url = "https://github.com/jdx/hk/releases/download/v${pins.HK_VERSION}/hk-x86_64-unknown-linux-gnu.tar.gz";
        sha256 = pins.HK_SHA256;
        install = "install -Dm755 hk $out/bin/hk";
      };
    in
    {
      devShells.${system}.default = pkgs.mkShell {
        packages = [
          rust
          cargo-nextest
          wasm-bindgen
          wasm-opt
          bun
          hk
          pkgs.python312
          pkgs.nodejs_22
          pkgs.git
          pkgs.jq
          pkgs.zstd
          pkgs.util-linux
        ];
      };
    };
}
