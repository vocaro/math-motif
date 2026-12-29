// What the Math Motif library for Windows has beside the core's C interface, math_motif.h, which
// this includes. Generated from src/bindings/windows/native/src by cbindgen: do not edit.
//
// DirectWrite finds the math font and the fonts to fall back to, Windows decodes markup in encodings
// that are not Unicode's, and Direct2D draws. Lengths are in Direct2D's units, device-independent
// pixels, and where this file draws, y grows downward as it does there. The core's own structures keep
// y up, as math_motif.h says.
//
// Built for another system, the library has all but the functions that draw. There it finds no installed
// font, so fonts are those of a font file.
//
// Every function may be called from any thread. A render target is drawn to by one thread at a time,
// as Direct2D requires.

#ifndef MATH_MOTIF_WINDOWS_H
#define MATH_MOTIF_WINDOWS_H


#include "math_motif.h"

// The fonts a formula is laid out and drawn with: a math font, and the fonts DirectWrite falls back
// to for characters it lacks. Keep it for as long as a layout made with it is drawn.
typedef struct MMLWFonts MMLWFonts;

// An image that an `mglyph` names, to draw: the pixels of the image whose size `MMLStyle.images` gave.
typedef struct MMLWPicture {
    // The `mglyph`'s `src`, exactly as the markup has it.
    MMLString source;
    // Rows from the top, each `stride` bytes from the one before: four bytes a pixel, blue, green, red
    // and alpha, with the colors multiplied by the alpha, or one byte of alpha for a mask.
    const uint8_t *pixels;
    uint32_t width;
    uint32_t height;
    uint32_t stride;
    // Whether the image is a mask, which is filled with its token's color.
    bool is_mask;
} MMLWPicture;

#ifdef __cplusplus
extern "C" {
#endif // __cplusplus

// Fonts whose math font is the installed font with this PostScript name, with these variation settings
// if it has the axes. Without a name, or a font of that name, it is the first that is installed of
// STIX Two Math, Latin Modern Math and Cambria Math, which Windows comes with, and without those a
// serif. NULL only where DirectWrite gives no font at all, and on a system without DirectWrite.
//
// The library keeps the 16 fonts that were used last, for the whole process, and gives them again for the
// same name and settings. Free each result with `mmlw_fonts_free`, also one that was given before.
struct MMLWFonts *mmlw_fonts_new(MMLString name,
                                 const MMLVariation *variations,
                                 size_t variation_count);

// Fonts whose math font is the face at `index` of the font file at `path`, which need not be
// installed. NULL when it is no font file. The library keeps them as it does those of `mmlw_fonts_new`.
//
// The file is read into memory and closed. While the library keeps the fonts, it does not look at the file
// again: after the file has changed, call `mmlw_fonts_empty_cache`.
struct MMLWFonts *mmlw_fonts_new_from_file(MMLString path,
                                           uint32_t index,
                                           const MMLVariation *variations,
                                           size_t variation_count);

// Gives back one result of `mmlw_fonts_new` or `mmlw_fonts_new_from_file`. The fonts go with the last of
// them, once the library does not keep them either.
void mmlw_fonts_free(struct MMLWFonts *fonts);

// Lets go of the fonts that the library keeps for the next layout, with the fonts they fell back to.
// Fonts that are not freed yet can still be used, and go when they are. What is asked for after this is
// found and read again. Another thread may lay out meanwhile.
void mmlw_fonts_empty_cache(void);

// The fonts as `mml_layout_new` takes them. They belong to `fonts`.
const MMLFonts *mmlw_fonts_core(const struct MMLWFonts *fonts);

// `mml_node_parse`, also for a document whose XML declaration names a legacy encoding. The library
// reads the declaration, and Windows decodes the document by its code pages, unless the library has
// `MML_FEATURE_ENCODINGS` and with it tables of its own. On another system only those tables decode it.
MMLStatus mmlw_node_parse(const uint8_t *data,
                          size_t length,
                          MMLNode **result,
                          MMLText **detail);

// `mmlw_node_parse`, which also tells where in the document each element and character is, as
// `mml_node_parse_with_source` does.
MMLStatus mmlw_node_parse_with_source(const uint8_t *data,
                                      size_t length,
                                      bool is_utf16,
                                      MMLNode **result,
                                      MMLSource **source,
                                      int64_t *offset,
                                      MMLText **detail);

// Draws every row of a layout that was made with `fonts`, each at its origin from (`x`, `y`), into
// `render_target`, between its BeginDraw and EndDraw: a pointer to an `ID2D1RenderTarget`, or to another COM
// interface of the same object. The first row's baseline starts at (`x`, `y`), unless that row is indented.
// The target's transform and other state are as they were afterward. An `mglyph` whose image is not among
// `pictures` draws nothing. Returns an HRESULT: S_OK, E_INVALIDARG for a NULL, E_NOINTERFACE for an object
// that is no render target, what Direct2D or DirectWrite failed with, which leaves out the rest, or
// E_UNEXPECTED for a defect in this library.
int32_t mmlw_layout_draw(const MMLLayout *layout,
                         const struct MMLWFonts *fonts,
                         void *render_target,
                         float x,
                         float y,
                         const struct MMLWPicture *pictures,
                         size_t picture_count);

// Draws the row at `index` alone, with the left end of its baseline at (`x`, `y`), and otherwise as
// `mmlw_layout_draw` does. E_INVALIDARG is also for a row past the last.
int32_t mmlw_layout_draw_row(const MMLLayout *layout,
                             const struct MMLWFonts *fonts,
                             size_t index,
                             void *render_target,
                             float x,
                             float y,
                             const struct MMLWPicture *pictures,
                             size_t picture_count);

// Draws every row of a layout into `pixels`, for a host without a render target: `height` rows of
// `width` pixels from the top, four bytes each, blue, green, red and alpha, with the colors multiplied
// by the alpha. The first row's baseline starts at (`x`, `y`) in the layout's units, of which each is
// `scale` pixels, over `background`. Returns an HRESULT, as `mmlw_layout_draw` does.
int32_t mmlw_layout_render(const MMLLayout *layout,
                           const struct MMLWFonts *fonts,
                           uint32_t width,
                           uint32_t height,
                           float x,
                           float y,
                           float scale,
                           MMLColor background,
                           const struct MMLWPicture *pictures,
                           size_t picture_count,
                           uint8_t *pixels);

#ifdef __cplusplus
}  // extern "C"
#endif  // __cplusplus

#endif  /* MATH_MOTIF_WINDOWS_H */
