#include "libslic3r/GCode/Thumbnails.hpp"
#include "libslic3r/I18N.hpp"
#include <string>
namespace Slic3r { namespace I18N { translate_fn_type translate_fn = nullptr; } }
namespace Slic3r::GCodeThumbnails {
std::string get_error_string(const ThumbnailErrors&) { return std::string(); }
std::pair<GCodeThumbnailDefinitionsList, ThumbnailErrors> make_and_check_thumbnail_list(const std::string&, const std::string_view) { return {}; }
}
