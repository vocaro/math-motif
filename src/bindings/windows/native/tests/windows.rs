//! What Windows does in the core's place, on Windows: fonts from DirectWrite, markup in its code
//! pages, and drawing by Direct2D into pixels. The fonts are those of the Swift package's tests.
#![cfg(windows)]

use std::ffi::c_void;
use std::io::Write;
use std::path::PathBuf;

use windows::Win32::Foundation::{E_INVALIDARG, E_NOINTERFACE};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_IGNORE, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGR, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapCacheOnLoad};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::core::{IUnknown, Interface};
use windows_numerics::Matrix3x2;

use math_motif_windows::common::{MMLStatus, MMLString, MMLText, mml_text_free, mml_text_string};
use math_motif_windows::draw::{MMLWPicture, mmlw_layout_draw, mmlw_layout_draw_row, mmlw_layout_render};
use math_motif_windows::font::MMLVariation;
use math_motif_windows::font_cache::{MMLWFonts, mmlw_fonts_core, mmlw_fonts_free, mmlw_fonts_new, mmlw_fonts_new_from_file};
use math_motif_windows::layout::{MMLColor, MMLImage, MMLLayout, MMLMetrics, mml_image, mml_layout_free, mml_layout_metrics, mml_layout_new, mml_layout_row, mml_layout_row_count, mml_style};
use math_motif_windows::node::{MMLNode, mml_node_child, mml_node_free, mml_node_text};
use math_motif_windows::parse::{mmlw_node_parse, mmlw_node_parse_with_source};

const WHITE: MMLColor = MMLColor { red: 1.0, green: 1.0, blue: 1.0, alpha: 1.0 };
const NONE: MMLString = MMLString { data: std::ptr::null(), length: 0 };

fn string(text: &str) -> MMLString {
    MMLString { data: text.as_ptr().cast(), length: text.len() }
}

fn text(string: MMLString) -> String {
    if string.data.is_null() { String::new() } else { String::from_utf8(unsafe { std::slice::from_raw_parts(string.data.cast(), string.length) }.to_vec()).unwrap() }
}

fn font_file(name: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../tests/fixtures/fonts").join(name);
    root.to_str().unwrap().to_string()
}

/// Ahem: every glyph is a square an em wide, from 0.2 em below the baseline to 0.8 em above.
fn ahem() -> *mut MMLWFonts {
    let fonts = unsafe { mmlw_fonts_new_from_file(string(&font_file("Ahem.ttf")), 0, std::ptr::null(), 0) };
    assert!(!fonts.is_null());
    fonts
}

fn parse(markup: &[u8]) -> Result<*mut MMLNode, (MMLStatus, String)> {
    let (mut node, mut detail): (*mut MMLNode, *mut MMLText) = (std::ptr::null_mut(), std::ptr::null_mut());
    let status = unsafe { mmlw_node_parse(markup.as_ptr(), markup.len(), &mut node, &mut detail) };
    let reason = text(unsafe { mml_text_string(detail) });
    unsafe { mml_text_free(detail) };
    if node.is_null() { Err((status, reason)) } else { Ok(node) }
}

/// A formula laid out at 20 units, with its size.
fn layout(markup: &str, fonts: *const MMLWFonts, images: &[MMLImage]) -> (*mut MMLLayout, MMLMetrics) {
    let node = parse(markup.as_bytes()).unwrap();
    let mut style = mml_style(20.0);
    style.images = images.as_ptr();
    style.image_count = images.len();
    let mut layout = std::ptr::null_mut();
    let status = unsafe { mml_layout_new(node, mmlw_fonts_core(fonts), &style, f64::INFINITY, f64::NAN, &mut layout, std::ptr::null_mut()) };
    unsafe { mml_node_free(node) };
    assert_eq!(status, MMLStatus::Ok, "{markup}");
    (layout, unsafe { mml_layout_metrics(layout) })
}

/// The layout drawn on white with its baseline starting at (`x`, `y`): blue, green, red and alpha.
fn render(layout: *const MMLLayout, fonts: *const MMLWFonts, width: u32, height: u32, x: f32, y: f32, scale: f32, pictures: &[MMLWPicture]) -> Vec<[u8; 4]> {
    let mut pixels = vec![0u8; (4 * width * height) as usize];
    let status = unsafe { mmlw_layout_render(layout, fonts, width, height, x, y, scale, WHITE, pictures.as_ptr(), pictures.len(), pixels.as_mut_ptr()) };
    assert_eq!(status, 0, "HRESULT {status:#010x}");
    pixels.chunks_exact(4).map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]]).collect()
}

/// The box of the pixels that are not white: its least x and y, and one past its greatest.
fn ink(pixels: &[[u8; 4]], width: u32) -> Option<(u32, u32, u32, u32)> {
    let inked = pixels.iter().enumerate().filter(|(_, pixel)| **pixel != [255; 4]).map(|(index, _)| (index as u32 % width, index as u32 / width));
    inked.fold(None, |found, (x, y)| match found {
        None => Some((x, y, x + 1, y + 1)),
        Some((left, top, right, bottom)) => Some((left.min(x), top.min(y), right.max(x + 1), bottom.max(y + 1))),
    })
}

#[test]
fn the_system_has_a_font_for_math() {
    for name in ["", "CambriaMath", "NoSuchFont-Regular"] {
        let fonts = unsafe { mmlw_fonts_new(string(name), std::ptr::null(), 0) };
        assert!(!fonts.is_null(), "{name}");
        let (formula, size) = layout("<math><mi>x</mi><mo>=</mo><msqrt><mfrac><mn>1</mn><mn>2</mn></mfrac></msqrt></math>", fonts, &[]);
        assert!(size.width > 20.0 && size.ascent > 10.0 && size.descent > 0.0, "{name}: {size:?}");
        let pixels = render(formula, fonts, 160, 80, 10.0, 45.0, 1.0, &[]);
        let (left, top, right, bottom) = ink(&pixels, 160).expect(name);
        // The margin of doc/user-guide.md#contracts, which `ink_stays_within_the_clipping_margin` measures.
        assert!(left >= 8 && top + 2 >= (45.0 - size.ascent) as u32 && right as f64 <= 12.0 + size.width && bottom as f64 <= 47.0 + size.descent, "{name}: {size:?}");
        assert!((right - left) as f64 > 0.8 * size.width, "{name}");
        unsafe {
            mml_layout_free(formula);
            mmlw_fonts_free(fonts);
        }
    }
}

#[test]
fn a_glyph_is_drawn_where_the_layout_says() {
    let fonts = ahem();
    let (formula, size) = layout("<math><mn>1</mn></math>", fonts, &[]);
    assert_eq!((size.width, size.ascent, size.descent), (20.0, 16.0, 4.0));
    let pixels = render(formula, fonts, 60, 60, 10.0, 30.0, 1.0, &[]);
    assert_eq!(ink(&pixels, 60), Some((10, 14, 30, 34)));
    assert_eq!(pixels[24 * 60 + 20], [0, 0, 0, 255]);
    // Each unit is two pixels.
    let doubled = render(formula, fonts, 120, 120, 10.0, 30.0, 2.0, &[]);
    assert_eq!(ink(&doubled, 120), Some((20, 28, 60, 68)));
    unsafe {
        mml_layout_free(formula);
        mmlw_fonts_free(fonts);
    }
}

/// What doc/user-guide.md#contracts has a host leave around a box that it clips to, in device pixels.
const CLIPPING_MARGIN: f64 = 2.0;

/// How far ink falls outside a row's box, in device pixels, over fonts, scales, places between pixels and both
/// ways of smoothing text. Direct2D moves a baseline by up to half a pixel onto its grid, and smoothing then
/// colors every pixel that a glyph touches. ClearType also spreads it over the next thirds of a pixel. Each row is drawn by
/// itself into a host's target, with more room around it than the margin, and any pixel that is not white is ink.
/// The greatest distances are printed also when the test passes, so that a run shows whether the margin is needed.
#[test]
fn ink_stays_within_the_clipping_margin() {
    const ROOM: f64 = 16.0;
    let formulas = [
        "<math><mn>1</mn></math>",
        "<math><mi>f</mi><mi>j</mi><mi>y</mi><mo>=</mo><mi>Q</mi></math>",
        "<math display='block'><msubsup><mo>&#x222B;</mo><mn>0</mn><mi>f</mi></msubsup><msup><mi>e</mi><mi>j</mi></msup></math>",
        "<math display='block'><mfrac><mi>g</mi><mi>f</mi></mfrac></math>",
        "<math><msqrt><mfrac><mi>f</mi><mi>y</mi></mfrac></msqrt></math>",
        "<math><mo>(</mo><mfrac><mfrac><mi>a</mi><mi>b</mi></mfrac><mfrac><mi>c</mi><mi>d</mi></mfrac></mfrac><mo>)</mo></math>",
        "<math><mover accent='true'><mi>f</mi><mo>^</mo></mover><munder><mi>j</mi><mo>_</mo></munder></math>",
        "<math><menclose notation='circle'><mi>f</mi></menclose><menclose notation='box'><mi>j</mi></menclose></math>",
        "<math><mtext>\u{3B1}\u{5E9}\u{5DC}</mtext></math>",
        "<math><mi>f</mi><mo linebreak='newline'>=</mo><mi>j</mi></math>",
    ];
    let mut fonts = vec![("Ahem".to_string(), ahem())];
    for name in ["", "CambriaMath"] {
        fonts.push((format!("system {name:?}"), unsafe { mmlw_fonts_new(string(name), std::ptr::null(), 0) }));
    }
    // The hosted run has these, and requires them of the core's tests.
    for file in ["STIXTwoMath.otf", "latinmodern-math.otf"] {
        if let Some(path) = std::env::var_os("MATHML_FONT_DIRECTORY").map(|directory| PathBuf::from(directory).join(file)).filter(|path| path.is_file()) {
            fonts.push((file.to_string(), unsafe { mmlw_fonts_new_from_file(string(path.to_str().unwrap()), 0, std::ptr::null(), 0) }));
        }
    }
    let started = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    assert!(started.is_ok(), "{started:?}");
    let mut outside = Vec::new();
    {
        let imaging: IWICImagingFactory = unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }.unwrap();
        let direct: ID2D1Factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None) }.unwrap();
        // ClearType needs a target without alpha.
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        for (font, fonts) in &fonts {
            assert!(!fonts.is_null(), "{font}");
            // The greatest distance past the left, top, right and bottom, with each way of smoothing.
            let mut greatest = [("grayscale", D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, [f64::NEG_INFINITY; 4]), ("ClearType", D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE, [f64::NEG_INFINITY; 4])];
            for markup in formulas {
                let (formula, _) = layout(markup, *fonts, &[]);
                for (index, scale) in (0..unsafe { mml_layout_row_count(formula) }).flat_map(|index| [0.7, 1.0, 1.25, 2.0].map(|scale| (index, scale))) {
                    let row = unsafe { mml_layout_row(formula, index) };
                    let (width, ascent, descent) = (row.width * scale, row.ascent * scale, row.descent * scale);
                    let (columns, lines) = ((width + 2.0 * ROOM).ceil() as u32 + 1, (ascent + descent + 2.0 * ROOM).ceil() as u32 + 2);
                    let bitmap = unsafe { imaging.CreateBitmap(columns, lines, &GUID_WICPixelFormat32bppBGR, WICBitmapCacheOnLoad) }.unwrap();
                    let target = unsafe { direct.CreateWicBitmapRenderTarget(&bitmap, &properties) }.unwrap();
                    let mut bytes = vec![0u8; (4 * columns * lines) as usize];
                    for (over, down) in [(0.0, 0.0), (0.5, 0.5), (0.25, 0.75), (0.75, 0.25), (0.4, 0.49)] {
                        let (left, baseline) = (ROOM + over, (ROOM + ascent).ceil() + down);
                        for (smoothing, mode, past) in &mut greatest {
                            unsafe {
                                target.BeginDraw();
                                target.Clear(Some(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }));
                                target.SetTextAntialiasMode(*mode);
                                target.SetTransform(&Matrix3x2 { M11: scale as f32, M12: 0.0, M21: 0.0, M22: scale as f32, M31: left as f32, M32: baseline as f32 });
                                let drawn = mmlw_layout_draw_row(formula, *fonts, index, target.as_raw(), 0.0, 0.0, std::ptr::null(), 0);
                                target.EndDraw(None, None).unwrap();
                                assert_eq!(drawn, 0, "HRESULT {drawn:#010x}");
                                bitmap.CopyPixels(std::ptr::null(), 4 * columns, &mut bytes).unwrap();
                            }
                            // The fourth byte of this format is unused.
                            let pixels: Vec<_> = bytes.chunks_exact(4).map(|pixel| [pixel[0], pixel[1], pixel[2], 255]).collect();
                            let found = ink(&pixels, columns).unwrap_or_else(|| panic!("{font}, {markup}: no ink"));
                            let here = [left - found.0 as f64, baseline - ascent - found.1 as f64, found.2 as f64 - (left + width), found.3 as f64 - (baseline + descent)];
                            if here.iter().any(|distance| *distance > CLIPPING_MARGIN + 0.01) {
                                outside.push(format!("{font}, {smoothing}, scale {scale}, at ({over}, {down}), row {index} of {markup}: {here:.2?}"));
                            }
                            for (most, distance) in past.iter_mut().zip(here) {
                                *most = most.max(distance);
                            }
                        }
                    }
                }
                unsafe { mml_layout_free(formula) };
            }
            for (smoothing, _, past) in greatest {
                // Unlike `eprintln!`, this is shown when the test passes.
                writeln!(std::io::stderr(), "Clipping margin: {font}, {smoothing}: ink at most {past:.2?} pixels past the left, top, right and bottom").unwrap();
            }
            unsafe { mmlw_fonts_free(*fonts) };
        }
    }
    unsafe { CoUninitialize() };
    assert!(outside.is_empty(), "ink more than {CLIPPING_MARGIN} pixels past its row's box {} times, as left, top, right, bottom:\n{}", outside.len(), outside.join("\n"));
}

/// A host's render target gets what `mmlw_layout_render` gives, from the whole layout and from each row, and an
/// object of another kind is refused.
#[test]
fn a_render_target_is_drawn_into() {
    let started = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    assert!(started.is_ok(), "{started:?}");
    let fonts = ahem();
    let (formula, _) = layout("<math><mfrac><mn>1</mn><mn>2</mn></mfrac><mo linebreak='newline'>=</mo><msqrt><mn>3</mn></msqrt></math>", fonts, &[]);
    let rows = unsafe { mml_layout_row_count(formula) };
    assert_eq!(rows, 2);
    {
        let imaging: IWICImagingFactory = unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }.unwrap();
        let direct: ID2D1Factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None) }.unwrap();
        let bitmap = unsafe { imaging.CreateBitmap(200, 200, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad) }.unwrap();
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let target = unsafe { direct.CreateWicBitmapRenderTarget(&bitmap, &properties) }.unwrap();
        let unknown: IUnknown = target.cast().unwrap();
        let drawn = |draw: &dyn Fn()| {
            let mut bytes = vec![0u8; 4 * 200 * 200];
            unsafe {
                target.BeginDraw();
                target.Clear(Some(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }));
                target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                target.SetTransform(&Matrix3x2 { M11: 1.5, M12: 0.0, M21: 0.0, M22: 1.5, M31: 0.0, M32: 0.0 });
                draw();
                target.EndDraw(None, None).unwrap();
                bitmap.CopyPixels(std::ptr::null(), 4 * 200, &mut bytes).unwrap();
            }
            bytes.chunks_exact(4).map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]]).collect::<Vec<_>>()
        };
        let whole = |target: *mut c_void| unsafe { mmlw_layout_draw(formula, fonts, target, 10.3, 40.6, std::ptr::null(), 0) };
        let row = |index: usize, target: *mut c_void| unsafe {
            let origin = mml_layout_row(formula, index.min(rows - 1)).origin;
            mmlw_layout_draw_row(formula, fonts, index, target, 10.3 + origin.x as f32, 40.6 - origin.y as f32, std::ptr::null(), 0)
        };
        let expected = render(formula, fonts, 200, 200, 10.3, 40.6, 1.5, &[]);
        assert!(ink(&expected, 200).is_some());
        assert!(drawn(&|| assert_eq!(whole(target.as_raw()), 0)) == expected, "the layout");
        assert!(drawn(&|| assert_eq!(whole(unknown.as_raw()), 0)) == expected, "through IUnknown");
        assert!(drawn(&|| (0..rows).for_each(|index| assert_eq!(row(index, target.as_raw()), 0))) == expected, "the rows");
        // Nothing is drawn for what is refused.
        let refused = drawn(&|| {
            for other in [bitmap.as_raw(), direct.as_raw(), imaging.as_raw()] {
                assert_eq!((whole(other), row(0, other)), (E_NOINTERFACE.0, E_NOINTERFACE.0));
            }
            assert_eq!((whole(std::ptr::null_mut()), row(0, std::ptr::null_mut())), (E_INVALIDARG.0, E_INVALIDARG.0));
            assert_eq!(row(rows, target.as_raw()), E_INVALIDARG.0);
        });
        assert_eq!(ink(&refused, 200), None);
    }
    unsafe {
        mml_layout_free(formula);
        mmlw_fonts_free(fonts);
        CoUninitialize();
    }
}

/// The sizes are those the core gives for the same formulas and font on a Mac.
#[test]
fn rows_rules_and_strokes_are_drawn() {
    let fonts = ahem();
    let (fraction, size) = layout("<math><mn>1</mn><mo>+</mo><mfrac><mn>2</mn><mn>3</mn></mfrac></math>", fonts, &[]);
    assert!((size.width - 66.09).abs() < 0.01 && (size.ascent - 20.20).abs() < 0.01 && (size.descent - 10.20).abs() < 0.01, "{size:?}");
    let pixels = render(fraction, fonts, 80, 60, 0.0, 40.0, 1.0, &[]);
    // The numerator's square, the rule 4.6 above the baseline, and the denominator's square.
    assert_eq!(pixels[(40 - 13) * 80 + 57], [0, 0, 0, 255]);
    assert_ne!(pixels[(40 - 5) * 80 + 57], [255; 4]);
    assert_eq!(pixels[(40 + 3) * 80 + 57], [0, 0, 0, 255]);
    assert_eq!(pixels[(40 - 5) * 80 + 47], [255; 4]);
    // Without a MATH table a radical is stroked: its sign is left of the radicand, 13.94 in.
    let (radical, _) = layout("<math><msqrt><mn>2</mn></msqrt></math>", fonts, &[]);
    let pixels = render(radical, fonts, 60, 50, 5.0, 30.0, 1.0, &[]);
    assert!((0..50).any(|y| (0..18).any(|x| pixels[y * 60 + x] != [255; 4])));
    assert_eq!(pixels[(30 - 8) * 60 + 5 + 24], [0, 0, 0, 255]);
    // Two rows, the second 23.08 below the first.
    let (rows, size) = layout("<math><mn>1</mn><mo linebreak='newline'>+</mo><mn>2</mn></math>", fonts, &[]);
    let pixels = render(rows, fonts, 80, 80, 10.0, 30.0, 1.0, &[]);
    let (_, top, _, bottom) = ink(&pixels, 80).unwrap();
    assert!(top == 14 && (bottom as f64 - (30.0 + size.descent)).abs() <= 1.0, "{size:?}, {bottom}");
    unsafe {
        mml_layout_free(fraction);
        mml_layout_free(radical);
        mml_layout_free(rows);
        mmlw_fonts_free(fonts);
    }
}

#[test]
fn colors_are_the_markups() {
    let fonts = ahem();
    let (formula, _) = layout("<math><mn mathcolor='#00ff00'>1</mn><mn mathbackground='blue' mathcolor='#ff000080'>2</mn></math>", fonts, &[]);
    let pixels = render(formula, fonts, 40, 30, 0.0, 20.0, 1.0, &[]);
    assert_eq!(pixels[10 * 40 + 10], [0, 255, 0, 255]);
    // Half a red over blue.
    let mixed = pixels[10 * 40 + 30];
    assert!(mixed[0].abs_diff(127) <= 2 && mixed[1] == 0 && mixed[2].abs_diff(128) <= 2, "{mixed:?}");
    unsafe {
        mml_layout_free(formula);
        mmlw_fonts_free(fonts);
    }
}

/// Ahem has ASCII alone. The system's fonts for other characters have letters narrower than its squares.
#[test]
fn a_character_the_font_lacks_is_the_systems() {
    let fonts = ahem();
    let (greek, size) = layout("<math><mtext>α</mtext></math>", fonts, &[]);
    assert!(size.width > 5.0 && size.width < 16.0, "{size:?}");
    let (left, _, right, _) = ink(&render(greek, fonts, 60, 60, 10.0, 30.0, 1.0, &[]), 60).unwrap();
    assert!(left >= 9 && right <= 27, "{left} to {right}");
    unsafe { mml_layout_free(greek) };
    for other in ["数学", "שלום", "😀"] {
        let (formula, size) = layout(&format!("<math><mtext>{other}</mtext></math>"), fonts, &[]);
        assert!(size.width > 10.0, "{other}: {size:?}");
        assert!(ink(&render(formula, fonts, 140, 70, 10.0, 40.0, 1.0, &[]), 140).is_some(), "{other}");
        unsafe { mml_layout_free(formula) };
    }
    unsafe { mmlw_fonts_free(fonts) };
}

/// Arial comes with Windows as a file for each style, and the letter that an `mglyph` draws is the one of the file
/// opened by its path. The names are those of `MMLFallback.face_named`.
#[test]
fn a_named_fonts_glyph_is_that_of_its_file() {
    let ahem = ahem();
    let directory = PathBuf::from(std::env::var_os("WINDIR").unwrap()).join("Fonts");
    let draw = |markup: &str, fonts: *const MMLWFonts| {
        let (formula, size) = layout(markup, fonts, &[]);
        let pixels = render(formula, fonts, 60, 60, 10.0, 40.0, 1.0, &[]);
        unsafe { mml_layout_free(formula) };
        ((size.width, size.ascent, size.descent), pixels)
    };
    let of_file = |file: &str| {
        let fonts = unsafe { mmlw_fonts_new_from_file(string(directory.join(file).to_str().unwrap()), 0, std::ptr::null(), 0) };
        assert!(!fonts.is_null(), "{file}");
        let drawn = draw("<math><mtext><mglyph fontfamily='Arial' index='87' alt='x'/></mtext></math>", fonts);
        let letter = draw("<math><mtext>W</mtext></math>", fonts);
        unsafe { mmlw_fonts_free(fonts) };
        // A formula's own font answers to its name before any installed one.
        assert!((drawn.0.0 - letter.0.0).abs() < 0.01, "{file}");
        drawn
    };
    let named = |name: &str, variant: &str| draw(&format!("<math><mtext mathvariant='{variant}'><mglyph fontfamily='{name}' index='87' alt='x'/></mtext></math>"), ahem);
    let files = ["arial.ttf", "arialbd.ttf", "ariali.ttf", "arialbi.ttf"].map(of_file);
    let [regular, bold, italic, bold_italic] = &files;
    assert!(files.iter().enumerate().all(|(index, file)| files[..index].iter().all(|other| other.1 != file.1)));
    for name in ["Arial", "ArialMT", "arial", "ARIALMT"] {
        for (variant, file) in [("normal", regular), ("bold", bold), ("italic", italic), ("bold-italic", bold_italic)] {
            assert!(named(name, variant) == *file, "{name} {variant}");
        }
    }
    for name in ["Arial Bold", "Arial-BoldMT", "arial bold", "ARIAL-BOLDMT"] {
        for (variant, file) in [("normal", bold), ("bold", bold), ("italic", bold_italic), ("bold-italic", bold_italic)] {
            assert!(named(name, variant) == *file, "{name} {variant}");
        }
    }
    // It is its `alt` for a font that is not installed, and a character that the font does not have.
    for variant in ["normal", "bold"] {
        let alt = draw(&format!("<math><mtext mathvariant='{variant}'>x</mtext></math>"), ahem);
        assert!(named("No Such Font", variant) == alt, "{variant}");
    }
    let lacking = draw("<math><mtext><mglyph fontfamily='Arial' index='983040' alt='x'/></mtext></math>", ahem);
    assert_eq!(lacking.0, (20.0, 16.0, 4.0));
    unsafe { mmlw_fonts_free(ahem) };
}

/// The font's AxisHeight is 200 units of its 1000, and 400 more at its greatest weight.
#[test]
fn a_fonts_variations_are_the_layouts() {
    let file = font_file("MathMLVariationTest.ttf");
    for (weight, axis_height) in [(400.0, 4.0), (900.0, 12.0)] {
        let setting = MMLVariation { tag: u32::from_be_bytes(*b"wght"), value: weight };
        let fonts = unsafe { mmlw_fonts_new_from_file(string(&file), 0, &setting, 1) };
        assert!(!fonts.is_null());
        let (formula, size) = layout("<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>", fonts, &[]);
        assert!((size.axis_height - axis_height).abs() < 0.01, "{weight}: {size:?}");
        unsafe {
            mml_layout_free(formula);
            mmlw_fonts_free(fonts);
        }
    }
    assert!(unsafe { mmlw_fonts_new_from_file(string("no such file.ttf"), 0, std::ptr::null(), 0) }.is_null());
}

#[test]
fn an_image_and_a_mask_are_drawn() {
    let fonts = ahem();
    // Opaque blue, and a mask that is opaque throughout.
    let blue = [255u8, 0, 0, 255].repeat(4 * 4);
    let mask = [255u8; 4 * 4];
    let images = [mml_image(string("blue"), 10.0, 10.0), mml_image(string("mask"), 10.0, 10.0)];
    let pictures = [
        MMLWPicture { source: string("blue"), pixels: blue.as_ptr(), width: 4, height: 4, stride: 16, is_mask: false },
        MMLWPicture { source: string("mask"), pixels: mask.as_ptr(), width: 4, height: 4, stride: 4, is_mask: true },
    ];
    let markup = "<math><mi><mglyph src='blue' alt='b'/></mi><mi mathcolor='red'><mglyph src='mask' alt='m'/></mi></math>";
    let (formula, size) = layout(markup, fonts, &images);
    assert!((size.width - 20.0).abs() < 0.01, "{size:?}");
    let pixels = render(formula, fonts, 40, 40, 0.0, 30.0, 1.0, &pictures);
    assert_eq!(pixels[25 * 40 + 5], [255, 0, 0, 255]);
    assert_eq!(pixels[25 * 40 + 15], [0, 0, 255, 255]);
    assert_eq!(pixels[15 * 40 + 5], [255; 4]);
    // An image that is not among the pictures draws nothing.
    assert_eq!(ink(&render(formula, fonts, 40, 40, 0.0, 30.0, 1.0, &[]), 40), None);
    unsafe {
        mml_layout_free(formula);
        mmlw_fonts_free(fonts);
    }
}

#[test]
fn encodings_are_decoded_by_windows() {
    let first_text = |node: *mut MMLNode| {
        let said = text(unsafe { mml_node_text(mml_node_child(node, 0)) });
        unsafe { mml_node_free(node) };
        said
    };
    let mut latin = b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><math><mtext>".to_vec();
    latin.extend([0xE9, 0xD7]);
    latin.extend(b"</mtext></math>");
    assert_eq!(first_text(parse(&latin).unwrap()), "é×");
    let mut japanese = b"<?xml version='1.0' encoding='Shift_JIS'?><math><mtext>".to_vec();
    japanese.extend([0x90, 0x94, 0x8A, 0x77]);
    japanese.extend(b"</mtext></math>");
    assert_eq!(first_text(parse(&japanese).unwrap()), "数学");
    assert_eq!(first_text(parse("<?xml version=\"1.0\" encoding=\"UTF-8\"?><math><mtext>数</mtext></math>".as_bytes()).unwrap()), "数");
    assert_eq!(first_text(parse("<math><mtext>数</mtext></math>".as_bytes()).unwrap()), "数");

    let unknown = parse(b"<?xml version=\"1.0\" encoding=\"no-such-encoding\"?><math/>").unwrap_err();
    assert_eq!(unknown, (MMLStatus::InvalidMarkup, "encoding".to_string()));
    // 0x81 is no character of Shift_JIS's on its own.
    let mut malformed = b"<?xml version='1.0' encoding='Shift_JIS'?><math><mtext>".to_vec();
    malformed.push(0x81);
    malformed.extend(b"</mtext></math>");
    assert_eq!(parse(&malformed).unwrap_err(), (MMLStatus::InvalidMarkup, "encoding".to_string()));
    assert_eq!(parse(b"<math><mi>x</math>").unwrap_err().0, MMLStatus::InvalidMarkup);
    let _ = NONE;

    // The cases that every binding runs: `%` and two hexadecimal digits are one byte of a document.
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../tests/fixtures/formulas/shared-encodings.tsv");
    let file = std::fs::read_to_string(file).unwrap();
    assert_eq!(file.lines().count(), 27);
    for line in file.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let [id, outcome, escaped, expected] = fields[..] else { panic!("{line:?} is not a case") };
        let (mut document, mut rest) = (Vec::new(), escaped.as_bytes());
        while let [first, tail @ ..] = rest {
            match (first, tail) {
                (b'%', [high, low, tail @ ..]) => {
                    document.push(u8::from_str_radix(std::str::from_utf8(&[*high, *low]).unwrap(), 16).unwrap());
                    rest = tail;
                }
                _ => {
                    document.push(*first);
                    rest = tail;
                }
            }
        }
        let result = parse(&document).map(first_text);
        assert_eq!(result, if outcome == "text" { Ok(expected.to_string()) } else { Err((MMLStatus::InvalidMarkup, "encoding".to_string())) }, "{id}");
    }
}

/// The places in a document that Windows decodes are in its text.
#[test]
fn a_document_that_windows_decodes_has_the_places_of_its_text() {
    let markup = b"<?xml version='1.0' encoding='windows-1252'?><math><mi>\xE9</mi><mi>x</mi></math>";
    let (mut node, mut source, mut offset, mut detail) = (std::ptr::null_mut(), std::ptr::null_mut(), 7, std::ptr::null_mut());
    let status = unsafe { mmlw_node_parse_with_source(markup.as_ptr(), markup.len(), false, &mut node, &mut source, &mut offset, &mut detail) };
    assert_eq!((status, offset), (MMLStatus::Ok, -1));
    let start = markup.windows(4).rposition(|part| part == b"<mi>").unwrap();
    let mut place = math_motif_c::common::MMLRange { start: 0, end: 0 };
    assert!(unsafe { math_motif_c::node::mml_source_element(source, 2, &mut place) });
    // The letter is one byte in the document and two in its text.
    assert_eq!((place.start, place.end), (start + 1, start + 1 + "<mi>x</mi>".len()));
    unsafe {
        math_motif_c::node::mml_source_free(source);
        mml_node_free(node);
    }
}
