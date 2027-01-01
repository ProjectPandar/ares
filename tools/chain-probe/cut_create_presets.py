#!/usr/bin/env python3
import pathlib, sys
src = pathlib.Path(sys.argv[1]).read_text()
def match_brace(i):
    depth = 0; j = i; quote = None; line = False; block = False
    while j < len(src):
        c = src[j]; n = src[j+1] if j+1 < len(src) else ''
        if line:
            if c == '\n': line = False
        elif block:
            if c == '*' and n == '/': block = False; j += 1
        elif quote:
            if c == '\\': j += 1
            elif c == quote: quote = None
        elif c == '/' and n == '/': line = True; j += 1
        elif c == '/' and n == '*': block = True; j += 1
        elif c in '"\'': quote = c
        elif c == '{': depth += 1
        elif c == '}':
            depth -= 1
            if depth == 0: return j
        j += 1
    raise RuntimeError('unbalanced')
def extract(marker, semicolon=False):
    start = src.index(marker)
    if semicolon:
        end = src.index(';', start) + 1
        return src[start:end]
    brace = src.index('{', start)
    end = match_brace(brace)
    return src[start:end+1]
parts = []
parts.append(extract('static std::unordered_map<std::string, float> nozzle_diameter_map =', True))
for marker in [
    'static std::string calculate_md5(',
    'static void load_filament_id_sources(',
    'static std::string get_filament_id(',
    'static std::string get_printer_nozzle_diameter(',
    'wxArrayString CreateFilamentPresetDialog::get_filament_preset_choices(',
    'void CreateFilamentPresetDialog::get_filament_presets_by_machine(',
    'void CreateFilamentPresetDialog::get_all_filament_presets(',
    'void CreateFilamentPresetDialog::get_all_visible_printer_name(',
    'template<typename T>\nvoid CreateFilamentPresetDialog::sort_printer_by_nozzle(',
    'void CreateFilamentPresetDialog::clear_filament_preset_map(',
]:
    parts.append(extract(marker))
lam = src.index('m_filament_preset_combobox->Bind(wxEVT_COMBOBOX, [this](wxCommandEvent &e) {')
b = src.index('{', lam); e = match_brace(b)
body = src[b+1:e]
parts.append('void CreateFilamentPresetDialog::combo_refresh() { wxCommandEvent e;' + body + '}')
print('\n\n'.join(parts))
