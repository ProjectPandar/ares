# Headless calibration oracle: pinned OrcaSlicer v2.5.5 libslic3r with a
# small executable that calls Print::set_calib_params + process + export_gcode.
let
  recipe = builtins.getEnv "ORCA_CALIBRATION_BASE_RECIPE";
in
assert recipe != "";
(import (builtins.toPath recipe)).overrideAttrs (old: {
  pname = "orca-calibration-observer";
  postPatch = (old.postPatch or "") + ''
    cp ${./calibration.cpp} src/calibration-observer.cpp
    python3 ${./calibration-cut.py} . src/calibration-extracted.inc
    cat >> CMakeLists.txt <<'CMAKE'
    add_executable(calibration-probe src/calibration-observer.cpp)
    target_include_directories(calibration-probe PRIVATE "''${CMAKE_SOURCE_DIR}/src" "''${CMAKE_BINARY_DIR}/src")
    target_link_libraries(calibration-probe PRIVATE libslic3r)
    install(TARGETS calibration-probe RUNTIME DESTINATION bin COMPONENT calibration-probe)
    CMAKE
  '';
  buildFlags = [ "calibration-probe" ];
  installPhase = ''
    cmake --install . --component calibration-probe
    mkdir -p $out/share/calibration-observer
    printf '%s\n' '3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a' > $out/share/calibration-observer/source-pin
  '';
  postInstall = "";
  postFixup = "";
  dontWrapGApps = true;
})
