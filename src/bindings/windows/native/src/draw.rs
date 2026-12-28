//! Drawing a layout's commands with Direct2D. The core's y grows upward from a row's baseline and
//! Direct2D's downward, so every y changes its sign here, once.

use std::ffi::c_void;
use std::mem::ManuallyDrop;

use math_motif_c::common::MMLString;
use math_motif_c::guard;
use math_motif_c::layout::{
    MMLColor, MMLCommand, MMLCommandKind, MMLGlyphs, MMLImagePlace, MMLLayout, MMLPath, MMLPathVerb, MMLPoint, MMLRect, mml_layout_commands, mml_layout_face,
    mml_layout_row, mml_layout_row_count,
};
use windows::Win32::Foundation::{E_INVALIDARG, E_UNEXPECTED, RPC_E_CHANGED_MODE};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM};
use windows::Win32::Graphics::Imaging::{CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapCacheOnLoad, WICBitmapLockRead, WICRect};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::core::{Error, IUnknown, Interface, Result};
use windows_numerics::{Matrix3x2, Vector2};

use crate::font_cache::MMLWFonts;
use crate::fonts::factory;

/// An image that an `mglyph` names, to draw: the pixels of the image whose size `MMLStyle.images` gave.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MMLWPicture {
    /// The `mglyph`'s `src`, exactly as the markup has it.
    pub source: MMLString,
    /// Rows from the top, each `stride` bytes from the one before: four bytes a pixel, blue, green, red
    /// and alpha, with the colors multiplied by the alpha, or one byte of alpha for a mask.
    pub pixels: *const u8,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    /// Whether the image is a mask, which is filled with its token's color.
    pub is_mask: bool,
}

// The structure's size and the place of each field on a 64-bit system, which a host that declares it for
// itself, as the C# library does, has to match.
#[cfg(target_pointer_width = "64")]
const _: () = {
    use std::mem::{offset_of, size_of};
    assert!(size_of::<MMLWPicture>() == 40 && align_of::<MMLWPicture>() == 8);
    assert!(offset_of!(MMLWPicture, source) == 0 && offset_of!(MMLWPicture, pixels) == 16 && offset_of!(MMLWPicture, width) == 24);
    assert!(offset_of!(MMLWPicture, height) == 28 && offset_of!(MMLWPicture, stride) == 32 && offset_of!(MMLWPicture, is_mask) == 36);
};

/// # Safety
/// `data` must be NULL or have `count` values that outlive `'a`.
unsafe fn slice<'a, T>(data: *const T, count: usize) -> &'a [T] {
    if data.is_null() || count == 0 { &[] } else { unsafe { std::slice::from_raw_parts(data, count) } }
}

/// # Safety
/// `text` must have `length` bytes that outlive `'a`.
unsafe fn bytes<'a>(text: MMLString) -> &'a [u8] {
    unsafe { slice(text.data.cast(), text.length) }
}

fn color(color: MMLColor) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: color.red as f32, g: color.green as f32, b: color.blue as f32, a: color.alpha as f32 }
}

/// What draws one row: the target, where the row's baseline starts on it, and one brush whose color
/// each command sets.
struct Row<'a> {
    target: &'a ID2D1RenderTarget,
    brush: ID2D1SolidColorBrush,
    fonts: &'a MMLWFonts,
    layout: *const MMLLayout,
    pictures: &'a [MMLWPicture],
    x: f64,
    y: f64,
}

impl Row<'_> {
    /// A point of the core's, which is from `origin`, on the target.
    fn point(&self, origin: MMLPoint, point: MMLPoint) -> Vector2 {
        Vector2 { X: (self.x + origin.x + point.x) as f32, Y: (self.y - origin.y - point.y) as f32 }
    }

    /// A rectangle of the core's, which is from `origin` and from its least corner, on the target.
    fn rect(&self, origin: MMLPoint, rect: MMLRect) -> D2D_RECT_F {
        let left = self.x + origin.x + rect.x;
        let bottom = self.y - origin.y - rect.y;
        D2D_RECT_F { left: left as f32, top: (bottom - rect.height) as f32, right: (left + rect.width) as f32, bottom: bottom as f32 }
    }

    /// Draws with `transform` before the target's own, and puts the target's back.
    unsafe fn transformed(&self, transform: Matrix3x2, draw: impl FnOnce() -> Result<()>) -> Result<()> {
        let mut before = Matrix3x2::identity();
        unsafe {
            self.target.GetTransform(&mut before);
            self.target.SetTransform(&(transform * before));
            let drawn = draw();
            self.target.SetTransform(&before);
            drawn
        }
    }

    unsafe fn command(&self, command: &MMLCommand) -> Result<()> {
        unsafe {
            self.brush.SetColor(&color(command.color));
            match command.kind {
                MMLCommandKind::Glyphs => self.glyphs(command.origin, &command.content.glyphs),
                MMLCommandKind::Rect => {
                    self.target.FillRectangle(&self.rect(command.origin, command.content.rect), &self.brush);
                    Ok(())
                }
                MMLCommandKind::Path => self.path(command.origin, &command.content.path),
                MMLCommandKind::Image => self.image(command.origin, &command.content.image),
            }
        }
    }

    unsafe fn glyphs(&self, origin: MMLPoint, run: &MMLGlyphs) -> Result<()> {
        let Some(face) = self.fonts.source.face(unsafe { mml_layout_face(self.layout, run.face) }) else { return Ok(()) };
        let (glyphs, positions) = unsafe { (slice(run.glyphs, run.count), slice(run.positions, run.count)) };
        if glyphs.is_empty() {
            return Ok(());
        }
        // Each glyph is placed by its offset from the run's origin, so none advances.
        let advances = vec![0f32; glyphs.len()];
        let offsets: Vec<_> = positions.iter().map(|position| DWRITE_GLYPH_OFFSET { advanceOffset: position.x as f32, ascenderOffset: position.y as f32 }).collect();
        let transform = run.transform;
        let is_plain = (transform.a, transform.b, transform.c, transform.d, transform.tx, transform.ty) == (1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        let start = self.point(origin, MMLPoint { x: 0.0, y: 0.0 });
        // A reflected run is turned around about its own right edge.
        let mirror = Matrix3x2 { M11: -1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: start.X + run.reflection_width as f32, M32: start.Y };
        let draw = |first: usize, count: usize, at: Vector2| unsafe {
            let mut glyph_run = DWRITE_GLYPH_RUN {
                fontFace: ManuallyDrop::new(Some(face.direct.clone())),
                fontEmSize: run.size as f32,
                glyphCount: count as u32,
                glyphIndices: glyphs[first..].as_ptr(),
                glyphAdvances: advances[first..].as_ptr(),
                glyphOffsets: offsets[first..].as_ptr(),
                isSideways: false.into(),
                bidiLevel: 0,
            };
            let drawn = self.glyph_run(at, &glyph_run, face.is_colored);
            ManuallyDrop::drop(&mut glyph_run.fontFace);
            drawn
        };
        unsafe {
            if is_plain && !run.is_reflected {
                return draw(0, glyphs.len(), start);
            }
            if is_plain {
                return self.transformed(mirror, || draw(0, glyphs.len(), Vector2 { X: 0.0, Y: 0.0 }));
            }
            // The core's (x, y) goes to (ax + cy + tx, bx + dy + ty), with y up: each glyph is changed
            // about its own origin.
            let about = Matrix3x2 { M11: transform.a as f32, M12: -transform.b as f32, M21: -transform.c as f32, M22: transform.d as f32, M31: transform.tx as f32, M32: -transform.ty as f32 };
            let zero = [DWRITE_GLYPH_OFFSET::default()];
            for (index, position) in positions.iter().enumerate() {
                let place = Matrix3x2::translation(position.x as f32, -position.y as f32);
                let outer = if run.is_reflected { mirror } else { Matrix3x2::translation(start.X, start.Y) };
                self.transformed(about * place * outer, || {
                    let mut glyph_run = DWRITE_GLYPH_RUN {
                        fontFace: ManuallyDrop::new(Some(face.direct.clone())),
                        fontEmSize: run.size as f32,
                        glyphCount: 1,
                        glyphIndices: glyphs[index..].as_ptr(),
                        glyphAdvances: advances.as_ptr(),
                        glyphOffsets: zero.as_ptr(),
                        isSideways: false.into(),
                        bidiLevel: 0,
                    };
                    let drawn = self.glyph_run(Vector2 { X: 0.0, Y: 0.0 }, &glyph_run, face.is_colored);
                    ManuallyDrop::drop(&mut glyph_run.fontFace);
                    drawn
                })?;
            }
            Ok(())
        }
    }

    /// Draws a run in the brush's color, or, for a font with layers of color, each layer in its own.
    unsafe fn glyph_run(&self, at: Vector2, run: &DWRITE_GLYPH_RUN, is_colored: bool) -> Result<()> {
        unsafe {
            let layers = if is_colored { factory().and_then(|factory| factory.cast::<IDWriteFactory4>().ok()) } else { None }.and_then(|factory| {
                let outlines = DWRITE_GLYPH_IMAGE_FORMATS_TRUETYPE | DWRITE_GLYPH_IMAGE_FORMATS_CFF | DWRITE_GLYPH_IMAGE_FORMATS_COLR;
                // Without layers for these glyphs this fails, and they are drawn as any others.
                factory.TranslateColorGlyphRun(at, run, None, outlines, DWRITE_MEASURING_MODE_NATURAL, None, 0).ok()
            });
            let Some(layers) = layers else {
                self.target.DrawGlyphRun(at, run, &self.brush, DWRITE_MEASURING_MODE_NATURAL);
                return Ok(());
            };
            let own = self.brush.GetColor();
            while layers.MoveNext()?.as_bool() {
                let layer = &*layers.GetCurrentRun()?;
                // A layer without a color of its own takes the text's.
                let shade = if layer.Base.paletteIndex == 0xFFFF { own } else { D2D1_COLOR_F { r: layer.Base.runColor.r, g: layer.Base.runColor.g, b: layer.Base.runColor.b, a: layer.Base.runColor.a * own.a } };
                self.brush.SetColor(&shade);
                self.target.DrawGlyphRun(Vector2 { X: layer.Base.baselineOriginX, Y: layer.Base.baselineOriginY }, &layer.Base.glyphRun, &self.brush, DWRITE_MEASURING_MODE_NATURAL);
            }
            self.brush.SetColor(&own);
            Ok(())
        }
    }

    unsafe fn path(&self, origin: MMLPoint, path: &MMLPath) -> Result<()> {
        // Direct2D strokes a line of no width a pixel wide, where there is nothing to draw.
        if !path.is_filled && !(path.line_width > 0.0) {
            return Ok(());
        }
        unsafe {
            let factory = self.target.GetFactory()?;
            let geometry = factory.CreatePathGeometry()?;
            let sink = geometry.Open()?;
            // The nonzero rule.
            sink.SetFillMode(D2D1_FILL_MODE_WINDING);
            let begin = if path.is_filled { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW };
            let mut is_open = false;
            for element in slice(path.elements, path.count) {
                let points = element.points.map(|point| self.point(origin, point));
                // A layout's paths have no number that is not a verb.
                let Some(verb) = MMLPathVerb::numbered(element.verb) else { continue };
                if verb == MMLPathVerb::Close {
                    if is_open {
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    }
                    is_open = false;
                    continue;
                }
                if verb == MMLPathVerb::Move || !is_open {
                    if is_open {
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    sink.BeginFigure(points[0], begin);
                    is_open = true;
                }
                match verb {
                    MMLPathVerb::Line => sink.AddLine(points[0]),
                    MMLPathVerb::Quad => sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: points[0], point2: points[1] }),
                    MMLPathVerb::Curve => sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: points[0], point2: points[1], point3: points[2] }),
                    MMLPathVerb::Move | MMLPathVerb::Close => {}
                }
            }
            if is_open {
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close()?;
            if path.is_filled {
                self.target.FillGeometry(&geometry, &self.brush, None);
                return Ok(());
            }
            // Direct2D takes the lengths of dashes in widths of the line.
            let width = path.line_width as f32;
            let dashes: Vec<f32> = slice(path.dashes, path.dash_count).iter().map(|length| *length as f32 / width).collect();
            let round = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 10.0,
                dashStyle: if dashes.is_empty() { D2D1_DASH_STYLE_SOLID } else { D2D1_DASH_STYLE_CUSTOM },
                dashOffset: 0.0,
            };
            let style = factory.CreateStrokeStyle(&round, (!dashes.is_empty()).then_some(&dashes[..]))?;
            self.target.DrawGeometry(&geometry, &self.brush, width, &style);
            Ok(())
        }
    }

    unsafe fn image(&self, origin: MMLPoint, place: &MMLImagePlace) -> Result<()> {
        unsafe {
            let Some(picture) = self.pictures.iter().find(|picture| bytes(picture.source) == bytes(place.source)) else { return Ok(()) };
            let least = if picture.is_mask { 1 } else { 4 };
            if picture.pixels.is_null() || picture.width == 0 || picture.height == 0 || (picture.stride as u64) < least * picture.width as u64 {
                return Ok(());
            }
            let format = D2D1_PIXEL_FORMAT { format: if picture.is_mask { DXGI_FORMAT_A8_UNORM } else { DXGI_FORMAT_B8G8R8A8_UNORM }, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };
            let properties = D2D1_BITMAP_PROPERTIES { pixelFormat: format, dpiX: 96.0, dpiY: 96.0 };
            let bitmap = self.target.CreateBitmap(D2D_SIZE_U { width: picture.width, height: picture.height }, Some(picture.pixels.cast()), picture.stride, &properties)?;
            let rect = self.rect(origin, place.rect);
            if !picture.is_mask {
                self.target.DrawBitmap(&bitmap, Some(&rect), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                return Ok(());
            }
            // A mask is filled with the brush, which Direct2D does only without antialiasing.
            let before = self.target.GetAntialiasMode();
            self.target.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
            self.target.FillOpacityMask(&bitmap, &self.brush, D2D1_OPACITY_MASK_CONTENT_GRAPHICS, Some(&rect), None);
            self.target.SetAntialiasMode(before);
            Ok(())
        }
    }
}

/// # Safety
/// As `mmlw_layout_draw_row` requires.
unsafe fn draw_row(layout: *const MMLLayout, fonts: &MMLWFonts, index: usize, target: &ID2D1RenderTarget, x: f32, y: f32, pictures: &[MMLWPicture]) -> Result<()> {
    unsafe {
        let mut count = 0;
        let commands = slice(mml_layout_commands(layout, index, &mut count), count);
        let brush = target.CreateSolidColorBrush(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }, None)?;
        let row = Row { target, brush, fonts, layout, pictures, x: x as f64, y: y as f64 };
        commands.iter().try_for_each(|command| row.command(command))
    }
}

/// Draws every row at its origin from (`x`, `y`).
///
/// # Safety
/// As `mmlw_layout_draw` requires.
unsafe fn draw(layout: *const MMLLayout, fonts: &MMLWFonts, target: &ID2D1RenderTarget, x: f32, y: f32, pictures: &[MMLWPicture]) -> Result<()> {
    (0..unsafe { mml_layout_row_count(layout) }).try_for_each(|index| unsafe {
        let origin = mml_layout_row(layout, index).origin;
        draw_row(layout, fonts, index, target, x + origin.x as f32, y - origin.y as f32, pictures)
    })
}

/// What `draws` does with the layout, the fonts and the render target that C gave. The target is asked for its
/// interface: a pointer to another of a render target's interfaces works, and one to an object of another kind
/// is an error, where a call through it would run whatever that object has in the same place.
///
/// # Safety
/// `layout`, `fonts` and `render_target` must be NULL or what the functions below say.
unsafe fn on_target(layout: *const MMLLayout, fonts: *const MMLWFonts, render_target: *mut c_void, draws: impl FnOnce(&MMLWFonts, &ID2D1RenderTarget) -> Result<()>) -> Result<()> {
    match unsafe { (fonts.as_ref(), IUnknown::from_raw_borrowed(&render_target)) } {
        (Some(fonts), Some(target)) if !layout.is_null() => draws(fonts, &target.cast()?),
        _ => Err(Error::from(E_INVALIDARG)),
    }
}

/// The HRESULT of what was drawn.
fn status(drawn: Result<()>) -> i32 {
    drawn.map_or_else(|error| error.code().0, |()| 0)
}

/// Draws every row of a layout that was made with `fonts`, each at its origin from (`x`, `y`), into
/// `render_target`, between its BeginDraw and EndDraw: a pointer to an `ID2D1RenderTarget`, or to another COM
/// interface of the same object. The first row's baseline starts at (`x`, `y`), unless that row is indented.
/// The target's transform and other state are as they were afterward. An `mglyph` whose image is not among
/// `pictures` draws nothing. Returns an HRESULT: S_OK, E_INVALIDARG for a NULL, E_NOINTERFACE for an object
/// that is no render target, what Direct2D or DirectWrite failed with, which leaves out the rest, or
/// E_UNEXPECTED for a defect in this library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mmlw_layout_draw(
    layout: *const MMLLayout,
    fonts: *const MMLWFonts,
    render_target: *mut c_void,
    x: f32,
    y: f32,
    pictures: *const MMLWPicture,
    picture_count: usize,
) -> i32 {
    guard!(E_UNEXPECTED.0, status(unsafe {
        on_target(layout, fonts, render_target, |fonts, target| draw(layout, fonts, target, x, y, slice(pictures, picture_count)))
    }))
}

/// Draws the row at `index` alone, with the left end of its baseline at (`x`, `y`), and otherwise as
/// `mmlw_layout_draw` does. E_INVALIDARG is also for a row past the last.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mmlw_layout_draw_row(
    layout: *const MMLLayout,
    fonts: *const MMLWFonts,
    index: usize,
    render_target: *mut c_void,
    x: f32,
    y: f32,
    pictures: *const MMLWPicture,
    picture_count: usize,
) -> i32 {
    guard!(E_UNEXPECTED.0, status(unsafe {
        on_target(layout, fonts, render_target, |fonts, target| {
            if index >= mml_layout_row_count(layout) {
                return Err(Error::from(E_INVALIDARG));
            }
            draw_row(layout, fonts, index, target, x, y, slice(pictures, picture_count))
        })
    }))
}

/// Draws every row of a layout into `pixels`, for a host without a render target: `height` rows of
/// `width` pixels from the top, four bytes each, blue, green, red and alpha, with the colors multiplied
/// by the alpha. The first row's baseline starts at (`x`, `y`) in the layout's units, of which each is
/// `scale` pixels, over `background`. Returns an HRESULT, as `mmlw_layout_draw` does.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mmlw_layout_render(
    layout: *const MMLLayout,
    fonts: *const MMLWFonts,
    width: u32,
    height: u32,
    x: f32,
    y: f32,
    scale: f32,
    background: MMLColor,
    pictures: *const MMLWPicture,
    picture_count: usize,
    pixels: *mut u8,
) -> i32 {
    guard!(E_UNEXPECTED.0, unsafe {
        let Some(fonts) = fonts.as_ref() else { return E_INVALIDARG.0 };
        if layout.is_null() || pixels.is_null() || width == 0 || height == 0 || !(scale > 0.0) {
            return E_INVALIDARG.0;
        }
        // The imaging component needs COM on this thread. A thread that has it another way keeps it so.
        let started = CoInitializeEx(None, COINIT_MULTITHREADED);
        if started.is_err() && started != RPC_E_CHANGED_MODE {
            return started.0;
        }
        let rendered = render(layout, fonts, width, height, x, y, scale, background, slice(pictures, picture_count), pixels);
        if started.is_ok() {
            CoUninitialize();
        }
        status(rendered)
    })
}

/// # Safety
/// As `mmlw_layout_render` requires, with COM started on this thread.
#[allow(clippy::too_many_arguments)]
unsafe fn render(layout: *const MMLLayout, fonts: &MMLWFonts, width: u32, height: u32, x: f32, y: f32, scale: f32, background: MMLColor, pictures: &[MMLWPicture], pixels: *mut u8) -> Result<()> {
    unsafe {
        let imaging: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bitmap = imaging.CreateBitmap(width, height, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
        let direct: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None)?;
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let target = direct.CreateWicBitmapRenderTarget(&bitmap, &properties)?;
        target.BeginDraw();
        target.Clear(Some(&color(background)));
        // Text over what may be transparent has no colored fringes.
        target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        target.SetTransform(&Matrix3x2 { M11: scale, M12: 0.0, M21: 0.0, M22: scale, M31: 0.0, M32: 0.0 });
        let drawn = draw(layout, fonts, &target, x, y, pictures);
        target.EndDraw(None, None)?;
        drawn?;
        let area = WICRect { X: 0, Y: 0, Width: width as i32, Height: height as i32 };
        let lock = bitmap.Lock(&area, WICBitmapLockRead.0 as u32)?;
        let stride = lock.GetStride()? as usize;
        let (mut size, mut data) = (0, std::ptr::null_mut());
        lock.GetDataPointer(&mut size, &mut data)?;
        let row = 4 * width as usize;
        if data.is_null() || stride < row || (size as usize) < stride * (height as usize - 1) + row {
            return Err(Error::from(E_UNEXPECTED));
        }
        for line in 0..height as usize {
            std::ptr::copy_nonoverlapping(data.add(line * stride), pixels.add(line * row), row);
        }
        Ok(())
    }
}
