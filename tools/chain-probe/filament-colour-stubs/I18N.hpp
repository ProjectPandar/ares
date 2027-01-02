#pragma once
#include <wx/string.h>
inline wxString _L(const char *text) { return wxString::FromUTF8(text); }
