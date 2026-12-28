// math_motif.hpp after <windows.h> in a program that does not define NOMINMAX, as a Win32 project is by
// default: `min` and `max` are macros here.
#if defined(_WIN32)
#include <windows.h>
#else
// The macros of <windows.h>, after the headers of the standard library that would not compile with them.
#include <algorithm>
#include <fstream>
#include <functional>
#include <limits>
#include <map>
#include <memory>
#include <mutex>
#include <optional>
#include <set>
#include <string>
#include <vector>
#define max(a, b) (((a) > (b)) ? (a) : (b))
#define min(a, b) (((a) < (b)) ? (a) : (b))
#endif

#if !defined(min) || !defined(max)
#error "This file is to include math_motif.hpp where min and max are macros"
#endif

#include "math_motif.hpp"

std::string read_after_windows_header() { return math_motif::read(math_motif::Node::parse("<math><mi>x</mi></math>")).text; }
