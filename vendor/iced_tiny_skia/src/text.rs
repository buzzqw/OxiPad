use crate::core::alignment;
use crate::core::text::{Alignment, Shaping};
use crate::core::{Color, Font, Pixels, Point, Rectangle, Transformation};
use crate::graphics::text::cache::{self, Cache};
use crate::graphics::text::editor;
use crate::graphics::text::font_system;
use crate::graphics::text::paragraph;

use rustc_hash::{FxHashMap, FxHashSet};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::hash_map;

#[derive(Debug)]
pub struct Pipeline {
    glyph_cache: GlyphCache,
    cache: RefCell<Cache>,
}

impl Pipeline {
    pub fn new() -> Self {
        Pipeline {
            glyph_cache: GlyphCache::new(),
            cache: RefCell::new(Cache::new()),
        }
    }

    // TODO: Shared engine
    #[allow(dead_code)]
    pub fn load_font(&mut self, bytes: Cow<'static, [u8]>) {
        font_system()
            .write()
            .expect("Write font system")
            .load_font(bytes);

        self.cache = RefCell::new(Cache::new());
    }

    pub fn draw_paragraph(
        &mut self,
        paragraph: &paragraph::Weak,
        position: Point,
        color: Color,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip_mask: Option<&tiny_skia::Mask>,
        transformation: Transformation,
    ) {
        let Some(paragraph) = paragraph.upgrade() else {
            return;
        };

        let mut font_system = font_system().write().expect("Write font system");

        draw(
            font_system.raw(),
            &mut self.glyph_cache,
            paragraph.buffer(),
            position,
            color,
            pixels,
            clip_mask,
            transformation,
        );
    }

    pub fn draw_editor(
        &mut self,
        editor: &editor::Weak,
        position: Point,
        color: Color,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip_mask: Option<&tiny_skia::Mask>,
        transformation: Transformation,
    ) {
        let Some(editor) = editor.upgrade() else {
            return;
        };

        let mut font_system = font_system().write().expect("Write font system");

        draw(
            font_system.raw(),
            &mut self.glyph_cache,
            editor.buffer(),
            position,
            color,
            pixels,
            clip_mask,
            transformation,
        );
    }

    pub fn draw_cached(
        &mut self,
        content: &str,
        bounds: Rectangle,
        color: Color,
        size: Pixels,
        line_height: Pixels,
        font: Font,
        align_x: Alignment,
        align_y: alignment::Vertical,
        shaping: Shaping,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip_mask: Option<&tiny_skia::Mask>,
        transformation: Transformation,
    ) {
        let line_height = f32::from(line_height);

        let mut font_system = font_system().write().expect("Write font system");
        let font_system = font_system.raw();

        let key = cache::Key {
            bounds: bounds.size(),
            content,
            font,
            size: size.into(),
            line_height,
            shaping,
            align_x,
        };

        let (_, entry) = self.cache.get_mut().allocate(font_system, key);

        let width = entry.min_bounds.width;
        let height = entry.min_bounds.height;

        let x = match align_x {
            Alignment::Default | Alignment::Left | Alignment::Justified => {
                bounds.x
            }
            Alignment::Center => bounds.x - width / 2.0,
            Alignment::Right => bounds.x - width,
        };

        let y = match align_y {
            alignment::Vertical::Top => bounds.y,
            alignment::Vertical::Center => bounds.y - height / 2.0,
            alignment::Vertical::Bottom => bounds.y - height,
        };

        draw(
            font_system,
            &mut self.glyph_cache,
            &entry.buffer,
            Point::new(x, y),
            color,
            pixels,
            clip_mask,
            transformation,
        );
    }

    pub fn draw_raw(
        &mut self,
        buffer: &cosmic_text::Buffer,
        position: Point,
        color: Color,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        clip_mask: Option<&tiny_skia::Mask>,
        transformation: Transformation,
    ) {
        let mut font_system = font_system().write().expect("Write font system");

        draw(
            font_system.raw(),
            &mut self.glyph_cache,
            buffer,
            position,
            color,
            pixels,
            clip_mask,
            transformation,
        );
    }

    pub fn trim_cache(&mut self) {
        self.cache.get_mut().trim();
        self.glyph_cache.trim();
    }
}

fn draw(
    font_system: &mut cosmic_text::FontSystem,
    glyph_cache: &mut GlyphCache,
    buffer: &cosmic_text::Buffer,
    position: Point,
    color: Color,
    pixels: &mut tiny_skia::PixmapMut<'_>,
    clip_mask: Option<&tiny_skia::Mask>,
    transformation: Transformation,
) {
    let position = position * transformation;

    let mut swash = cosmic_text::SwashCache::new();

    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            let physical_glyph = glyph.physical(
                (position.x, position.y),
                transformation.scale_factor(),
            );

            if let Some((buffer, placement)) = glyph_cache.allocate(
                physical_glyph.cache_key,
                glyph.color_opt.map(from_color).unwrap_or(color),
                font_system,
                &mut swash,
            ) {
                let x = physical_glyph.x + placement.left;
                let y = physical_glyph.y - placement.top
                    + (run.line_y * transformation.scale_factor()).round()
                        as i32;

                // OxiPad: opaque text is a plain blend, no shader needed.
                if color.a == 1.0
                    && glyph.color_opt.is_none_or(|c| c.a() == 255)
                    && blit(pixels, clip_mask, x, y, buffer, placement.width)
                {
                    continue;
                }

                let pixmap = tiny_skia::PixmapRef::from_bytes(
                    buffer,
                    placement.width,
                    placement.height,
                )
                .expect("Create glyph pixel map");

                let opacity = color.a
                    * glyph
                        .color_opt
                        .map(|c| c.a() as f32 / 255.0)
                        .unwrap_or(1.0);

                pixels.draw_pixmap(
                    x,
                    y,
                    pixmap,
                    &tiny_skia::PixmapPaint {
                        opacity,
                        ..tiny_skia::PixmapPaint::default()
                    },
                    tiny_skia::Transform::identity(),
                    clip_mask,
                );
            }
        }
    }
}

/// OxiPad: source-over of a premultiplied glyph on whole pixels, with the
/// same result as `draw_pixmap` (nearest filter, opacity 1). Clip masks here
/// are drawn without anti-aliasing: each byte is 0 or 255.
///
/// Returns `false`, drawing nothing, if the mask has another size or the
/// glyph starts outside the pixmap (`draw_pixmap` rounds negative positions
/// in its own way).
fn blit(
    pixels: &mut tiny_skia::PixmapMut<'_>,
    clip_mask: Option<&tiny_skia::Mask>,
    x: i32,
    y: i32,
    glyph: &[u8],
    glyph_width: u32,
) -> bool {
    let (width, height) = (pixels.width() as i32, pixels.height() as i32);

    if x < 0
        || y < 0
        || clip_mask.is_some_and(|mask| {
            (mask.width() as i32, mask.height() as i32) != (width, height)
        })
    {
        return false;
    }

    let columns = (glyph_width as i32).min(width - x);

    if columns <= 0 {
        return true;
    }

    let glyph: &[[u8; 4]] = bytemuck::cast_slice(glyph);
    let target: &mut [[u8; 4]] = bytemuck::cast_slice_mut(pixels.data_mut());

    for (line, source) in
        (y..height).zip(glyph.chunks_exact(glyph_width as usize))
    {
        let start = line as usize * width as usize + x as usize;
        let span = start..start + columns as usize;
        let mask = clip_mask.map(|mask| &mask.data()[span.clone()]);

        for (i, (target, source)) in
            target[span].iter_mut().zip(source).enumerate()
        {
            if source[3] == 0 || mask.is_some_and(|mask| mask[i] == 0) {
                continue;
            }

            let inverse = 255 - u32::from(source[3]);

            for (target, source) in target.iter_mut().zip(source) {
                // Exact rounded division by 255 in this range.
                let kept = ((u32::from(*target) * inverse + 128) * 257) >> 16;
                *target = source + kept as u8;
            }
        }
    }

    true
}

fn from_color(color: cosmic_text::Color) -> Color {
    let [r, g, b, a] = color.as_rgba();

    Color::from_rgba8(r, g, b, a as f32 / 255.0)
}

#[derive(Debug, Clone, Default)]
struct GlyphCache {
    entries: FxHashMap<
        (cosmic_text::CacheKey, [u8; 3]),
        (Vec<u32>, cosmic_text::Placement),
    >,
    recently_used: FxHashSet<(cosmic_text::CacheKey, [u8; 3])>,
    trim_count: usize,
}

impl GlyphCache {
    const TRIM_INTERVAL: usize = 300;
    const CAPACITY_LIMIT: usize = 16 * 1024;

    fn new() -> Self {
        GlyphCache::default()
    }

    fn allocate(
        &mut self,
        cache_key: cosmic_text::CacheKey,
        color: Color,
        font_system: &mut cosmic_text::FontSystem,
        swash: &mut cosmic_text::SwashCache,
    ) -> Option<(&[u8], cosmic_text::Placement)> {
        let [r, g, b, _a] = color.into_rgba8();
        let key = (cache_key, [r, g, b]);

        if let hash_map::Entry::Vacant(entry) = self.entries.entry(key) {
            // TODO: Outline support
            let image = swash.get_image_uncached(font_system, cache_key)?;

            let glyph_size = image.placement.width as usize
                * image.placement.height as usize;

            if glyph_size == 0 {
                // OxiPad: remember blanks too. Spaces were hinted and
                // rasterized again on every frame.
                let _ = entry.insert((Vec::new(), image.placement));
                let _ = self.recently_used.insert(key);

                return None;
            }

            let mut buffer = vec![0u32; glyph_size];

            match image.content {
                cosmic_text::SwashContent::Mask => {
                    let mut i = 0;

                    // TODO: Blend alpha

                    for _y in 0..image.placement.height {
                        for _x in 0..image.placement.width {
                            buffer[i] = bytemuck::cast(
                                tiny_skia::ColorU8::from_rgba(
                                    b,
                                    g,
                                    r,
                                    image.data[i],
                                )
                                .premultiply(),
                            );

                            i += 1;
                        }
                    }
                }
                cosmic_text::SwashContent::Color => {
                    let mut i = 0;

                    for _y in 0..image.placement.height {
                        for _x in 0..image.placement.width {
                            // TODO: Blend alpha
                            buffer[i >> 2] = bytemuck::cast(
                                tiny_skia::ColorU8::from_rgba(
                                    image.data[i + 2],
                                    image.data[i + 1],
                                    image.data[i],
                                    image.data[i + 3],
                                )
                                .premultiply(),
                            );

                            i += 4;
                        }
                    }
                }
                cosmic_text::SwashContent::SubpixelMask => {
                    // TODO
                }
            }

            let _ = entry.insert((buffer, image.placement));
        }

        let _ = self.recently_used.insert(key);

        self.entries
            .get(&key)
            .filter(|(buffer, _)| !buffer.is_empty())
            .map(|(buffer, placement)| {
                (bytemuck::cast_slice(buffer.as_slice()), *placement)
            })
    }

    pub fn trim(&mut self) {
        if self.trim_count > Self::TRIM_INTERVAL
            || self.recently_used.len() >= Self::CAPACITY_LIMIT
        {
            self.entries
                .retain(|key, _| self.recently_used.contains(key));

            self.recently_used.clear();

            self.entries.shrink_to(Self::CAPACITY_LIMIT);
            self.recently_used.shrink_to(Self::CAPACITY_LIMIT);

            self.trim_count = 0;
        } else {
            self.trim_count += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `blit` must give the very same pixels as `draw_pixmap`.
    #[test]
    fn blit_matches_draw_pixmap() {
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut random = move |limit: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            ((seed >> 32) as u32) % limit
        };

        for round in 0..3_000 {
            let mut base = tiny_skia::Pixmap::new(41, 29).unwrap();
            for pixel in base.pixels_mut() {
                let alpha = if round % 2 == 0 { 255 } else { random(256) };
                *pixel = tiny_skia::ColorU8::from_rgba(
                    random(256) as u8,
                    random(256) as u8,
                    random(256) as u8,
                    alpha as u8,
                )
                .premultiply();
            }

            let (width, height) = (1 + random(20), 1 + random(20));
            let glyph: Vec<u32> = (0..width * height)
                .map(|_| {
                    let alpha = [0, 255, random(256)][random(3) as usize];
                    bytemuck::cast(
                        tiny_skia::ColorU8::from_rgba(
                            random(256) as u8,
                            random(256) as u8,
                            random(256) as u8,
                            alpha as u8,
                        )
                        .premultiply(),
                    )
                })
                .collect();
            let glyph: &[u8] = bytemuck::cast_slice(&glyph);
            let x = random(70) as i32 - 25;
            let y = random(60) as i32 - 25;

            let mut mask = tiny_skia::Mask::new(41, 29).unwrap();
            crate::engine::adjust_clip_mask(
                &mut mask,
                Rectangle {
                    x: random(200) as f32 / 10.0,
                    y: random(150) as f32 / 10.0,
                    width: 1.0 + random(200) as f32 / 10.0,
                    height: 1.0 + random(150) as f32 / 10.0,
                },
            );
            let mask = (round % 3 != 0).then_some(&mask);

            let mut expected = base.clone();
            expected.as_mut().draw_pixmap(
                x,
                y,
                tiny_skia::PixmapRef::from_bytes(glyph, width, height).unwrap(),
                &tiny_skia::PixmapPaint::default(),
                tiny_skia::Transform::identity(),
                mask,
            );
            let drawn = blit(&mut base.as_mut(), mask, x, y, glyph, width);
            assert_eq!(drawn, x >= 0 && y >= 0);

            if !drawn {
                continue;
            }

            for (at, (got, want)) in
                base.pixels().iter().zip(expected.pixels()).enumerate()
            {
                assert_eq!(
                    got, want,
                    "round {round}, pixel {},{}, glyph {width}x{height} at {x},{y}",
                    at % 41,
                    at / 41
                );
            }
        }
    }
}
