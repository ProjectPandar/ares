#pragma once
#include <string>
namespace boost {
namespace system {
struct error_code {
    explicit operator bool() const { return false; }
    std::string message() const { return {}; }
};
}
namespace filesystem {
inline void create_directories(const std::string &, boost::system::error_code &) {}
}
}
