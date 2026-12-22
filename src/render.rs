use crate::layout::*;
use crate::model::{Frame, Settings};
use std::ptr::{null, null_mut};
use windows::{
    core::{w, Error, Result},
    Win32::{
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Imaging::*,
        },
        System::Com::*,
    },
};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
pub struct Renderer {
    factory: ID2D1Factory,
    dw: IDWriteFactory,
    wic: IWICImagingFactory,
}
fn color(rgb: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: (rgb >> 16) as f32 / 255.,
        g: ((rgb >> 8) & 255) as f32 / 255.,
        b: (rgb & 255) as f32 / 255.,
        a,
    }
}
struct Surface {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
impl Renderer {
    pub unsafe fn new() -> Result<Self> {
        Ok(Self {
            factory: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
            dw: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
            wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
        })
    }
    pub unsafe fn paint(&self, hwnd: HWND, s: &Settings, f: &Frame, dpi: u32) -> Result<()> {
        let (width, height) = dimensions(s);
        let scale = dpi as f32 / 96.;
        let (w, h) = (width as f32, height as f32);
        let (pw, ph) = ((w * scale).round() as i32, (h * scale).round() as i32);
        let bitmap = self.wic.CreateBitmap(
            pw as u32,
            ph as u32,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapCacheOnLoad,
        )?;
        let target = self.factory.CreateWicBitmapRenderTarget(
            &bitmap,
            &D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: dpi as f32,
                dpiY: dpi as f32,
                ..Default::default()
            },
        )?;
        target.BeginDraw();
        target.Clear(Some(&color(0, 0.)));
        target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let brush =
            target.CreateSolidColorBrush(&color(0x101f1d, s.opacity as f32 / 100.), None)?;
        let rect = |left, top, right, bottom| D2D_RECT_F {
            left,
            top,
            right,
            bottom,
        };
        let panel = D2D1_ROUNDED_RECT {
            rect: rect(0.5, 0.5, w - 0.5, h - 0.5),
            radiusX: 18.,
            radiusY: 18.,
        };
        target.FillRoundedRectangle(&panel, &brush);
        if s.opacity > 0 {
            brush.SetColor(&color(0xffffff, 0.17));
            target.DrawRoundedRectangle(&panel, &brush, 1., None)
        }
        // Alpha zero in a layered window passes mouse input through. Keep the
        // resize border and controls hittable even over a transparent panel.
        if s.opacity == 0 {
            brush.SetColor(&color(0, 1. / 255.));
            target.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: rect(3.5, 3.5, w - 3.5, h - 3.5),
                    radiusX: 13.,
                    radiusY: 13.,
                },
                &brush,
                7.,
                None,
            );
            if !s.clean {
                target.FillRectangle(&rect(10., 7., w - 10., 41.), &brush);
                target.FillRectangle(&rect(10., h - 69., w - 10., h - 7.), &brush);
            }
        }
        let accent = [0xb3f3d5, 0xfffdfa, 0xffdc9a, 0xbfdcff][s.color as usize];
        let text = |value: &str,
                    l: f32,
                    t: f32,
                    r: f32,
                    b: f32,
                    size: f32,
                    rgb: u32,
                    align: DWRITE_TEXT_ALIGNMENT,
                    weight: DWRITE_FONT_WEIGHT,
                    mode: u8|
         -> Result<()> {
            if value.is_empty() {
                return Ok(());
            }
            let family = match mode {
                2 => w!("Segoe MDL2 Assets"),
                1 if s.font == 1 => w!("Microsoft JhengHei UI"),
                1 if s.font == 2 => w!("Yu Gothic UI"),
                _ => w!("Segoe UI"),
            };
            let string: Vec<u16> = value.encode_utf16().take(1500).collect();
            let fmt = self.dw.CreateTextFormat(
                family,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("zh-TW"),
            )?;
            fmt.SetTextAlignment(align)?;
            fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            if mode != 1 || b - t < size * 2. {
                fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            }
            let dots = self.dw.CreateEllipsisTrimmingSign(&fmt)?;
            fmt.SetTrimming(
                &DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                },
                &dots,
            )?;
            if s.shadow {
                brush.SetColor(&color(0x000000, 0.8));
                target.DrawText(
                    &string,
                    &fmt,
                    &rect(l + 0.6, t + 1.4, r + 0.6, b + 1.4),
                    &brush,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            }
            brush.SetColor(&color(rgb, 1.));
            target.DrawText(
                &string,
                &fmt,
                &rect(l, t, r, b),
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
            Ok(())
        };
        let center = DWRITE_TEXT_ALIGNMENT_CENTER;
        let leading = DWRITE_TEXT_ALIGNMENT_LEADING;
        let regular = DWRITE_FONT_WEIGHT_NORMAL;
        let bold = DWRITE_FONT_WEIGHT_SEMI_BOLD;
        let icon = |glyph: &str, x: f32, y: f32, col: u32, size: f32| {
            text(
                glyph,
                x - 15.,
                y - 16.,
                x + 15.,
                y + 16.,
                size,
                col,
                center,
                regular,
                2,
            )
        };
        if !s.clean {
            brush.SetColor(&color(accent, 1.));
            for (i, n) in [7., 15., 11., 18., 8.].iter().enumerate() {
                let x = 19. + i as f32 * 4.;
                target.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: rect(x, 23. - n / 2., x + 2.4, 23. + n / 2.),
                        radiusX: 1.2,
                        radiusY: 1.2,
                    },
                    &brush,
                );
            }
            text(
                "播放器  ↗",
                48.,
                5.,
                134.,
                41.,
                14.,
                accent,
                leading,
                bold,
                0,
            )?;
            text(
                &f.title,
                132.,
                5.,
                w - 118.,
                41.,
                14.,
                0xeff6f3,
                leading,
                bold,
                0,
            )?;
            icon(
                if s.pin { "\u{e77a}" } else { "\u{e718}" },
                w - 93.,
                23.,
                if s.pin { accent } else { 0xe3eae8 },
                15.,
            )?;
            icon("\u{e712}", w - 58., 23., 0xe3eae8, 17.)?;
            icon("\u{e921}", w - 23., 23., 0xe3eae8, 14.)?;
            let cy = h - RAIL_Y as f32;
            let left = MARGIN as f32;
            let right = w - left;
            let (now, total, seekable) = f.progress.unwrap_or_default();
            let elapsed = if total > 0 {
                timestamp(now)
            } else {
                "–:––".to_string()
            };
            let end = if total > 0 {
                timestamp(total)
            } else {
                "–:––".to_string()
            };
            let muted = 0xc2d3ce;
            text(
                &elapsed,
                4.,
                cy - 12.,
                left - 2.,
                cy + 12.,
                12.,
                muted,
                center,
                regular,
                0,
            )?;
            text(
                &end,
                right + 2.,
                cy - 12.,
                w - 4.,
                cy + 12.,
                12.,
                muted,
                center,
                regular,
                0,
            )?;
            let line = |x: f32, y: f32, r: f32, b: f32, stroke: f32| {
                target.DrawLine(
                    D2D_POINT_2F { x, y },
                    D2D_POINT_2F { x: r, y: b },
                    &brush,
                    stroke,
                    None,
                );
            };
            brush.SetColor(&color(0xffffff, 0.30));
            line(left, cy, right, cy, 4.);
            if total > 0 {
                let px = left + (right - left) * (now as f32 / total as f32).clamp(0., 1.);
                brush.SetColor(&color(if seekable { accent } else { muted }, 1.));
                line(left, cy, px, cy, 4.);
                if seekable {
                    target.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: D2D_POINT_2F { x: px, y: cy },
                            radiusX: 5.,
                            radiusY: 5.,
                        },
                        &brush,
                    );
                }
            }
            brush.SetColor(&color(muted, 0.65));
            for len in [5., 10.] {
                line(w - 9. - len, h - 9., w - 9., h - 9. - len, 1.3);
            }
            let y = h - 24.;
            icon("\u{e892}", w / 2. - 47., y, 0xe3eae8, 16.)?;
            brush.SetColor(&color(accent, 1.));
            target.FillEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: w / 2., y },
                    radiusX: 17.,
                    radiusY: 17.,
                },
                &brush,
            );
            icon(
                if f.playing { "\u{e769}" } else { "\u{e768}" },
                w / 2.,
                y,
                0x101f1d,
                15.,
            )?;
            icon("\u{e893}", w / 2. + 47., y, 0xe3eae8, 16.)?;
            text(
                &f.info,
                18.,
                y - 17.,
                w / 2. - 72.,
                y + 17.,
                12.,
                0xc2d3ce,
                leading,
                regular,
                0,
            )?;
            text(
                &format!("{}%", s.opacity),
                w - 90.,
                y - 17.,
                w - 30.,
                y + 17.,
                12.,
                0xc2d3ce,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
                regular,
                0,
            )?;
        }
        let size = s.size as f32;
        let small = (size * 0.68).max(13.);
        let available = h - chrome(s) as f32;
        let secondary = size + 6.;
        let main = (available - (s.lines - 1) as f32 * secondary).min(size * 3.9 + 12.);
        let padding =
            ((available - main - (s.lines - 1) as f32 * secondary) / s.lines as f32).max(0.);
        let mut y = if s.clean { 8. } else { 41. } + padding / 2.;
        if s.lines == 3 {
            text(
                &f.rows[0],
                18.,
                y,
                w - 18.,
                y + size + 6.,
                small,
                0xbcd0c8,
                center,
                regular,
                1,
            )?;
            y += secondary + padding;
        }
        text(
            &f.rows[1],
            14.,
            y,
            w - 14.,
            y + main,
            size,
            accent,
            center,
            if s.bold {
                DWRITE_FONT_WEIGHT_BOLD
            } else {
                regular
            },
            1,
        )?;
        y += main + padding;
        if s.lines >= 2 {
            text(
                &f.rows[2],
                18.,
                y,
                w - 18.,
                y + size + 6.,
                small,
                0xc8dbd4,
                center,
                regular,
                1,
            )?;
        }
        target.EndDraw(None, None)?;
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = pw;
        bi.bmiHeader.biHeight = -ph;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return Err(Error::from_win32());
        }
        let mut bits = null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bmp.is_null() {
            DeleteDC(dc);
            return Err(Error::from_win32());
        }
        let _surface = Surface {
            dc,
            bmp,
            old: SelectObject(dc, bmp),
        };
        bitmap.CopyPixels(
            null(),
            pw as u32 * 4,
            std::slice::from_raw_parts_mut(bits.cast(), (pw * ph * 4) as usize),
        )?;
        let blend = BLENDFUNCTION {
            BlendOp: 0,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: 1,
        };
        if UpdateLayeredWindow(
            hwnd,
            null_mut(),
            null(),
            &SIZE { cx: pw, cy: ph },
            dc,
            &POINT { x: 0, y: 0 },
            0,
            &blend,
            ULW_ALPHA,
        ) == 0
        {
            return Err(Error::from_win32());
        }
        Ok(())
    }
}
