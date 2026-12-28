// Lays out a formula, lists what to draw and where its marked elements are, and reads it aloud.
//
//     describe FONT [FORMULA [WIDTH]]
//
// FONT is a font file with a MATH table and FORMULA is MathML. doc/developer-guide.md#c-interface says how to build it.

#include "math_motif.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>

static void release_bytes(void *bytes) {
    free(bytes);
}

// The first face of a font file, or NULL. The face keeps the bytes it is read into.
static const MMLFace *open_face(const char *path) {
    FILE *file = fopen(path, "rb");
    if (!file) return NULL;
    fseek(file, 0, SEEK_END);
    long size = ftell(file);
    rewind(file);
    uint8_t *bytes = size > 0 ? malloc((size_t)size) : NULL;
    size_t length = bytes ? fread(bytes, 1, (size_t)size, file) : 0;
    fclose(file);
    MMLFontData data = {.bytes = bytes, .length = length, .release = release_bytes, .context = bytes};
    return mml_face_new(data, 0, NULL, 0);
}

static void print_command(const MMLCommand *command) {
    MMLPoint at = command->origin;
    switch (command->kind) {
    case MML_COMMAND_KIND_GLYPHS: {
        const MMLGlyphs *run = &command->content.glyphs;
        printf("  glyphs of face %zu at %.2f points:", run->face, run->size);
        for (size_t i = 0; i < run->count; i++) {
            printf(" %u (%.2f, %.2f)", run->glyphs[i], at.x + run->positions[i].x, at.y + run->positions[i].y);
        }
        printf("\n");
        break;
    }
    case MML_COMMAND_KIND_RECT: {
        MMLRect rect = command->content.rect;
        printf("  rectangle at (%.2f, %.2f), %.2f by %.2f\n", at.x + rect.x, at.y + rect.y, rect.width, rect.height);
        break;
    }
    case MML_COMMAND_KIND_PATH: {
        MMLPath path = command->content.path;
        printf("  %s path of %zu elements\n", path.is_filled ? "filled" : "stroked", path.count);
        break;
    }
    case MML_COMMAND_KIND_IMAGE: {
        MMLImagePlace image = command->content.image;
        printf("  image %.*s, %.2f by %.2f\n", (int)image.source.length, image.source.data, image.rect.width, image.rect.height);
        break;
    }
    }
}

static void print_layout(const MMLLayout *layout) {
    MMLMetrics metrics = mml_layout_metrics(layout);
    printf("%.2f wide, %.2f above the baseline, %.2f below\n", metrics.width, metrics.ascent, metrics.descent);
    for (size_t row = 0; row < mml_layout_row_count(layout); row++) {
        MMLPoint origin = mml_layout_row(layout, row).origin;
        printf("row at (%.2f, %.2f)\n", origin.x, origin.y);
        size_t count;
        const MMLCommand *commands = mml_layout_commands(layout, row, &count);
        for (size_t i = 0; i < count; i++) print_command(&commands[i]);
        // The elements that have an `id` or an `href`, from the same origin as the commands.
        const MMLElement *elements = mml_layout_elements(layout, row, &count);
        for (size_t i = 0; i < count; i++) {
            MMLString id = elements[i].id, href = elements[i].href;
            MMLRect frame = elements[i].frame;
            printf("  element \"%.*s\" to \"%.*s\" at (%.2f, %.2f), %.2f by %.2f\n", (int)id.length, id.length ? id.data : "", (int)href.length,
                   href.length ? href.data : "", frame.x, frame.y, frame.width, frame.height);
        }
    }
}

static int fail(MMLStatus status, MMLText *detail) {
    MMLString reason = mml_text_string(detail);
    fprintf(stderr, "error %d: %.*s\n", (int)status, (int)reason.length, reason.length ? reason.data : "");
    mml_text_free(detail);
    return 1;
}

int main(int argc, char **argv) {
    // Before anything else: with another interface, this program and the library read structures differently.
    if (mml_abi_version() != MML_ABI_VERSION) {
        fprintf(stderr, "the library has interface version %u, and this program is for %u\n", (unsigned)mml_abi_version(), (unsigned)MML_ABI_VERSION);
        return 1;
    }
    if (argc < 2) {
        fprintf(stderr, "usage: %s FONT [FORMULA [WIDTH]]\n", argv[0]);
        return 2;
    }
    MMLString markup = mml_string(argc > 2 ? argv[2] : "<math><msup><mi>x</mi><mn>2</mn></msup><mo>=</mo><mfrac><mn>1</mn><mn>2</mn></mfrac></math>");
    double width = argc > 3 ? atof(argv[3]) : INFINITY;

    const MMLFace *face = open_face(argv[1]);
    if (!face) {
        fprintf(stderr, "no font in %s\n", argv[1]);
        return 1;
    }
    MMLFonts *fonts = mml_fonts_new_with_system_fallback(&face, 1);
    if (!fonts) fonts = mml_fonts_new(&face, 1, NULL);
    mml_face_release(face);

    int result = 0;
    MMLNode *node = NULL;
    MMLLayout *layout = NULL;
    MMLText *detail = NULL;
    MMLStyle style = mml_style(20);
    MMLStatus status = mml_node_parse((const uint8_t *)markup.data, markup.length, &node, &detail);
    if (status == MML_STATUS_OK) status = mml_layout_new(node, fonts, &style, width, NAN, &layout, &detail);
    if (status == MML_STATUS_OK) {
        print_layout(layout);
        MMLText *reading = mml_node_read(node, mml_string("en"), NULL, NULL, NULL);
        MMLString words = mml_text_string(reading);
        printf("\"%.*s\"\n", (int)words.length, words.data);
        mml_text_free(reading);
    } else {
        result = fail(status, detail);
    }
    mml_layout_free(layout);
    mml_node_free(node);
    mml_fonts_free(fonts);
    return result;
}
