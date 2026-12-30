#pragma once
#include "wx/string.h"
#define _L(x) wxString(x)
#define _(x) (x)
#define L(x) wxString(x)
inline wxString from_u8(const std::string& s){return wxString(s);}
