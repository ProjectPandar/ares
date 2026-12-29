#pragma once
#define slic3r_GUI_I18N_hpp_
#define slic3r_GUI_App_hpp_
#define slic3r_MsgDialog_hpp_
#define slic3r_Plater_hpp_
#define SLIC3R_GUI_FIELD_HPP
#define slic3r_GUI_hpp_
#define slic3r_GUI_format_hpp_
#include "wx/string.h"
#include "wx/msgdlg.h"
#define _L(x) wxString(x)
#define _(x) (x)
#define L(x) wxString(x)
#include "MsgDialog.hpp"
#include "Plater.hpp"
#include "Field.hpp"
#include "GUI.hpp"
#include "BeltBrim.hpp"
#include "GUI_App.hpp"

struct ComboBox {
    std::vector<wxString> items;
    void Clear() { items.clear(); }
    void Append(const wxString& label, int = 0, void* = nullptr) { items.push_back(label); }
    int GetCount() const { return (int)items.size(); }
};
struct Choice;
struct wxWindowUpdateLocker { template<typename T> explicit wxWindowUpdateLocker(T*) {} };
inline constexpr int wxNullBitmap = 0;
inline constexpr int wxWIN_CLIPBOARD = 0;
