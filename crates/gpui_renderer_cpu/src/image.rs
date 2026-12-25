use crate::DamageRegion;
use gpui::{Bounds, Corners, PolychromeSprite};

use crate::{
    Canvas,
    atlas::{Thumbnail, Tiles},
    blend::{self, FULL, four_or_fewer, upper_half, widen},
    corner::StraightEdges,
    paint::Paint,
    renderer::covered,
    sample::{Position, Scaler, Texel, Tile},
    shape::{Shape, Shapes},
};

pub(crate) fn draw(
    sprite: &PolychromeSprite,
    tiles: Tiles<'_>,
    shapes: &mut Shapes,
    canvas: &mut Canvas<'_>,
    region: DamageRegion,
) {
    let area = covered(&sprite.bounds, &sprite.content_mask, region);
    let opacity = sprite.opacity.clamp(0.0, 1.0);
    if area.is_empty() || opacity == 0.0 {
        return;
    }
    let Some((tile, is_opaque)) = tiles.polychrome(&sprite.tile) else {
        return;
    };
    let thumbnail = tiles.thumbnail(sprite, tile, area);
    let mut paint = ImagePaint::new(sprite, tile, thumbnail, opacity, is_opaque, area);
    if has_sharp_edges(sprite) {
        for (y, row) in canvas.rows(area) {
            paint.fill(row, area.left, y);
        }
    } else {
        shape(sprite, shapes).fill(&mut paint, canvas, area);
    }
}

/// Whether the image covers each of its pixels completely. The shaders only do that for images in
/// color without round corners.
fn has_sharp_edges(sprite: &PolychromeSprite) -> bool {
    sprite.corner_radii == Corners::default() && !sprite.grayscale.as_bool()
}

fn shape(sprite: &PolychromeSprite, shapes: &mut Shapes) -> Shape {
    shapes.get(
        &sprite.bounds,
        &sprite.corner_radii,
        crate::corner::curve!(sprite),
        StraightEdges::Soft,
        None,
    )
}

/// Whether the rows between the round corners of the image can have this many pixels.
pub(crate) fn is_large(sprite: &PolychromeSprite, pixels: i64) -> bool {
    let [width, height] = [sprite.bounds.size.width, sprite.bounds.size.height];
    let radii = &sprite.corner_radii;
    let above = radii.top_left.max(radii.top_right);
    let below = radii.bottom_left.max(radii.bottom_right);
    width.as_f32() * (height - above - below).as_f32() >= pixels as f32
}

/// The part of `region` where nothing behind the image shows. It ends at the first and last row
/// of round corners, and is empty if a soft edge is in it.
pub(crate) fn opaque_part(
    sprite: &PolychromeSprite,
    tiles: Tiles<'_>,
    shapes: &mut Shapes,
    region: DamageRegion,
) -> Option<DamageRegion> {
    let (_, is_opaque) = tiles.polychrome(&sprite.tile)?;
    if !is_opaque || sprite.opacity < 1.0 {
        return None;
    }
    let area = covered(&sprite.bounds, &sprite.content_mask, region);
    if area.is_empty() || has_sharp_edges(sprite) {
        return Some(area);
    }
    let rows = shape(sprite, shapes).plain_rows(&area);
    Some(DamageRegion {
        top: rows.start,
        bottom: rows.end,
        ..area
    })
}

struct ImagePaint<'a> {
    tile: Tile<'a, u32>,
    /// A copy at the size of the image, which is drawn instead of the tile.
    thumbnail: Option<Thumbnail<'a>>,
    opacity: f32,
    is_grayscale: bool,
    is_premultiplied: bool,
    tile_is_opaque: bool,
    area: DamageRegion,
    placement: Placement,
    /// The filtered pixels of a row, for the columns of `area`.
    row: Vec<u32>,
    row_number: Option<i32>,
}

/// Where the image is drawn.
enum Placement {
    /// Every pixel shows the texel that is this far to the left and up.
    Aligned { left: i32, top: i32 },
    /// Columns align 1:1 with texels, only rows are filtered vertically.
    ScaledY { left: i32, top: f32, height: f32 },
    Scaled {
        scaler: Scaler<u32>,
        top: f32,
        height: f32,
    },
}

/// Where the whole tile of a sprite would be drawn, which may only show a part of it.
pub(crate) fn whole_tile(sprite: &PolychromeSprite, tile: &Tile<'_, u32>) -> Bounds<f32> {
    let [left, top, right, bottom] =
        (sprite.tile.padding.to_le_bytes()).map(|inset| f32::from(inset) / 128.0);
    let mut origin = sprite.bounds.origin.map(|position| position.as_f32());
    let mut size = sprite.bounds.size.map(|length| length.as_f32());
    size.width *= tile.width as f32 / (tile.width as f32 - left - right);
    size.height *= tile.height as f32 / (tile.height as f32 - top - bottom);
    origin.x -= left * size.width / tile.width as f32;
    origin.y -= top * size.height / tile.height as f32;
    Bounds { origin, size }
}

impl<'a> ImagePaint<'a> {
    fn new(
        sprite: &PolychromeSprite,
        tile: Tile<'a, u32>,
        thumbnail: Option<Thumbnail<'a>>,
        opacity: f32,
        is_opaque: bool,
        area: DamageRegion,
    ) -> Self {
        let Bounds { origin, size } = whole_tile(sprite, &tile);
        let x_aligned = origin.x.fract() == 0.0 && size.width == tile.width as f32;
        let y_aligned = origin.y.fract() == 0.0 && size.height == tile.height as f32;
        let placement = if let Some(thumbnail) = &thumbnail {
            Placement::Aligned {
                left: thumbnail.left,
                top: thumbnail.top,
            }
        } else if x_aligned && y_aligned {
            Placement::Aligned {
                left: origin.x as i32,
                top: origin.y as i32,
            }
        } else if x_aligned
            && area.left >= origin.x as i32
            && area.right <= origin.x as i32 + tile.width as i32
        {
            Placement::ScaledY {
                left: origin.x as i32,
                top: origin.y,
                height: size.height,
            }
        } else {
            Placement::Scaled {
                scaler: Scaler::new(
                    Position::along(area.left..area.right, origin.x, size.width, tile.width),
                    tile.width,
                ),
                top: origin.y,
                height: size.height,
            }
        };
        Self {
            tile,
            thumbnail,
            opacity,
            is_grayscale: sprite.grayscale.as_bool(),
            is_premultiplied: sprite.pad != 0,
            tile_is_opaque: is_opaque,
            area,
            placement,
            row: Vec::new(),
            row_number: None,
        }
    }

    /// A row of what [`Placement::Aligned`] places.
    #[inline]
    fn aligned_row<'t>(
        tile: &'t Tile<'_, u32>,
        thumbnail: &'t mut Option<Thumbnail<'_>>,
        y: i32,
    ) -> &'t [u32] {
        match thumbnail {
            Some(thumbnail) => thumbnail.row(y as usize),
            None => tile.row(y as usize),
        }
    }

    /// The pixels of row `y` from column `x` on, before opacity.
    fn pixels(&mut self, x: i32, y: i32) -> &[u32] {
        if let Placement::Aligned { left, top } = self.placement
            && !self.is_grayscale
        {
            let row = Self::aligned_row(&self.tile, &mut self.thumbnail, y - top);
            return &row[(x - left) as usize..];
        }
        if let Placement::ScaledY { left, top, height } = self.placement
            && !self.is_grayscale
        {
            let pos = Position::new((y as f32 + 0.5 - top) / height, self.tile.height);
            if pos.weight == 0 || pos.first == pos.second {
                return &self.tile.row(pos.first as usize)[(x - left) as usize..];
            }
        }
        if self.row_number != Some(y) {
            self.row_number = Some(y);
            match self.placement {
                Placement::Aligned { left, top } => {
                    let columns =
                        (self.area.left - left) as usize..(self.area.right - left) as usize;
                    let row = Self::aligned_row(&self.tile, &mut self.thumbnail, y - top);
                    self.row.clear();
                    self.row.extend_from_slice(&row[columns]);
                }
                Placement::ScaledY { left, top, height } => {
                    let pos = Position::new((y as f32 + 0.5 - top) / height, self.tile.height);
                    let columns =
                        (self.area.left - left) as usize..(self.area.right - left) as usize;
                    self.row.resize(columns.len(), 0);
                    let above = &self.tile.row(pos.first as usize)[columns.clone()];
                    let below = &self.tile.row(pos.second as usize)[columns];
                    u32::mix_rows(&mut self.row, above, below, pos.weight);
                }
                Placement::Scaled {
                    ref mut scaler,
                    top,
                    height,
                } => {
                    let y = Position::new((y as f32 + 0.5 - top) / height, self.tile.height);
                    let columns = self.area.right - self.area.left;
                    self.row.resize(columns as usize, 0);
                    scaler.sample_row(&self.tile, y, &mut self.row);
                }
            }
            if self.is_grayscale {
                gray_in_place(&mut self.row);
            }
        }
        &self.row[(x - self.area.left) as usize..]
    }
}

impl Paint for ImagePaint<'_> {
    fn fill(&mut self, row: &mut [u32], x: i32, y: i32) {
        if self.tile_is_opaque
            && self.opacity >= 1.0
            && x == self.area.left
            && row.len() == (self.area.right - self.area.left) as usize
        {
            match &mut self.placement {
                Placement::Aligned { left, top } => {
                    let src = Self::aligned_row(&self.tile, &mut self.thumbnail, y - *top);
                    let src = &src[(x - *left) as usize..];
                    if self.is_grayscale {
                        gray_copy(row, &src[..row.len()]);
                    } else {
                        row.copy_from_slice(&src[..row.len()]);
                    }
                    return;
                }
                Placement::ScaledY { left, top, height } => {
                    let pos = Position::new((y as f32 + 0.5 - *top) / *height, self.tile.height);
                    let start = (x - *left) as usize;
                    let end = start + row.len();
                    if pos.weight == 0 || pos.first == pos.second {
                        let src = &self.tile.row(pos.first as usize)[start..end];
                        if self.is_grayscale {
                            gray_copy(row, src);
                        } else {
                            row.copy_from_slice(src);
                        }
                    } else {
                        let above = &self.tile.row(pos.first as usize)[start..end];
                        let below = &self.tile.row(pos.second as usize)[start..end];
                        u32::mix_rows(row, above, below, pos.weight);
                        if self.is_grayscale {
                            gray_in_place(row);
                        }
                    }
                    return;
                }
                Placement::Scaled {
                    scaler,
                    top,
                    height,
                } => {
                    let pos = Position::new((y as f32 + 0.5 - *top) / *height, self.tile.height);
                    scaler.sample_row(&self.tile, pos, row);
                    if self.is_grayscale {
                        gray_in_place(row);
                    }
                    return;
                }
            }
        }
        let (opacity, is_opaque, is_premultiplied) =
            (self.opacity, self.tile_is_opaque, self.is_premultiplied);
        if self.is_grayscale
            && !is_opaque
            && let Placement::Aligned { left, top } = self.placement
        {
            let src = Self::aligned_row(&self.tile, &mut self.thumbnail, y - top);
            let src = &src[(x - left) as usize..][..row.len()];
            let weight = blend::weight(opacity);
            let mut scratch = [0u32; 256];
            for (dst_chunk, src_chunk) in row.chunks_mut(256).zip(src.chunks(256)) {
                let gray = &mut scratch[..src_chunk.len()];
                gray_copy(gray, src_chunk);
                blend_pixels(dst_chunk, gray, weight, is_premultiplied);
            }
            return;
        }
        let pixels = &self.pixels(x, y)[..row.len()];
        if is_opaque && opacity >= 1.0 {
            row.copy_from_slice(pixels);
        } else if is_opaque {
            fade_opaque(row, pixels, blend::weight(opacity), is_premultiplied);
        } else {
            blend_pixels(row, pixels, blend::weight(opacity), is_premultiplied);
        }
    }

    fn cover(&mut self, pixels: &mut [u32; 4], x: i32, y: i32, coverage: &[f32; 4]) {
        let opacity = coverage.map(|coverage| blend::weight(coverage * self.opacity));
        let is_premultiplied = self.is_premultiplied;
        let source = four_or_fewer(self.pixels(x, y));
        blend_covered(pixels, &source, &opacity, is_premultiplied);
    }

    fn fill_uniform(&mut self, row: &mut [u32], x: i32, y: i32, coverage: f32) {
        let weight = blend::weight(coverage * self.opacity);
        let is_premultiplied = self.is_premultiplied;
        let pixels = &self.pixels(x, y)[..row.len()];
        blend_pixels(row, pixels, weight, is_premultiplied);
    }
}

/// Replaces a color by its luminance.
#[inline(always)]
fn gray(pixel: u32) -> u32 {
    const OFFSET: u32 = 1 << 23;
    let b = (pixel & 0xff) as f32;
    let g = ((pixel >> 8) & 0xff) as f32;
    let r = ((pixel >> 16) & 0xff) as f32;
    // Exact floor(luma + 0.5) without float-to-u8 saturation checks: round to
    // nearest even via 2^23, then subtract 1 if rounding moved upward.
    let sum = (0.0722 * b + 0.7152 * g + 0.2126 * r) + 0.5;
    let biased = sum + OFFSET as f32;
    let rounded = biased.to_bits() % OFFSET;
    let luma = rounded - u32::from((biased - OFFSET as f32) > sum);
    (pixel & 0xff00_0000) | (luma * 0x0001_0101)
}

#[inline(never)]
fn gray_copy(dst: &mut [u32], src: &[u32]) {
    for (out, &input) in dst.iter_mut().zip(src) {
        *out = gray(input);
    }
}

#[inline(never)]
fn gray_in_place(pixels: &mut [u32]) {
    for pixel in pixels {
        *pixel = gray(*pixel);
    }
}

fn fade_opaque(row: &mut [u32], pixels: &[u32], opacity: u16, premultiplied: bool) {
    let alpha = upper_half(widen(255), opacity);
    let source = if premultiplied { opacity } else { alpha };
    let blend = |below: &mut [u32; 4], above: &[u32; 4]| {
        let colors = above.map(u32::to_le_bytes);
        let mut bytes = below.map(u32::to_le_bytes);
        for (byte, color) in bytes
            .as_flattened_mut()
            .iter_mut()
            .zip(colors.as_flattened())
        {
            *byte = blend::add(
                upper_half(widen(*color), source),
                upper_half(widen(*byte), FULL - alpha),
            );
        }
        *below = bytes.map(u32::from_le_bytes);
    };
    blend_blocks(row, pixels, blend);
}

fn blend_blocks(row: &mut [u32], pixels: &[u32], blend: impl Fn(&mut [u32; 4], &[u32; 4])) {
    let (blocks, rest) = row.as_chunks_mut();
    let (pixel_blocks, rest_pixels) = pixels.as_chunks();
    for (below, pixels) in blocks.iter_mut().zip(pixel_blocks) {
        blend(below, pixels);
    }
    if !rest.is_empty() {
        let mut below = four_or_fewer(rest);
        blend(&mut below, &four_or_fewer(rest_pixels));
        rest.copy_from_slice(&below[..rest.len()]);
    }
}

/// Blends pixels over a row, fading them by the weight `opacity`.
fn blend_pixels(row: &mut [u32], pixels: &[u32], opacity: u16, is_premultiplied: bool) {
    let (blocks, rest) = row.as_chunks_mut::<4>();
    let (pixel_blocks, rest_pixels) = pixels.as_chunks::<4>();
    if is_premultiplied {
        blend_premultiplied_row(blocks, pixel_blocks, opacity);
    } else {
        blend_straight_row(blocks, pixel_blocks, opacity);
    }
    if !rest.is_empty() {
        let mut below = [four_or_fewer(rest)];
        let src = [four_or_fewer(rest_pixels)];
        if is_premultiplied {
            blend_premultiplied_row(&mut below, &src, opacity);
        } else {
            blend_straight_row(&mut below, &src, opacity);
        }
        rest.copy_from_slice(&below[0][..rest.len()]);
    }
}

const ALPHA: u32 = 0xff00_0000;

fn blend_straight_row(blocks: &mut [[u32; 4]], pixel_blocks: &[[u32; 4]], opacity: u16) {
    let len = blocks.len().min(pixel_blocks.len());
    let blocks = &mut blocks[..len];
    let pixel_blocks = &pixel_blocks[..len];
    let mut i = 0;
    while i < len {
        let [a, b, c, d] = pixel_blocks[i];
        if (a | b | c | d) & ALPHA == 0 {
            i += 1;
            continue;
        }
        if a & b & c & d >= ALPHA && opacity == FULL {
            blocks[i] = pixel_blocks[i];
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < len {
            let [a, b, c, d] = pixel_blocks[i];
            if (a | b | c | d) & ALPHA == 0 || (a & b & c & d >= ALPHA && opacity == FULL) {
                break;
            }
            i += 1;
        }
        blend_straight_span(&mut blocks[start..i], &pixel_blocks[start..i], opacity);
    }
}

fn blend_premultiplied_row(blocks: &mut [[u32; 4]], pixel_blocks: &[[u32; 4]], opacity: u16) {
    let len = blocks.len().min(pixel_blocks.len());
    let blocks = &mut blocks[..len];
    let pixel_blocks = &pixel_blocks[..len];
    let mut i = 0;
    while i < len {
        let [a, b, c, d] = pixel_blocks[i];
        // A premultiplied pixel without alpha can still hold light.
        if (a | b | c | d) == 0 {
            i += 1;
            continue;
        }
        if a & b & c & d >= ALPHA && opacity == FULL {
            blocks[i] = pixel_blocks[i];
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < len {
            let [a, b, c, d] = pixel_blocks[i];
            if (a | b | c | d) == 0 || (a & b & c & d >= ALPHA && opacity == FULL) {
                break;
            }
            i += 1;
        }
        blend_premultiplied_span(&mut blocks[start..i], &pixel_blocks[start..i], opacity);
    }
}

#[inline(never)]
fn blend_straight_span(below: &mut [[u32; 4]], pixels: &[[u32; 4]], opacity: u16) {
    if opacity == FULL {
        blend_straight_blocks(below, pixels, |alpha| u16::from(alpha) << 8);
    } else {
        blend_straight_blocks(below, pixels, |alpha| upper_half(widen(alpha), opacity));
    }
}

#[inline(always)]
fn blend_straight_blocks(below: &mut [[u32; 4]], pixels: &[[u32; 4]], weight: impl Fn(u8) -> u16) {
    for (below, pixels) in below.iter_mut().zip(pixels) {
        let weights = pixels.map(|pixel| [weight((pixel >> 24) as u8); 4]);
        let colors = pixels.map(|pixel| (pixel | ALPHA).to_le_bytes());
        let mut bytes = below.map(u32::to_le_bytes);
        for ((byte, color), weight) in bytes
            .as_flattened_mut()
            .iter_mut()
            .zip(colors.as_flattened())
            .zip(weights.as_flattened())
        {
            *byte = blend::mix(widen(*color), *weight, *byte);
        }
        *below = bytes.map(u32::from_le_bytes);
    }
}

#[inline(never)]
fn blend_premultiplied_span(below: &mut [[u32; 4]], pixels: &[[u32; 4]], opacity: u16) {
    if opacity == FULL {
        for (below, pixels) in below.iter_mut().zip(pixels) {
            let source = pixels.map(u32::to_le_bytes);
            let mut bytes = below.map(u32::to_le_bytes);
            let keep = source.map(|pixel| [u16::from(255 - pixel[3]); 4]);
            for ((byte, color), keep) in bytes
                .as_flattened_mut()
                .iter_mut()
                .zip(source.as_flattened())
                .zip(keep.as_flattened())
            {
                let old = u16::from(*byte);
                let product = old * keep;
                *byte = blend::add(u16::from(*color) << 8, product + ((product + old) >> 8));
            }
            *below = bytes.map(u32::from_le_bytes);
        }
        return;
    }
    for (below, pixels) in below.iter_mut().zip(pixels) {
        let mut keeps = [0u16; 16];
        let mut colors = [[0u8; 4]; 4];
        for p in 0..4 {
            let pixel = pixels[p];
            let keep = FULL - upper_half(widen((pixel >> 24) as u8), opacity);
            keeps[p * 4] = keep;
            keeps[p * 4 + 1] = keep;
            keeps[p * 4 + 2] = keep;
            keeps[p * 4 + 3] = keep;
            colors[p] = pixel.to_le_bytes();
        }
        let mut bytes = below.map(u32::to_le_bytes);
        let dst = bytes.as_flattened_mut();
        let src = colors.as_flattened();
        for i in 0..16 {
            dst[i] = blend::add(
                upper_half(widen(src[i]), opacity),
                upper_half(widen(dst[i]), keeps[i]),
            );
        }
        *below = bytes.map(u32::from_le_bytes);
    }
}

/// Blends four pixels, each with an opacity of its own.
#[inline(never)]
fn blend_covered(
    below: &mut [u32; 4],
    pixels: &[u32; 4],
    opacity: &[u16; 4],
    is_premultiplied: bool,
) {
    for ((below, pixel), opacity) in below.iter_mut().zip(pixels).zip(opacity) {
        let alpha = (pixel >> 24) as u8;
        let weight = upper_half(widen(alpha), *opacity);
        let colors = if is_premultiplied {
            pixel
                .to_le_bytes()
                .map(|color| upper_half(widen(color), *opacity))
        } else {
            let opaque = pixel | 0xff00_0000;
            opaque
                .to_le_bytes()
                .map(|color| upper_half(widen(color), weight))
        };
        let mut bytes = below.to_le_bytes();
        for (byte, color) in bytes.iter_mut().zip(colors) {
            *byte = blend::add(color, upper_half(widen(*byte), FULL - weight));
        }
        *below = u32::from_le_bytes(bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CpuRenderer;
    use gpui::{
        AtlasKey, Bounds, ContentMask, Corners, DevicePixels, ImageId, PlatformAtlas,
        PolychromeSprite, Primitive, RenderImageParams, ScaledPixels, Scene, point, size,
    };
    use std::borrow::Cow;

    fn reference_gray(pixel: u32) -> u32 {
        let [b, g, r, alpha] = pixel.to_le_bytes();
        let gray = 0.0722 * f32::from(b) + 0.7152 * f32::from(g) + 0.2126 * f32::from(r);
        let gray = (gray + 0.5) as u8;
        u32::from_le_bytes([gray, gray, gray, alpha])
    }

    fn reference_blend_pixel(below: u32, pixel: u32, opacity: u16, is_premultiplied: bool) -> u32 {
        if is_premultiplied {
            if pixel == 0 {
                return below;
            }
            let alpha = (pixel >> 24) as u8;
            if alpha == 255 && opacity == FULL {
                return pixel;
            }
            let keep = FULL - upper_half(widen(alpha), opacity);
            let color = pixel.to_le_bytes();
            let mut bytes = below.to_le_bytes();
            for (byte, c) in bytes.iter_mut().zip(color) {
                *byte = blend::add(
                    upper_half(widen(c), opacity),
                    upper_half(widen(*byte), keep),
                );
            }
            u32::from_le_bytes(bytes)
        } else {
            let alpha = (pixel >> 24) as u8;
            if alpha == 0 {
                return below;
            }
            if alpha == 255 && opacity == FULL {
                return pixel;
            }
            let weight = upper_half(widen(alpha), opacity);
            let color = (pixel | ALPHA).to_le_bytes();
            let mut bytes = below.to_le_bytes();
            for (byte, c) in bytes.iter_mut().zip(color) {
                *byte = blend::mix(widen(c), weight, *byte);
            }
            u32::from_le_bytes(bytes)
        }
    }

    fn next_u32(seed: &mut u64) -> u32 {
        *seed = seed.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(1);
        (*seed >> 32) as u32
    }

    #[test]
    fn a_part_of_a_tile_tells_where_all_of_it_is() {
        let tile = Tile {
            texels: &[0; 50],
            stride: 10,
            width: 10,
            height: 5,
            is_padded: false,
        };
        let bounds = Bounds {
            origin: point(ScaledPixels(-7.0), ScaledPixels(20.5)),
            size: size(ScaledPixels(32.0), ScaledPixels(2.0)),
        };
        let sprite = PolychromeSprite {
            order: 0,
            #[cfg(gpui_corner_curve)]
            corner_curve: Default::default(),
            pad: 0,
            tile: gpui::AtlasTile {
                texture_id: gpui::AtlasTextureId {
                    index: 0,
                    kind: gpui::AtlasTextureKind::Polychrome,
                },
                tile_id: gpui::TileId(0),
                // Half a texel at the left, one and a half at the right, a quarter at the top and
                // three quarters at the bottom are not shown.
                padding: u32::from_le_bytes([64, 32, 192, 96]),
                bounds: Bounds {
                    origin: Default::default(),
                    size: size(DevicePixels(10), DevicePixels(5)),
                },
            },
            grayscale: false.into(),
            opacity: 1.0,
            bounds,
            content_mask: ContentMask { bounds },
            corner_radii: Default::default(),
        };
        // A texel is 4 pixels wide and half a pixel high.
        let whole = Bounds {
            origin: point(-7.0 - 2.0, 20.5 - 0.125),
            size: size(40.0, 2.5),
        };
        assert_eq!(whole_tile(&sprite, &tile), whole);
    }

    #[test]
    fn gray_matches_reference_formula() {
        let mut samples = vec![
            u32::from_le_bytes([0, 0, 0, 0]),
            u32::from_le_bytes([255, 255, 255, 255]),
            u32::from_le_bytes([255, 0, 0, 128]),
            u32::from_le_bytes([0, 255, 0, 64]),
            u32::from_le_bytes([0, 0, 255, 192]),
            // Exact .5 boundary where round-to-even differs from floor(luma + 0.5).
            u32::from_le_bytes([44, 41, 0, 200]),
            // Just below .5 where rounding moves upward.
            u32::from_le_bytes([47, 44, 3, 17]),
        ];
        let mut seed = 0x1234_5678_9abc_def0_u64;
        for _ in 0..4096 {
            samples.push(next_u32(&mut seed));
        }
        let expected: Vec<u32> = samples.iter().copied().map(reference_gray).collect();
        let mut copied = vec![0u32; samples.len()];
        gray_copy(&mut copied, &samples);
        assert_eq!(copied, expected);

        let mut in_place = samples;
        gray_in_place(&mut in_place);
        assert_eq!(in_place, expected);
    }

    #[test]
    fn full_opacity_keeps_the_same_background_for_every_alpha() {
        let background =
            std::array::from_fn::<_, 256, _>(|byte| u32::from_le_bytes([byte as u8; 4]));
        for alpha in 0..=255 {
            let pixel = u32::from_le_bytes([0, alpha / 2, 255, alpha]);
            let mut actual = background;
            blend_pixels(&mut actual, &[pixel; 256], FULL, true);
            assert_eq!(
                actual,
                background.map(|below| reference_blend_pixel(below, pixel, FULL, true)),
                "alpha {alpha}"
            );
        }
    }

    #[test]
    fn straight_and_premultiplied_blends_match_reference_across_runs() {
        let mut seed = 0x0bad_f00d_cafe_babe_u64;
        let mut src = Vec::new();
        // Transparent, zero-alpha light, opaque, uniform translucent, and varying runs.
        for _ in 0..8 {
            src.push(0x0000_0000);
        }
        for i in 0..8u32 {
            src.push(i * 0x0010_0401);
        }
        for i in 0..12u32 {
            src.push(0xff00_0000 | (i.wrapping_mul(0x0005_090d) & 0x00ff_ffff));
        }
        for i in 0..12u32 {
            src.push(0xb400_0000 | (i.wrapping_mul(0x0007_0b03) & 0x00ff_ffff));
        }
        for _ in 0..16 {
            src.push(next_u32(&mut seed));
        }
        // Mixed block containing zero-alpha light alongside opaque and translucent pixels.
        src.push(0x0011_2233);
        src.push(0xff44_5566);
        src.push(0x8077_8899);
        src.push(0x0000_0000);
        // Trailing partial pixels.
        src.push(0x7f12_3456);
        src.push(0xffaa_bbcc);
        src.push(0x0022_0044);

        let base: Vec<u32> = (0..src.len()).map(|_| next_u32(&mut seed)).collect();

        for is_premultiplied in [false, true] {
            for opacity in [0, 1, 128, 32768, 50000, FULL - 1, FULL] {
                for len in [0, 1, 2, 3, 4, 5, 19, src.len()] {
                    let mut actual = base[..len].to_vec();
                    blend_pixels(&mut actual, &src[..len], opacity, is_premultiplied);
                    let expected: Vec<u32> = base[..len]
                        .iter()
                        .zip(&src[..len])
                        .map(|(&b, &p)| reference_blend_pixel(b, p, opacity, is_premultiplied))
                        .collect();
                    assert_eq!(
                        actual, expected,
                        "mismatch for premul={is_premultiplied} opacity={opacity} len={len}"
                    );
                }
            }
        }
    }

    #[test]
    fn grayscale_fill_matches_reference_for_all_placements() {
        let (tile_w, tile_h) = (300i32, 8i32);
        let mut raw = Vec::with_capacity((tile_w * tile_h * 4) as usize);
        let mut texels = Vec::with_capacity((tile_w * tile_h) as usize);
        let mut seed = 0xdead_beef_1337_c0de_u64;
        for _ in 0..tile_w * tile_h {
            let p = next_u32(&mut seed) | ALPHA;
            texels.push(p);
            raw.extend_from_slice(&p.to_le_bytes());
        }
        let renderer = CpuRenderer::default();
        let tile = renderer
            .sprite_atlas()
            .get_or_insert_with(
                AtlasKey::Image(RenderImageParams {
                    image_id: ImageId(77),
                    frame_index: 0,
                }),
                &mut || {
                    Ok(Some((
                        size(DevicePixels(tile_w), DevicePixels(tile_h)),
                        Cow::Owned(raw.clone()),
                    )))
                },
            )
            .unwrap()
            .unwrap();

        let area = DamageRegion {
            left: 0,
            top: 0,
            right: tile_w,
            bottom: tile_h,
        };
        let make_sprite = |origin: [f32; 2], extent: [f32; 2], opacity: f32| PolychromeSprite {
            order: 0,
            #[cfg(gpui_corner_curve)]
            corner_curve: crate::corner::CornerCurve::Circular,
            pad: 0,
            tile,
            grayscale: true.into(),
            opacity,
            bounds: Bounds::new(
                point(ScaledPixels(origin[0]), ScaledPixels(origin[1])),
                size(ScaledPixels(extent[0]), ScaledPixels(extent[1])),
            ),
            content_mask: ContentMask {
                bounds: Bounds::new(
                    point(ScaledPixels(0.0), ScaledPixels(0.0)),
                    size(ScaledPixels(tile_w as f32), ScaledPixels(tile_h as f32)),
                ),
            },
            corner_radii: Corners::default(),
        };

        let src_tile = Tile {
            texels: &texels,
            width: tile_w as usize,
            height: tile_h as usize,
            stride: tile_w as usize,
            is_padded: false,
        };

        // Aligned opaque grayscale.
        let aligned_opaque = make_sprite([0.0, 0.0], [tile_w as f32, tile_h as f32], 1.0);
        let mut paint = ImagePaint::new(&aligned_opaque, src_tile, None, 1.0, true, area);
        let mut row = vec![0u32; tile_w as usize];
        paint.fill(&mut row, 0, 2);
        let expected: Vec<u32> = src_tile
            .row(2)
            .iter()
            .copied()
            .map(reference_gray)
            .collect();
        assert_eq!(row, expected);

        // Aligned translucent grayscale wider than 256 px (exercises chunking + tail).
        let aligned_trans = make_sprite([0.0, 0.0], [tile_w as f32, tile_h as f32], 0.5);
        let mut paint = ImagePaint::new(&aligned_trans, src_tile, None, 0.5, false, area);
        let mut row = vec![0xff10_2030u32; tile_w as usize];
        paint.fill(&mut row, 0, 3);
        let weight = blend::weight(0.5);
        let expected: Vec<u32> = src_tile
            .row(3)
            .iter()
            .map(|&p| reference_blend_pixel(0xff10_2030, reference_gray(p), weight, false))
            .collect();
        assert_eq!(row, expected);

        // ScaledY opaque grayscale: exact row and interpolated row.
        let scaled_y = make_sprite([0.0, 0.0], [tile_w as f32, 16.0], 1.0);
        let scaled_y_area = DamageRegion { bottom: 16, ..area };
        let mut paint = ImagePaint::new(&scaled_y, src_tile, None, 1.0, true, scaled_y_area);
        for y in [0, 1, 2, 7] {
            let mut fast = vec![0u32; tile_w as usize];
            paint.fill(&mut fast, 0, y);
            let mut ref_paint =
                ImagePaint::new(&scaled_y, src_tile, None, 1.0, true, scaled_y_area);
            let expected = ref_paint.pixels(0, y)[..tile_w as usize].to_vec();
            assert_eq!(fast, expected, "ScaledY row {y}");
        }

        // ScaledY exact-row branch (weight == 0 / first == second).
        let exact_y = make_sprite([0.0, 0.0], [tile_w as f32, 100.0], 1.0);
        let exact_y_area = DamageRegion {
            bottom: 100,
            ..area
        };
        let mut paint = ImagePaint::new(&exact_y, src_tile, None, 1.0, true, exact_y_area);
        let mut fast = vec![0u32; tile_w as usize];
        paint.fill(&mut fast, 0, 0);
        let mut ref_paint = ImagePaint::new(&exact_y, src_tile, None, 1.0, true, exact_y_area);
        assert_eq!(fast, ref_paint.pixels(0, 0)[..tile_w as usize]);

        // Scaled opaque grayscale.
        let scaled_area = DamageRegion {
            left: 0,
            top: 0,
            right: 120,
            bottom: 6,
        };
        let scaled = make_sprite([0.0, 0.0], [120.0, 6.0], 1.0);
        let mut paint = ImagePaint::new(&scaled, src_tile, None, 1.0, true, scaled_area);
        let mut fast = vec![0u32; 120];
        paint.fill(&mut fast, 0, 2);
        let mut ref_paint = ImagePaint::new(&scaled, src_tile, None, 1.0, true, scaled_area);
        assert_eq!(fast, ref_paint.pixels(0, 2)[..120]);

        // End-to-end CpuRenderer::draw check.
        let mut scene = Scene::default();
        scene.insert_primitive(Primitive::from(aligned_opaque));
        scene.finish();
        let mut pixels = vec![0u32; (tile_w * tile_h) as usize];
        let mut r = CpuRenderer::default();
        r.draw(
            &scene,
            Canvas::new(&mut pixels, tile_w as usize, tile_h as usize),
            1,
        );
        assert_eq!(pixels.len(), (tile_w * tile_h) as usize);
    }

    #[test]
    fn fading_an_opaque_tile_matches_blending_every_texel() {
        let pixels = [
            0xff00ff80, 0xff7f00ff, 0xffffffff, 0xff000000, 0xff43da25, 0xffab2e98, 0xff00dafe,
        ];
        for opacity in 0..=FULL {
            let length = 4 + usize::from(opacity % 4);
            for premultiplied in [false, true] {
                let mut expected = [0x9481d93c; 7];
                let mut actual = expected;
                blend_pixels(
                    &mut expected[..length],
                    &pixels[..length],
                    opacity,
                    premultiplied,
                );
                fade_opaque(
                    &mut actual[..length],
                    &pixels[..length],
                    opacity,
                    premultiplied,
                );
                assert_eq!(
                    actual, expected,
                    "opacity {opacity}, premultiplied {premultiplied}"
                );
            }
        }
    }

    #[test]
    fn full_opacity_straight_alpha_weight_is_bit_exact() {
        for alpha in 0..=u8::MAX {
            assert_eq!(
                u16::from(alpha) << 8,
                upper_half(widen(alpha), FULL),
                "alpha {alpha}"
            );
        }
    }

    #[test]
    fn blend_straight_span_matches_reference_across_mixed_spans() {
        let mut seed = 0x1234_5678_9abc_def0u64;
        for opacity in [0, 1, 128, 0x7f80, FULL - 1, FULL] {
            for len in [1, 3, 4, 5, 15, 16, 17, 63, 64, 67] {
                let mut below: Vec<u32> = (0..len).map(|_| next_u32(&mut seed)).collect();
                let mut pixels: Vec<u32> = (0..len)
                    .map(|i| match i % 7 {
                        0 => next_u32(&mut seed) & 0x00ff_ffff,
                        1 => next_u32(&mut seed) | ALPHA,
                        _ => next_u32(&mut seed),
                    })
                    .collect();
                // Insert explicit transparent and opaque 4-pixel blocks to exercise span splitting.
                if len >= 16 {
                    pixels[4..8].fill(0x0012_3456);
                    pixels[8..12].fill(0xff65_4321);
                }
                let expected: Vec<u32> = below
                    .iter()
                    .zip(&pixels)
                    .map(|(&b, &p)| reference_blend_pixel(b, p, opacity, false))
                    .collect();
                blend_pixels(&mut below, &pixels, opacity, false);
                assert_eq!(below, expected, "opacity {opacity}, len {len}");
            }
        }
    }
}
