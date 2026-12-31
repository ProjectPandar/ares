#pragma once
#include <cstdio>
namespace boost { namespace nowide {
inline std::FILE *fopen(const char *name, const char *mode) { return std::fopen(name, mode); }
} }
