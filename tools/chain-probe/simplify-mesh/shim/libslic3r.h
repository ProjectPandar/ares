#pragma once
#include <cstdint>
#include <type_traits>
using coord_t = int64_t;
namespace Slic3r {
template<class T, class O = T>
using ArithmeticOnly = std::enable_if_t<std::is_arithmetic<T>::value, O>;
}
