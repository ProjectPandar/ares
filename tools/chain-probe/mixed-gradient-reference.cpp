// Prints sample_gradient_curve values of the original FilamentMixer.cpp at every 16th of
// 257 samples (t = i / 256). Build from the repo root with the Nix boost/eigen/cereal/tbb
// include paths and a generated libslic3r_version.h, then run:
//   g++ -std=c++17 -Wno-alloc-size-larger-than -ffunction-sections -fdata-sections \
//     -I <libslic3r_version dir> -I OrcaSlicer/src -I OrcaSlicer/src/libslic3r \
//     -I OrcaSlicer/src/libslic3r/Utils -I OrcaSlicer/deps_src \
//     -I <boost>/include -I <eigen>/include/eigen3 -I <cereal>/include -I <tbb>/include \
//     tools/chain-probe/mixed-gradient-reference.cpp OrcaSlicer/src/libslic3r/FilamentMixer.cpp \
//     -Wl,--gc-sections -o /tmp/mixed-gradient-reference && /tmp/mixed-gradient-reference
#include "libslic3r/FilamentMixer.hpp"
#include "libslic3r/LocalesUtils.hpp"

#include <cmath>
#include <cstdio>

namespace Slic3r {
CNumericLocalesSetter::CNumericLocalesSetter() {}
CNumericLocalesSetter::~CNumericLocalesSetter() {}
} // namespace Slic3r

int main() {
    using namespace Slic3r;
    const double nan = NAN;
    GradientCurve range;
    range.points = {{0.0, static_cast<double>(0.2f), nan, nan}, {1.0, static_cast<double>(0.8f), nan, nan}};
    GradientCurve custom;
    custom.points = {{0.0, 0.15, nan, nan},
                     {0.25, 0.35, nan, nan},
                     {0.75, 0.75, nan, nan},
                     {1.0, 0.85, nan, nan}};
    GradientCurve tangents;
    tangents.points = {{0.0, 0.15, -1.0, 0.0},
                       {0.25, 0.35, 0.8, 0.8},
                       {0.75, 0.75, 0.5, -0.5},
                       {1.0, 0.85, 0.0, 1.0}};
    const GradientCurve *curves[3] = {&range, &custom, &tangents};
    const char *names[3] = {"range", "custom", "tangents"};
    for (int c = 0; c < 3; c++) {
        printf("    %s: [\n", names[c]);
        for (int i = 0; i <= 256; i += 16) {
            double t = i / 256.0;
            printf("        %.15f,\n", sample_gradient_curve(*curves[c], t));
        }
        printf("    ],\n");
    }
    return 0;
}
