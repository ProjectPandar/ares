#pragma once
#include <ostream>
#include <sstream>
namespace boost {
struct format {
    template<class T> format(const T &) {}
    template<class T> format &operator%(const T &) { return *this; }
};
inline std::ostream &operator<<(std::ostream &out, const format &) { return out; }
}
