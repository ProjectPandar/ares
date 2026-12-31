#include "libslic3r/LocalesUtils.hpp"
#include "libslic3r/I18N.hpp"
#include <unistd.h>
#include <limits.h>
#include <string>

namespace Slic3r {
CNumericLocalesSetter::CNumericLocalesSetter()
    : m_nested(false), m_original_locale(nullptr), m_new_locale(nullptr) {}
CNumericLocalesSetter::~CNumericLocalesSetter() {}
namespace I18N {
translate_fn_type translate_fn = nullptr;
}
const std::string& resources_dir() {
    static const std::string path = [] {
        char buffer[PATH_MAX];
        const ssize_t n = readlink("/proc/self/exe", buffer, sizeof(buffer) - 1);
        std::string exe = n > 0 ? std::string(buffer, size_t(n)) : std::string();
        const auto slash = exe.find_last_of('/');
        std::string dir = slash == std::string::npos ? std::string(".") : exe.substr(0, slash);
        return dir + "/resources";
    }();
    return path;
}
}
