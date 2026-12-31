#pragma once
#include "wx/string.h"
namespace wxNumberFormatter {
enum Style { Style_None = 0 };
inline wxString ToString(double value, int precision, Style) {
    char buf[128];
    std::snprintf(buf, sizeof(buf), "%.*f", precision, value);
    return wxString(buf);
}
inline char GetDecimalSeparator() { return '.'; }
}
