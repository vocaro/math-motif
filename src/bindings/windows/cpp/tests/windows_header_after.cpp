// math_motif.hpp before <gdiplus.h>, which needs the `min` and `max` macros of <windows.h>.
#include "math_motif.hpp"

#if defined(NOMINMAX) || defined(_WINDOWS_) || defined(_D2D1_H_)
#error "math_motif.hpp is to define no NOMINMAX and to include nothing of Windows"
#endif

#if defined(_WIN32)
#include <windows.h>
#include <objidl.h>
// Its own warnings are not this package's.
#pragma warning(push, 3)
#include <gdiplus.h>
#pragma warning(pop)
#include <d2d1.h>

/// The header's pointer type is Direct2D's.
void draw_with_direct2d(const math_motif::Layout &layout, ID2D1HwndRenderTarget *target) { layout.draw(target, 0, 0); }
#endif

std::string read_before_windows_header() { return math_motif::read(math_motif::Node::parse("<math><mi>x</mi></math>")).text; }
