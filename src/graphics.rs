use image::GenericImageView;

// MIDP Graphics anchor constants
pub const HCENTER: i32 = 1;
pub const VCENTER: i32 = 2;
pub const LEFT: i32 = 4;
pub const RIGHT: i32 = 8;
pub const TOP: i32 = 16;
pub const BOTTOM: i32 = 32;
pub const BASELINE: i32 = 64;

// MIDP Sprite transform constants
pub const TRANS_NONE: i32 = 0;
pub const TRANS_MIRROR_ROT180: i32 = 1;
pub const TRANS_MIRROR: i32 = 2;
pub const TRANS_ROT180: i32 = 3;
pub const TRANS_MIRROR_ROT270: i32 = 4;
pub const TRANS_ROT90: i32 = 5;
pub const TRANS_ROT270: i32 = 6;
pub const TRANS_MIRROR_ROT90: i32 = 7;

// MIDP Font constants
pub const STYLE_PLAIN: i32 = 0;
pub const STYLE_BOLD: i32 = 1;
pub const STYLE_ITALIC: i32 = 2;
pub const STYLE_UNDERLINED: i32 = 4;

pub const SIZE_SMALL: i32 = 8;
pub const SIZE_MEDIUM: i32 = 0;
pub const SIZE_LARGE: i32 = 16;

pub const FACE_SYSTEM: i32 = 0;
pub const FACE_MONOSPACE: i32 = 32;
pub const FACE_PROPORTIONAL: i32 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontSpec {
    pub face: i32,
    pub style: i32,
    pub size: i32,
}

impl Default for FontSpec {
    fn default() -> Self {
        Self {
            face: FACE_SYSTEM,
            style: STYLE_PLAIN,
            size: SIZE_MEDIUM,
        }
    }
}

impl FontSpec {
    pub fn scale(&self) -> i32 {
        match self.size {
            SIZE_SMALL => 1,
            SIZE_LARGE => 2,
            _ => 1,
        }
    }

    pub fn char_width(&self) -> i32 {
        let base = match self.size {
            SIZE_SMALL => 8,
            SIZE_LARGE => 16,
            _ => 9,
        };
        if (self.style & STYLE_BOLD) != 0 {
            base + 1
        } else {
            base
        }
    }

    pub fn height(&self) -> i32 {
        match self.size {
            SIZE_SMALL => 9,
            SIZE_LARGE => 18,
            _ => 12,
        }
    }

    pub fn baseline(&self) -> i32 {
        match self.size {
            SIZE_SMALL => 7,
            SIZE_LARGE => 14,
            _ => 9,
        }
    }

    pub fn string_width(&self, s: &str) -> i32 {
        s.chars().count() as i32 * self.char_width()
    }
}

#[derive(Debug, Clone)]
pub struct Surface {
    pub width: usize,
    pub height: usize,
    /// ARGB32 pixels (0xAARRGGBB)
    pub pixels: Vec<u32>,
    pub mutable: bool,
}

impl Surface {
    pub fn new(width: usize, height: usize, fill_argb: u32, mutable: bool) -> Self {
        let w = width.max(1);
        let h = height.max(1);
        Self {
            width: w,
            height: h,
            pixels: vec![fill_argb; w * h],
            mutable,
        }
    }

    pub fn from_encoded_bytes(data: &[u8]) -> Result<Self, String> {
        let img = image::load_from_memory(data)
            .map_err(|e| format!("Failed to decode image: {e}"))?;
        let (w, h) = img.dimensions();
        let rgba = img.to_rgba8();
        let mut pixels = Vec::with_capacity((w * h) as usize);
        for p in rgba.pixels() {
            let [r, g, b, a] = p.0;
            let argb = ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
            pixels.push(argb);
        }
        Ok(Self {
            width: w as usize,
            height: h as usize,
            pixels,
            mutable: false,
        })
    }

    pub fn from_rgb_array(rgb: &[i32], width: usize, height: usize, process_alpha: bool) -> Self {
        let mut pixels = vec![0xFF000000; width * height];
        for i in 0..(width * height).min(rgb.len()) {
            let v = rgb[i] as u32;
            pixels[i] = if process_alpha { v } else { 0xFF000000 | (v & 0x00FFFFFF) };
        }
        Self {
            width,
            height,
            pixels,
            mutable: false,
        }
    }

    pub fn clear(&mut self, argb: u32) {
        self.pixels.fill(argb);
    }

    #[inline]
    pub fn blend_pixel(&mut self, x: i32, y: i32, argb: u32) {
        if x < 0 || y < 0 {
            return;
        }
        let ux = x as usize;
        let uy = y as usize;
        if ux >= self.width || uy >= self.height {
            return;
        }
        let a = (argb >> 24) & 0xFF;
        if a == 0 {
            return;
        }
        let idx = uy * self.width + ux;
        if a == 255 {
            self.pixels[idx] = argb;
        } else {
            let dst = self.pixels[idx];
            let inv_a = 255 - a;
            let sr = (argb >> 16) & 0xFF;
            let sg = (argb >> 8) & 0xFF;
            let sb = argb & 0xFF;
            let dr = (dst >> 16) & 0xFF;
            let dg = (dst >> 8) & 0xFF;
            let db = dst & 0xFF;
            let da = (dst >> 24) & 0xFF;
            let r = (sr * a + dr * inv_a) / 255;
            let g = (sg * a + dg * inv_a) / 255;
            let b = (sb * a + db * inv_a) / 255;
            let oa = a + (da * inv_a) / 255;
            self.pixels[idx] = (oa << 24) | (r << 16) | (g << 8) | b;
        }
    }

    #[inline]
    pub fn get_pixel(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return 0;
        }
        self.pixels[y as usize * self.width + x as usize]
    }

    pub fn extract_region(&self, sx: i32, sy: i32, sw: i32, sh: i32, transform: i32) -> Surface {
        let (dw, dh) = transformed_dims(sw.max(0) as usize, sh.max(0) as usize, transform);
        let mut out = Surface::new(dw.max(1), dh.max(1), 0x00000000, false);
        for ly in 0..sh {
            for lx in 0..sw {
                let px = self.get_pixel(sx + lx, sy + ly);
                let (dx, dy) = map_transform(lx, ly, sw, sh, transform);
                if dx >= 0 && dy >= 0 && (dx as usize) < out.width && (dy as usize) < out.height {
                    out.pixels[dy as usize * out.width + dx as usize] = px;
                }
            }
        }
        out
    }

    pub fn save_png<P: AsRef<std::path::Path>>(&self, path: P) -> Result<(), String> {
        let mut buf = vec![0u8; self.width * self.height * 4];
        for (i, &argb) in self.pixels.iter().enumerate() {
            buf[i * 4] = ((argb >> 16) & 0xFF) as u8;
            buf[i * 4 + 1] = ((argb >> 8) & 0xFF) as u8;
            buf[i * 4 + 2] = (argb & 0xFF) as u8;
            buf[i * 4 + 3] = 0xFF;
        }
        image::save_buffer(
            path,
            &buf,
            self.width as u32,
            self.height as u32,
            image::ColorType::Rgba8,
        )
        .map_err(|e| format!("Failed to save PNG: {e}"))
    }
}

#[derive(Debug, Clone)]
pub struct GraphicsState {
    pub translate_x: i32,
    pub translate_y: i32,
    pub clip_x: i32,
    pub clip_y: i32,
    pub clip_w: i32,
    pub clip_h: i32,
    /// ARGB32 color (MIDP setColor sets alpha=0xFF; Nokia DirectGraphics can set ARGB)
    pub color: u32,
    pub stroke_style: i32,
    pub font: FontSpec,
}

impl GraphicsState {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            translate_x: 0,
            translate_y: 0,
            clip_x: 0,
            clip_y: 0,
            clip_w: width,
            clip_h: height,
            color: 0xFF000000,
            stroke_style: 0,
            font: FontSpec::default(),
        }
    }

    pub fn reset(&mut self, width: i32, height: i32) {
        self.translate_x = 0;
        self.translate_y = 0;
        self.clip_x = 0;
        self.clip_y = 0;
        self.clip_w = width;
        self.clip_h = height;
        self.color = 0xFF000000;
        self.stroke_style = 0;
        self.font = FontSpec::default();
    }

    pub fn set_clip(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.clip_x = x + self.translate_x;
        self.clip_y = y + self.translate_y;
        self.clip_w = w.max(0);
        self.clip_h = h.max(0);
    }

    pub fn clip_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let nx = x + self.translate_x;
        let ny = y + self.translate_y;
        let x1 = self.clip_x.max(nx);
        let y1 = self.clip_y.max(ny);
        let x2 = (self.clip_x + self.clip_w).min(nx + w.max(0));
        let y2 = (self.clip_y + self.clip_h).min(ny + h.max(0));
        self.clip_x = x1;
        self.clip_y = y1;
        self.clip_w = (x2 - x1).max(0);
        self.clip_h = (y2 - y1).max(0);
    }

    #[inline]
    pub fn in_clip(&self, abs_x: i32, abs_y: i32) -> bool {
        abs_x >= self.clip_x
            && abs_y >= self.clip_y
            && abs_x < self.clip_x + self.clip_w
            && abs_y < self.clip_y + self.clip_h
    }

    #[inline]
    pub fn put_pixel(&self, surface: &mut Surface, x: i32, y: i32, argb: u32) {
        let ax = x + self.translate_x;
        let ay = y + self.translate_y;
        if self.in_clip(ax, ay) {
            surface.blend_pixel(ax, ay, argb);
        }
    }

    pub fn fill_rect(&self, surface: &mut Surface, x: i32, y: i32, w: i32, h: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let ax1 = (x + self.translate_x).max(self.clip_x).max(0);
        let ay1 = (y + self.translate_y).max(self.clip_y).max(0);
        let ax2 = (x + self.translate_x + w)
            .min(self.clip_x + self.clip_w)
            .min(surface.width as i32);
        let ay2 = (y + self.translate_y + h)
            .min(self.clip_y + self.clip_h)
            .min(surface.height as i32);
        if ax1 >= ax2 || ay1 >= ay2 {
            return;
        }
        let col = self.color;
        let alpha = (col >> 24) & 0xFF;
        if alpha == 255 {
            for py in ay1..ay2 {
                let row = py as usize * surface.width;
                surface.pixels[row + ax1 as usize..row + ax2 as usize].fill(col);
            }
        } else if alpha > 0 {
            for py in ay1..ay2 {
                for px in ax1..ax2 {
                    surface.blend_pixel(px, py, col);
                }
            }
        }
    }

    pub fn draw_rect(&self, surface: &mut Surface, x: i32, y: i32, w: i32, h: i32) {
        if w < 0 || h < 0 {
            return;
        }
        self.draw_line(surface, x, y, x + w, y);
        self.draw_line(surface, x, y + h, x + w, y + h);
        self.draw_line(surface, x, y, x, y + h);
        self.draw_line(surface, x + w, y, x + w, y + h);
    }

    pub fn draw_round_rect(
        &self,
        surface: &mut Surface,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        arc_w: i32,
        arc_h: i32,
    ) {
        if w < 0 || h < 0 {
            return;
        }
        let rx = (arc_w / 2).clamp(0, w / 2);
        let ry = (arc_h / 2).clamp(0, h / 2);
        if rx == 0 || ry == 0 {
            self.draw_rect(surface, x, y, w, h);
            return;
        }
        self.draw_line(surface, x + rx, y, x + w - rx, y);
        self.draw_line(surface, x + rx, y + h, x + w - rx, y + h);
        self.draw_line(surface, x, y + ry, x, y + h - ry);
        self.draw_line(surface, x + w, y + ry, x + w, y + h - ry);
        self.draw_arc(surface, x, y, rx * 2, ry * 2, 90, 90);
        self.draw_arc(surface, x + w - rx * 2, y, rx * 2, ry * 2, 0, 90);
        self.draw_arc(surface, x, y + h - ry * 2, rx * 2, ry * 2, 180, 90);
        self.draw_arc(surface, x + w - rx * 2, y + h - ry * 2, rx * 2, ry * 2, 270, 90);
    }

    pub fn fill_round_rect(
        &self,
        surface: &mut Surface,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        arc_w: i32,
        arc_h: i32,
    ) {
        if w <= 0 || h <= 0 {
            return;
        }
        let rx = (arc_w / 2).clamp(0, w / 2);
        let ry = (arc_h / 2).clamp(0, h / 2);
        if rx == 0 || ry == 0 {
            self.fill_rect(surface, x, y, w, h);
            return;
        }
        self.fill_rect(surface, x + rx, y, w - 2 * rx, h);
        self.fill_rect(surface, x, y + ry, rx, h - 2 * ry);
        self.fill_rect(surface, x + w - rx, y + ry, rx, h - 2 * ry);
        // Corner quadrants
        for dy in 0..ry {
            let fy = (ry - dy) as f64 / ry as f64;
            let dx = ((1.0 - fy * fy).max(0.0).sqrt() * rx as f64).round() as i32;
            let inset = rx - dx;
            self.fill_rect(surface, x + inset, y + dy, w - 2 * inset, 1);
            self.fill_rect(surface, x + inset, y + h - 1 - dy, w - 2 * inset, 1);
        }
    }

    pub fn draw_line(&self, surface: &mut Surface, mut x0: i32, mut y0: i32, x1: i32, y1: i32) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        let mut step = 0;
        loop {
            if self.stroke_style == 0 || (step % 2 == 0) {
                self.put_pixel(surface, x0, y0, self.color);
            }
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
            step += 1;
        }
    }

    pub fn draw_arc(
        &self,
        surface: &mut Surface,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        start_angle: i32,
        arc_angle: i32,
    ) {
        if w <= 0 || h <= 0 || arc_angle == 0 {
            return;
        }
        let cx = x as f64 + w as f64 * 0.5;
        let cy = y as f64 + h as f64 * 0.5;
        let rx = w as f64 * 0.5;
        let ry = h as f64 * 0.5;
        let steps = ((rx.max(ry) * 4.0) as i32).clamp(16, 720);
        let sweep = arc_angle.clamp(-360, 360) as f64;
        for i in 0..=steps {
            let deg = start_angle as f64 + sweep * (i as f64 / steps as f64);
            let rad = deg.to_radians();
            let px = (cx + rx * rad.cos()).round() as i32;
            let py = (cy - ry * rad.sin()).round() as i32;
            self.put_pixel(surface, px, py, self.color);
        }
    }

    pub fn fill_arc(
        &self,
        surface: &mut Surface,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        start_angle: i32,
        arc_angle: i32,
    ) {
        if w <= 0 || h <= 0 || arc_angle == 0 {
            return;
        }
        let cx = x as f64 + w as f64 * 0.5;
        let cy = y as f64 + h as f64 * 0.5;
        let rx = w as f64 * 0.5;
        let ry = h as f64 * 0.5;
        let full = arc_angle.abs() >= 360;
        let mut a_start = (start_angle % 360 + 360) % 360;
        let mut a_sweep = arc_angle;
        if a_sweep < 0 {
            a_start = ((a_start + a_sweep) % 360 + 360) % 360;
            a_sweep = -a_sweep;
        }
        for py in y..(y + h) {
            for px in x..(x + w) {
                let dx = (px as f64 + 0.5 - cx) / rx;
                let dy = (py as f64 + 0.5 - cy) / ry;
                if dx * dx + dy * dy <= 1.0 {
                    if full {
                        self.put_pixel(surface, px, py, self.color);
                    } else {
                        let mut deg = (-dy).atan2(dx).to_degrees();
                        if deg < 0.0 {
                            deg += 360.0;
                        }
                        let mut diff = deg - a_start as f64;
                        if diff < 0.0 {
                            diff += 360.0;
                        }
                        if diff <= a_sweep as f64 {
                            self.put_pixel(surface, px, py, self.color);
                        }
                    }
                }
            }
        }
    }

    pub fn fill_triangle(
        &self,
        surface: &mut Surface,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        x3: i32,
        y3: i32,
    ) {
        let mut pts = [(x1, y1), (x2, y2), (x3, y3)];
        pts.sort_by_key(|p| p.1);
        let (x1, y1) = pts[0];
        let (x2, y2) = pts[1];
        let (x3, y3) = pts[2];
        if y1 == y3 {
            return;
        }
        let interp = |y: i32, ax: i32, ay: i32, bx: i32, by: i32| -> i32 {
            if ay == by {
                ax
            } else {
                ax + (bx - ax) * (y - ay) / (by - ay)
            }
        };
        for y in y1..=y3 {
            let xa = interp(y, x1, y1, x3, y3);
            let xb = if y < y2 {
                interp(y, x1, y1, x2, y2)
            } else {
                interp(y, x2, y2, x3, y3)
            };
            let (l, r) = if xa <= xb { (xa, xb) } else { (xb, xa) };
            for x in l..=r {
                self.put_pixel(surface, x, y, self.color);
            }
        }
    }

    pub fn fill_polygon(&self, surface: &mut Surface, xs: &[i32], ys: &[i32]) {
        let n = xs.len().min(ys.len());
        if n < 3 {
            return;
        }
        let min_y = *ys[..n].iter().min().unwrap();
        let max_y = *ys[..n].iter().max().unwrap();
        let mut nodes = Vec::with_capacity(n);
        for y in min_y..=max_y {
            nodes.clear();
            let mut j = n - 1;
            for i in 0..n {
                if (ys[i] < y && ys[j] >= y) || (ys[j] < y && ys[i] >= y) {
                    let x = xs[i]
                        + ((y - ys[i]) as f64 / (ys[j] - ys[i]) as f64 * (xs[j] - xs[i]) as f64)
                            as i32;
                    nodes.push(x);
                }
                j = i;
            }
            nodes.sort_unstable();
            for pair in nodes.chunks(2) {
                if pair.len() == 2 {
                    for x in pair[0]..=pair[1] {
                        self.put_pixel(surface, x, y, self.color);
                    }
                }
            }
        }
    }

    pub fn draw_image(&self, surface: &mut Surface, src: &Surface, x: i32, y: i32, anchor: i32) {
        self.draw_region(
            surface,
            src,
            0,
            0,
            src.width as i32,
            src.height as i32,
            TRANS_NONE,
            x,
            y,
            anchor,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_region(
        &self,
        surface: &mut Surface,
        src: &Surface,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        transform: i32,
        x: i32,
        y: i32,
        anchor: i32,
    ) {
        if sw <= 0 || sh <= 0 {
            return;
        }
        let (dw, dh) = transformed_dims(sw as usize, sh as usize, transform);
        let (dx0, dy0) = apply_anchor(x, y, dw as i32, dh as i32, anchor, 0);
        for ly in 0..sh {
            let src_y = sy + ly;
            if src_y < 0 || src_y as usize >= src.height {
                continue;
            }
            for lx in 0..sw {
                let src_x = sx + lx;
                if src_x < 0 || src_x as usize >= src.width {
                    continue;
                }
                let px = src.pixels[src_y as usize * src.width + src_x as usize];
                if (px >> 24) == 0 {
                    continue;
                }
                let (tx, ty) = map_transform(lx, ly, sw, sh, transform);
                self.put_pixel(surface, dx0 + tx, dy0 + ty, px);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_rgb(
        &self,
        surface: &mut Surface,
        rgb: &[i32],
        offset: i32,
        scanlength: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        process_alpha: bool,
    ) {
        if w <= 0 || h <= 0 {
            return;
        }
        for row in 0..h {
            for col in 0..w {
                let idx = offset + row * scanlength + col;
                if idx >= 0 && (idx as usize) < rgb.len() {
                    let raw = rgb[idx as usize] as u32;
                    let argb = if process_alpha {
                        raw
                    } else {
                        0xFF000000 | (raw & 0x00FFFFFF)
                    };
                    self.put_pixel(surface, x + col, y + row, argb);
                }
            }
        }
    }

    pub fn draw_string(&self, surface: &mut Surface, text: &str, x: i32, y: i32, anchor: i32) {
        let w = self.font.string_width(text);
        let h = self.font.height();
        let (mut cx, cy) = apply_anchor(x, y, w, h, anchor, self.font.baseline());
        let cw = self.font.char_width();
        let scale = self.font.scale();
        let bold = (self.font.style & STYLE_BOLD) != 0;
        let italic = (self.font.style & STYLE_ITALIC) != 0;
        let underline = (self.font.style & STYLE_UNDERLINED) != 0;

        for ch in text.chars() {
            let glyph = glyph_bitmap(ch);
            for (gy, &row_bits) in glyph.iter().enumerate() {
                let slant = if italic { (7 - gy as i32) / 3 } else { 0 };
                for gx in 0..8 {
                    if (row_bits & (0x80 >> gx)) != 0 {
                        let px = cx + gx * scale + slant;
                        let py = cy + gy as i32 * scale;
                        for sy in 0..scale {
                            for sx in 0..scale {
                                self.put_pixel(surface, px + sx, py + sy, self.color);
                                if bold {
                                    self.put_pixel(surface, px + sx + 1, py + sy, self.color);
                                }
                            }
                        }
                    }
                }
            }
            cx += cw;
        }
        if underline && w > 0 {
            let uy = cy + self.font.baseline() + 1;
            self.draw_line(surface, cx - w, uy, cx - 1, uy);
        }
    }

    pub fn copy_area(
        &self,
        surface: &mut Surface,
        x_src: i32,
        y_src: i32,
        w: i32,
        h: i32,
        x_dest: i32,
        y_dest: i32,
        anchor: i32,
    ) {
        if w <= 0 || h <= 0 {
            return;
        }
        let region = surface.extract_region(
            x_src + self.translate_x,
            y_src + self.translate_y,
            w,
            h,
            TRANS_NONE,
        );
        self.draw_image(surface, &region, x_dest, y_dest, anchor);
    }
}

pub fn apply_anchor(x: i32, y: i32, w: i32, h: i32, anchor: i32, baseline: i32) -> (i32, i32) {
    let ax = if (anchor & HCENTER) != 0 {
        x - w / 2
    } else if (anchor & RIGHT) != 0 {
        x - w
    } else {
        x
    };
    let ay = if (anchor & VCENTER) != 0 {
        y - h / 2
    } else if (anchor & BOTTOM) != 0 {
        y - h
    } else if (anchor & BASELINE) != 0 {
        y - baseline
    } else {
        y
    };
    (ax, ay)
}

pub fn transformed_dims(w: usize, h: usize, transform: i32) -> (usize, usize) {
    match transform {
        TRANS_ROT90 | TRANS_ROT270 | TRANS_MIRROR_ROT90 | TRANS_MIRROR_ROT270 => (h, w),
        _ => (w, h),
    }
}

pub fn map_transform(lx: i32, ly: i32, sw: i32, sh: i32, transform: i32) -> (i32, i32) {
    match transform {
        TRANS_NONE => (lx, ly),
        TRANS_MIRROR => (sw - 1 - lx, ly),
        TRANS_ROT180 => (sw - 1 - lx, sh - 1 - ly),
        TRANS_MIRROR_ROT180 => (lx, sh - 1 - ly),
        TRANS_ROT90 => (sh - 1 - ly, lx),
        TRANS_ROT270 => (ly, sw - 1 - lx),
        TRANS_MIRROR_ROT90 => (sh - 1 - ly, sw - 1 - lx),
        TRANS_MIRROR_ROT270 => (ly, lx),
        _ => (lx, ly),
    }
}

/// Crisp 8x8 bitmap font for printable ASCII (32..=126)
fn glyph_bitmap(ch: char) -> [u8; 8] {
    match ch {
        ' ' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        '!' => [0x18, 0x18, 0x18, 0x18, 0x18, 0x00, 0x18, 0x00],
        '"' => [0x66, 0x66, 0x24, 0x00, 0x00, 0x00, 0x00, 0x00],
        '#' => [0x6C, 0x6C, 0xFE, 0x6C, 0xFE, 0x6C, 0x6C, 0x00],
        '$' => [0x18, 0x7E, 0xC0, 0x7C, 0x06, 0xFC, 0x18, 0x00],
        '%' => [0xC6, 0xCC, 0x18, 0x30, 0x66, 0xC6, 0x00, 0x00],
        '&' => [0x38, 0x6C, 0x38, 0x76, 0xDC, 0xCC, 0x76, 0x00],
        '\'' => [0x18, 0x18, 0x30, 0x00, 0x00, 0x00, 0x00, 0x00],
        '(' => [0x0C, 0x18, 0x30, 0x30, 0x30, 0x18, 0x0C, 0x00],
        ')' => [0x30, 0x18, 0x0C, 0x0C, 0x0C, 0x18, 0x30, 0x00],
        '*' => [0x00, 0x66, 0x3C, 0xFF, 0x3C, 0x66, 0x00, 0x00],
        '+' => [0x00, 0x18, 0x18, 0x7E, 0x18, 0x18, 0x00, 0x00],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x30],
        '-' => [0x00, 0x00, 0x00, 0x7E, 0x00, 0x00, 0x00, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x00],
        '/' => [0x06, 0x0C, 0x18, 0x30, 0x60, 0xC0, 0x80, 0x00],
        '0' => [0x7C, 0xC6, 0xCE, 0xDE, 0xF6, 0xE6, 0x7C, 0x00],
        '1' => [0x18, 0x38, 0x18, 0x18, 0x18, 0x18, 0x7E, 0x00],
        '2' => [0x7C, 0xC6, 0x06, 0x1C, 0x30, 0x60, 0xFE, 0x00],
        '3' => [0x7C, 0xC6, 0x06, 0x3C, 0x06, 0xC6, 0x7C, 0x00],
        '4' => [0x1C, 0x3C, 0x6C, 0xCC, 0xFE, 0x0C, 0x0C, 0x00],
        '5' => [0xFE, 0xC0, 0xFC, 0x06, 0x06, 0xC6, 0x7C, 0x00],
        '6' => [0x38, 0x60, 0xC0, 0xFC, 0xC6, 0xC6, 0x7C, 0x00],
        '7' => [0xFE, 0xC6, 0x0C, 0x18, 0x30, 0x30, 0x30, 0x00],
        '8' => [0x7C, 0xC6, 0xC6, 0x7C, 0xC6, 0xC6, 0x7C, 0x00],
        '9' => [0x7C, 0xC6, 0xC6, 0x7E, 0x06, 0x0C, 0x78, 0x00],
        ':' => [0x00, 0x18, 0x18, 0x00, 0x18, 0x18, 0x00, 0x00],
        ';' => [0x00, 0x18, 0x18, 0x00, 0x18, 0x18, 0x30, 0x00],
        '<' => [0x0E, 0x18, 0x30, 0x60, 0x30, 0x18, 0x0E, 0x00],
        '=' => [0x00, 0x00, 0x7E, 0x00, 0x7E, 0x00, 0x00, 0x00],
        '>' => [0x70, 0x18, 0x0C, 0x06, 0x0C, 0x18, 0x70, 0x00],
        '?' => [0x7C, 0xC6, 0x0C, 0x18, 0x18, 0x00, 0x18, 0x00],
        '@' => [0x7C, 0xC6, 0xDE, 0xDE, 0xDC, 0xC0, 0x7E, 0x00],
        'A' => [0x38, 0x6C, 0xC6, 0xFE, 0xC6, 0xC6, 0xC6, 0x00],
        'B' => [0xFC, 0xC6, 0xC6, 0xFC, 0xC6, 0xC6, 0xFC, 0x00],
        'C' => [0x7C, 0xC6, 0xC0, 0xC0, 0xC0, 0xC6, 0x7C, 0x00],
        'D' => [0xF8, 0xCC, 0xC6, 0xC6, 0xC6, 0xCC, 0xF8, 0x00],
        'E' => [0xFE, 0xC0, 0xC0, 0xF8, 0xC0, 0xC0, 0xFE, 0x00],
        'F' => [0xFE, 0xC0, 0xC0, 0xF8, 0xC0, 0xC0, 0xC0, 0x00],
        'G' => [0x7C, 0xC6, 0xC0, 0xCE, 0xC6, 0xC6, 0x7E, 0x00],
        'H' => [0xC6, 0xC6, 0xC6, 0xFE, 0xC6, 0xC6, 0xC6, 0x00],
        'I' => [0x7E, 0x18, 0x18, 0x18, 0x18, 0x18, 0x7E, 0x00],
        'J' => [0x1E, 0x06, 0x06, 0x06, 0xC6, 0xC6, 0x7C, 0x00],
        'K' => [0xC6, 0xCC, 0xD8, 0xF0, 0xD8, 0xCC, 0xC6, 0x00],
        'L' => [0xC0, 0xC0, 0xC0, 0xC0, 0xC0, 0xC0, 0xFE, 0x00],
        'M' => [0xC6, 0xEE, 0xFE, 0xD6, 0xC6, 0xC6, 0xC6, 0x00],
        'N' => [0xC6, 0xE6, 0xF6, 0xDE, 0xCE, 0xC6, 0xC6, 0x00],
        'O' => [0x7C, 0xC6, 0xC6, 0xC6, 0xC6, 0xC6, 0x7C, 0x00],
        'P' => [0xFC, 0xC6, 0xC6, 0xFC, 0xC0, 0xC0, 0xC0, 0x00],
        'Q' => [0x7C, 0xC6, 0xC6, 0xC6, 0xD6, 0xDE, 0x7C, 0x06],
        'R' => [0xFC, 0xC6, 0xC6, 0xFC, 0xD8, 0xCC, 0xC6, 0x00],
        'S' => [0x7C, 0xC6, 0xC0, 0x7C, 0x06, 0xC6, 0x7C, 0x00],
        'T' => [0xFE, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00],
        'U' => [0xC6, 0xC6, 0xC6, 0xC6, 0xC6, 0xC6, 0x7C, 0x00],
        'V' => [0xC6, 0xC6, 0xC6, 0xC6, 0x6C, 0x38, 0x10, 0x00],
        'W' => [0xC6, 0xC6, 0xC6, 0xD6, 0xFE, 0xEE, 0xC6, 0x00],
        'X' => [0xC6, 0x6C, 0x38, 0x38, 0x6C, 0xC6, 0xC6, 0x00],
        'Y' => [0xC6, 0xC6, 0x6C, 0x38, 0x18, 0x18, 0x18, 0x00],
        'Z' => [0xFE, 0x06, 0x0C, 0x18, 0x30, 0x60, 0xFE, 0x00],
        '[' => [0x3C, 0x30, 0x30, 0x30, 0x30, 0x30, 0x3C, 0x00],
        '\\' => [0xC0, 0x60, 0x30, 0x18, 0x0C, 0x06, 0x00, 0x00],
        ']' => [0x3C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x3C, 0x00],
        '^' => [0x10, 0x38, 0x6C, 0xC6, 0x00, 0x00, 0x00, 0x00],
        '_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFE, 0x00],
        '`' => [0x30, 0x18, 0x0C, 0x00, 0x00, 0x00, 0x00, 0x00],
        'a' => [0x00, 0x00, 0x7C, 0x06, 0x7E, 0xC6, 0x7E, 0x00],
        'b' => [0xC0, 0xC0, 0xFC, 0xC6, 0xC6, 0xC6, 0xFC, 0x00],
        'c' => [0x00, 0x00, 0x7C, 0xC6, 0xC0, 0xC6, 0x7C, 0x00],
        'd' => [0x06, 0x06, 0x7E, 0xC6, 0xC6, 0xC6, 0x7E, 0x00],
        'e' => [0x00, 0x00, 0x7C, 0xC6, 0xFE, 0xC0, 0x7C, 0x00],
        'f' => [0x1C, 0x30, 0x7C, 0x30, 0x30, 0x30, 0x30, 0x00],
        'g' => [0x00, 0x00, 0x7E, 0xC6, 0xC6, 0x7E, 0x06, 0x7C],
        'h' => [0xC0, 0xC0, 0xFC, 0xC6, 0xC6, 0xC6, 0xC6, 0x00],
        'i' => [0x18, 0x00, 0x38, 0x18, 0x18, 0x18, 0x3C, 0x00],
        'j' => [0x0C, 0x00, 0x1C, 0x0C, 0x0C, 0xCC, 0x78, 0x00],
        'k' => [0xC0, 0xC0, 0xCC, 0xD8, 0xF0, 0xD8, 0xCC, 0x00],
        'l' => [0x38, 0x18, 0x18, 0x18, 0x18, 0x18, 0x3C, 0x00],
        'm' => [0x00, 0x00, 0xEC, 0xFE, 0xD6, 0xC6, 0xC6, 0x00],
        'n' => [0x00, 0x00, 0xFC, 0xC6, 0xC6, 0xC6, 0xC6, 0x00],
        'o' => [0x00, 0x00, 0x7C, 0xC6, 0xC6, 0xC6, 0x7C, 0x00],
        'p' => [0x00, 0x00, 0xFC, 0xC6, 0xC6, 0xFC, 0xC0, 0xC0],
        'q' => [0x00, 0x00, 0x7E, 0xC6, 0xC6, 0x7E, 0x06, 0x06],
        'r' => [0x00, 0x00, 0xDC, 0xE6, 0xC0, 0xC0, 0xC0, 0x00],
        's' => [0x00, 0x00, 0x7E, 0xC0, 0x7C, 0x06, 0xFC, 0x00],
        't' => [0x30, 0x30, 0x7C, 0x30, 0x30, 0x30, 0x1C, 0x00],
        'u' => [0x00, 0x00, 0xC6, 0xC6, 0xC6, 0xC6, 0x7E, 0x00],
        'v' => [0x00, 0x00, 0xC6, 0xC6, 0x6C, 0x38, 0x10, 0x00],
        'w' => [0x00, 0x00, 0xC6, 0xC6, 0xD6, 0xFE, 0x6C, 0x00],
        'x' => [0x00, 0x00, 0xC6, 0x6C, 0x38, 0x6C, 0xC6, 0x00],
        'y' => [0x00, 0x00, 0xC6, 0xC6, 0xC6, 0x7E, 0x06, 0x7C],
        'z' => [0x00, 0x00, 0xFE, 0x0C, 0x38, 0x60, 0xFE, 0x00],
        '{' => [0x0E, 0x18, 0x18, 0x70, 0x18, 0x18, 0x0E, 0x00],
        '|' => [0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00],
        '}' => [0x70, 0x18, 0x18, 0x0E, 0x18, 0x18, 0x70, 0x00],
        '~' => [0x76, 0xDC, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        _ => [0x7E, 0x81, 0xA5, 0x81, 0xBD, 0x99, 0x7E, 0x00],
    }
}
