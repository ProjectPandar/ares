#!/usr/bin/env python3
import pathlib, sys
src = pathlib.Path(sys.argv[1]).read_text()
start = src.index('static wxString update_custom_filaments()')
i = src.index('{', start)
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
        if depth == 0: break
    j += 1
fn = src[start:j+1]
fn = fn.replace('static wxString update_custom_filaments()', 'static std::string update_custom_filaments()')
fn = fn.replace('''    wxString strJS = wxString::Format("HandleStudio(%s)", wxString::FromUTF8(m_Res.dump(-1, ' ', false, json::error_handler_t::ignore)));
    return strJS;''', '''    return m_Res.dump(-1, ' ', false, json::error_handler_t::ignore);''')
print(fn)
