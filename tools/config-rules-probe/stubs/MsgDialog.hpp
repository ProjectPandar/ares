#pragma once
#include "wx/msgdlg.h"
#include <string>
#include <vector>
struct DialogRecord { std::string text, title; int style=0; int answer=-1; std::string okay_label, yes_label, no_label; bool dsa=false; bool checkbox=false; };
extern std::vector<DialogRecord> g_dialogs;
extern std::vector<int> g_answers;
extern std::vector<bool> g_checkboxes;
class wxWindow;
void record_dialog(const DialogRecord&);
struct MessageDialog {
 DialogRecord rec;
 template<typename P> MessageDialog(P*, const wxString& text, const wxString& title, int style):rec{text.s,title.s,style} {}
 MessageDialog(std::nullptr_t, const wxString& text, const wxString& title, int style):rec{text.s,title.s,style} {}
 void SetButtonLabel(int id, const wxString& label) { if(id==wxID_OK) rec.okay_label=label.s; else if(id==wxID_YES) rec.yes_label=label.s; else if(id==wxID_NO) rec.no_label=label.s; }
 void show_dsa_button(){ rec.dsa=true; }
 bool get_checkbox_state() const { return rec.checkbox; }
 int ShowModal(){ rec.answer = g_answers.empty()? wxID_OK : g_answers.front(); if(!g_answers.empty()) g_answers.erase(g_answers.begin()); if(!g_checkboxes.empty()){rec.checkbox=g_checkboxes.front(); g_checkboxes.erase(g_checkboxes.begin());} record_dialog(rec); g_dialogs.push_back(rec); return rec.answer; }
};
