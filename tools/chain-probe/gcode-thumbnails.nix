# Extend the pinned Native derivation with a headless thumbnail observer.
let
  pin = "3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a";
in
(import ./merged-oracle.nix).overrideAttrs (old: {
  pname = "orca-slicer-gcode-thumbnail-observer";
  postPatch = (old.postPatch or "") + ''
    cp ${./gcode-thumbnails.cpp} src/gcode-thumbnail-observer.cpp
    cat >> CMakeLists.txt <<'CMAKE'
    add_executable(gcode-thumbnail-observer src/gcode-thumbnail-observer.cpp)
    target_include_directories(gcode-thumbnail-observer PRIVATE "''${CMAKE_SOURCE_DIR}/src" "''${CMAKE_BINARY_DIR}/src")
    target_link_libraries(gcode-thumbnail-observer PRIVATE libslic3r)
    install(TARGETS gcode-thumbnail-observer RUNTIME DESTINATION bin COMPONENT thumbnail-observer)
    CMAKE
  '';
  buildFlags = [ "gcode-thumbnail-observer" ];
  installPhase = ''
    cmake --install . --component thumbnail-observer
    mkdir -p $out/share/gcode-thumbnail-observer
    printf '%s\n' '${pin}' > $out/share/gcode-thumbnail-observer/source-pin
  '';
  postInstall = "";
  postFixup = "";
  dontWrapGApps = true;
})
