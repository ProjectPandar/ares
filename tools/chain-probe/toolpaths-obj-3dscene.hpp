#pragma once
#include "libslic3r/Color.hpp"
extern float FullyTransparentMaterialThreshold;
extern float FullTransparentModdifiedToFixAlpha;
Slic3r::ColorRGBA adjust_color_for_rendering(const Slic3r::ColorRGBA &colors);
