// Detached source-cut oracle for OrcaSlicer 2.5.5 GUI settings search.
// Uses the verbatim upstream fts_fuzzy_match.h + ASCIIFolding::fold_to_ascii cut
// generated at build time, and replays OptionsSearcher::search (Search.cpp:169-276)
// and SettingsIndex::sort_options / append_options / TabPrinter extruder registration
// (SettingsIndex.cpp:70-155, Tab.cpp:6445-6459) over the PrintConfigDef + layout catalog.
#define FTS_FUZZY_MATCH_IMPLEMENTATION
#include "GUI/fts_fuzzy_match.h"
#include <nlohmann/json.hpp>
#include <algorithm>
#include <cwctype>
#include <fstream>
#include <iostream>
#include <limits>
#include <clocale>
#include <map>
#include <set>
#include <string>
#include <tuple>
#include <vector>

using Json = nlohmann::json;

static std::wstring widen(const std::string &s) {
    std::wstring out;
    for (size_t i = 0; i < s.size();) {
        unsigned char c = static_cast<unsigned char>(s[i]);
        unsigned int cp = 0;
        size_t n = 1;
        if (c < 0x80) cp = c;
        else if ((c & 0xE0) == 0xC0) { cp = c & 0x1F; n = 2; }
        else if ((c & 0xF0) == 0xE0) { cp = c & 0x0F; n = 3; }
        else { cp = c & 0x07; n = 4; }
        for (size_t k = 1; k < n && i + k < s.size(); ++k)
            cp = (cp << 6) | (static_cast<unsigned char>(s[i + k]) & 0x3F);
        out.push_back(static_cast<wchar_t>(cp));
        i += n;
    }
    return out;
}

static std::string narrow(const std::wstring &s) {
    std::string out;
    for (wchar_t w : s) {
        unsigned int cp = static_cast<unsigned int>(w);
        if (cp < 0x80) out.push_back(char(cp));
        else if (cp < 0x800) {
            out.push_back(char(0xC0 | (cp >> 6)));
            out.push_back(char(0x80 | (cp & 0x3F)));
        } else if (cp < 0x10000) {
            out.push_back(char(0xE0 | (cp >> 12)));
            out.push_back(char(0x80 | ((cp >> 6) & 0x3F)));
            out.push_back(char(0x80 | (cp & 0x3F)));
        } else {
            out.push_back(char(0xF0 | (cp >> 18)));
            out.push_back(char(0x80 | ((cp >> 12) & 0x3F)));
            out.push_back(char(0x80 | ((cp >> 6) & 0x3F)));
            out.push_back(char(0x80 | (cp & 0x3F)));
        }
    }
    return out;
}

static int mode_rank(const std::string &mode) {
    if (mode == "simple") return 0;
    if (mode == "advanced") return 1;
    if (mode == "expert") return 2;
    return 3; // develop
}

struct Option {
    std::string key;
    std::string kind;
    std::wstring label;
    std::wstring group;
    std::wstring category;
    std::string line;
    std::string tooltip;
    int mode = 0;
    bool extruder = false;
    bool multi_category = false;
    int extruder_index = -1;
};

static std::wstring get_label(const Option &opt, bool marked = false) {
    (void)marked;
    std::wstring out;
    const std::wstring *prev = nullptr;
    const std::wstring sep = L" : ";
    for (const std::wstring *s : {opt.multi_category ? &opt.category : nullptr, &opt.group, &opt.label}) {
        if (s != nullptr && (prev == nullptr || *prev != *s)) {
            if (out.size() > 2) out += sep;
            out += *s;
            prev = s;
        }
    }
    return out;
}

static std::wstring mark_label(const std::wstring &str, const std::vector<uint16_t> &matches) {
    if (matches.empty()) return str;
    std::wstring out;
    if (matches.front() > 0) out += str.substr(0, matches.front());
    for (size_t i = 0;;) {
        size_t j = i + 1;
        while (j < matches.size() && matches[j] == matches[j - 1] + 1) ++j;
        out += L"<b>";
        out += str.substr(matches[i], matches[j - 1] - matches[i] + 1);
        out += L"</b>";
        if (j == matches.size()) {
            out += str.substr(matches[j - 1] + 1);
            break;
        }
        out += str.substr(matches[j - 1] + 1, matches[j] - matches[j - 1] - 1);
        i = j;
    }
    return out;
}

static bool fuzzy(const std::wstring &pattern, const std::wstring &text, int &score, std::vector<uint16_t> &matches) {
    uint16_t buffer[fts::max_matches + 1];
    if (!fts::fuzzy_match(pattern.c_str(), text.c_str(), score, buffer)) return false;
    size_t cnt = 0;
    for (; buffer[cnt] != fts::stopper; ++cnt) {}
    matches.assign(buffer, buffer + cnt);
    return true;
}

static std::vector<Option> prepare(const Json &catalog, int mode) {
    std::vector<Option> out;
    int extruder_count = std::max(1, catalog.value("extruderCount", 1));
    for (const auto &entry : catalog.at("entries")) {
        Option base;
        base.key = entry.at("key");
        base.kind = entry.at("kind");
        base.label = widen(entry.at("label"));
        base.group = widen(entry.at("group"));
        base.category = widen(entry.at("category"));
        base.line = entry.value("line", std::string());
        base.tooltip = entry.value("tooltip", std::string());
        base.mode = mode_rank(entry.value("mode", std::string("simple")));
        base.extruder = entry.value("extruder", false);
        if (base.mode > mode) continue;
        if (base.extruder) {
            for (int i = 0; i < extruder_count; ++i) {
                Option opt = base;
                opt.extruder_index = i;
                opt.key = base.key + "#" + std::to_string(i);
                opt.category = widen(extruder_count > 1 ? ("Extruder " + std::to_string(i + 1)) : "Extruder");
                out.push_back(std::move(opt));
            }
        } else {
            out.push_back(std::move(base));
        }
    }
    std::sort(out.begin(), out.end(), [](const Option &a, const Option &b) {
        return std::tie(a.label, a.key, a.kind, a.category, a.extruder_index) <
               std::tie(b.label, b.key, b.kind, b.category, b.extruder_index);
    });
    // SettingsIndex::sort_options multi_category marking (same label/group/type, different category).
    for (auto &opt : out) {
        for (const auto &other : out) {
            if (opt.label == other.label && opt.group == other.group && opt.kind == other.kind &&
                opt.category != other.category) {
                opt.multi_category = true;
                break;
            }
        }
    }
    return out;
}

static Json result_json(const Option &opt, const std::wstring &label, const std::wstring &marked, int score) {
    return {
        {"key", opt.key.substr(0, opt.key.find('#'))},
        {"kind", opt.kind},
        {"label", narrow(label)},
        {"marked", narrow(marked)},
        {"score", score},
        {"group", narrow(opt.group)},
        {"category", narrow(opt.category)},
        {"page", narrow(opt.category)},
        {"line", opt.line},
        {"tooltip", opt.tooltip},
        {"extruderIndex", opt.extruder_index < 0 ? Json(nullptr) : Json(opt.extruder_index)},
    };
}

struct Found {
    const Option *opt;
    std::wstring label;
    std::wstring marked;
    int score;
};

int main(int argc, char **argv) {
    // wxWidgets sets the user locale before the dialog runs; do the same for towlower.
    if (!std::setlocale(LC_ALL, "C.UTF-8"))
        std::setlocale(LC_ALL, "");
    if (argc < 3 || argc > 4) {
        std::cerr << "usage: settings-search-probe catalog.json queries.json [out.json]\n";
        return 2;
    }
    Json catalog, query_doc;
    { std::ifstream in(argv[1]); in >> catalog; }
    { std::ifstream in(argv[2]); in >> query_doc; }
    std::map<int, std::vector<Option>> prepared;
    auto options_for = [&](int mode) -> const std::vector<Option> & {
        auto it = prepared.find(mode);
        if (it == prepared.end())
            it = prepared.emplace(mode, prepare(catalog, mode)).first;
        return it->second;
    };

    Json rows = Json::array();
    for (const auto &item : query_doc.at("queries")) {
        const std::string query = item.at("query");
        const std::string kind = item.value("kind", std::string("all"));
        const int mode = mode_rank(item.value("mode", std::string("expert")));
        const auto &options = options_for(mode);
        const bool full_list = query.empty();
        std::vector<Found> found;
        if (full_list) {
            for (const auto &opt : options) {
                if (kind != "all" && kind != opt.kind) continue;
                std::wstring label = get_label(opt);
                found.push_back({&opt, label, label, 0});
            }
        } else {
            std::wstring wsearch = widen(query);
            size_t start = 0;
            while (start < wsearch.size() && std::iswspace(wsearch[start])) ++start;
            wsearch = wsearch.substr(start);
            for (const auto &opt : options) {
                if (kind != "all" && kind != opt.kind) continue;
                std::wstring label = get_label(opt);
                int score = std::numeric_limits<int>::min();
                std::vector<uint16_t> matches;
                if (fuzzy(wsearch, label, score, matches) && score > 90) {
                    found.push_back({&opt, label, mark_label(label, matches), score});
                }
            }
            std::sort(found.begin(), found.end(), [](const Found &a, const Found &b) {
                if (a.score != b.score) return a.score > b.score;
                if (a.label != b.label) return a.label < b.label;
                return std::tie(a.opt->key, a.opt->kind, a.opt->category, a.opt->extruder_index) <
                       std::tie(b.opt->key, b.opt->kind, b.opt->category, b.opt->extruder_index);
            });
        }
        Json matches = Json::array();
        for (const auto &entry : found)
            matches.push_back(result_json(*entry.opt, entry.label, entry.marked, entry.score));
        rows.push_back({
            {"query", query},
            {"category", item.value("category", std::string())},
            {"mode", item.value("mode", std::string("expert"))},
            {"kind", kind},
            {"matches", matches},
        });
    }
    Json output = {
        {"sourcePin", "3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a"},
        {"queryCount", rows.size()},
        {"results", rows},
    };
    if (argc == 4) {
        std::ofstream out(argv[3]);
        out << output.dump(2) << "\n";
    } else {
        std::cout << output.dump(2) << "\n";
    }
    return 0;
}
