use crate::gpu::Gpu;
use crate::texture::{FilterMode, Texture2D};
use crate::{color::Color, math::Rect, texture::Image};

use std::collections::HashMap;

#[derive(Debug, Clone, Copy)]
pub struct Sprite {
    pub rect: Rect,
}

#[derive(Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Clone, Copy)]
pub enum SpriteKey {
    Id(u64),
}
pub struct Atlas {
    texture: Texture2D,
    image: Image,
    pub sprites: HashMap<SpriteKey, Sprite>,
    cursor_x: u16,
    cursor_y: u16,
    max_line_height: u16,

    pub dirty: bool,

    filter: FilterMode,

    unique_id: u64,
}

impl Atlas {
    // pixel gap between glyphs in the atlas
    const GAP: u16 = 2;
    // well..
    const UNIQUENESS_OFFSET: u64 = 100000;

    pub fn new(gpu: &Gpu, filter: FilterMode) -> Atlas {
        let image = Image::gen_image_color(512, 512, Color::new(0.0, 0.0, 0.0, 0.0));
        // (As macroquad: the first texture is sampled nearest whatever `filter` says; a bigger one
        // made later takes `filter`.)
        let texture = Texture2D::create(gpu, image.width as u32, image.height as u32, false, FilterMode::Nearest);
        texture.write(gpu, 0, 0, image.width as u32, image.height as u32, &image.bytes);

        Atlas {
            image,
            texture,
            cursor_x: 0,
            cursor_y: 0,
            dirty: false,
            max_line_height: 0,
            sprites: HashMap::new(),
            filter,
            unique_id: Self::UNIQUENESS_OFFSET,
        }
    }

    /// Its picture's bytes and its texture's (`RUSTPG_PERF`'s memory lines).
    pub fn held(&self) -> (usize, usize) {
        (self.image.bytes.len(), self.texture.bytes())
    }

    pub fn new_unique_id(&mut self) -> SpriteKey {
        self.unique_id += 1;

        SpriteKey::Id(self.unique_id)
    }

    pub fn set_filter(&mut self, filter_mode: FilterMode) {
        self.filter = filter_mode;
        self.texture.set_filter(filter_mode);
    }

    pub fn get(&self, key: SpriteKey) -> Option<Sprite> {
        self.sprites.get(&key).cloned()
    }



    /// The atlas texture, brought up to date with the glyphs cached since the last call.
    pub fn texture(&mut self) -> Texture2D {
        if self.dirty {
            self.dirty = false;
            if self.texture.width() as u16 != self.image.width || self.texture.height() as u16 != self.image.height {
                // (A new texture: draw calls still waiting keep the old one, with the old places.)
                self.texture = Texture2D::from_rgba8(self.image.width, self.image.height, &self.image.bytes);
                self.texture.set_filter(self.filter);
            } else {
                // (Straight to the GPU, without sending the waiting draw calls first: glyphs are
                // only ever added, so what they show stays.)
                self.texture.write(&crate::get_context().gpu, 0, 0, self.image.width as u32, self.image.height as u32, &self.image.bytes);
            }
        }
        self.texture.clone()
    }


    pub fn cache_sprite(&mut self, key: SpriteKey, sprite: Image) {
        let (width, height) = (sprite.width as usize, sprite.height as usize);

        // (With its gap: a glyph one pixel too wide for the row goes to the next one. It doubled the atlas until 0.45.)
        let x = if self.cursor_x + Self::GAP + (width as u16) <= self.image.width {
            if height as u16 > self.max_line_height {
                self.max_line_height = height as u16;
            }
            let res = self.cursor_x + Self::GAP;
            self.cursor_x += width as u16 + Self::GAP * 2;
            res
        } else {
            self.cursor_y += self.max_line_height + Self::GAP * 2;
            self.cursor_x = width as u16 + Self::GAP;
            self.max_line_height = height as u16;
            Self::GAP
        };
        let y = self.cursor_y;

        // texture bounds exceeded
        if y + sprite.height > self.image.height || x + sprite.width > self.image.width {
            // reset glyph cache state
            // (In the order they were cached, not the map's, another in each run: the same glyphs always
            // make the same atlas, and the letters' edges are drawn the same.)
            let mut sprites = self.sprites.drain().collect::<Vec<_>>();
            sprites.sort_by_key(|(key, _)| *key);
            self.cursor_x = 0;
            self.cursor_y = 0;
            self.max_line_height = 0;

            let old_image = self.image.clone();

            // increase font texture size
            // note: if we tried to fit gigantic texture into a small atlas,
            // new_width will still be not enough. But its fine, it will
            // be regenerated on the recursion call.
            let new_width = self.image.width * 2;
            let new_height = self.image.height * 2;

            self.image =
                Image::gen_image_color(new_width, new_height, Color::new(0.0, 0.0, 0.0, 0.0));

            // recache all previously cached symbols
            for (key, sprite) in sprites {
                let image = old_image.sub_image(sprite.rect);
                self.cache_sprite(key, image);
            }

            // cache the new sprite
            self.cache_sprite(key, sprite);
        } else {
            self.dirty = true;

            for j in 0..height {
                for i in 0..width {
                    self.image.set_pixel(
                        x as u32 + i as u32,
                        y as u32 + j as u32,
                        sprite.get_pixel(i as u32, j as u32),
                    );
                }
            }

            self.sprites.insert(
                key,
                Sprite {
                    rect: Rect::new(x as f32, y as f32, width as f32, height as f32),
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An atlas of `sizes`' sprites: its side, and where each lies.
    fn atlas_of(sizes: &[(u16, u16)]) -> (u16, Vec<(f32, f32)>) {
        let mut a = Atlas::new(&crate::get_context().gpu, FilterMode::Linear);
        let keys: Vec<SpriteKey> = sizes
            .iter()
            .map(|(w, h)| {
                let key = a.new_unique_id();
                a.cache_sprite(key, Image::gen_image_color(*w, *h, Color::new(1.0, 1.0, 1.0, 1.0)));
                key
            })
            .collect();
        (a.image.width, keys.iter().map(|k| a.get(*k).map(|s| (s.rect.x, s.rect.y)).expect("each sprite is kept")).collect())
    }

    /// The same glyphs make the same atlas each time, also when it grew (twice here), and a glyph that misses the end of a
    /// row by a pixel doesn't make it grow.
    #[test]
    fn the_same_glyphs_make_the_same_atlas() {
        if let Err(e) = crate::init_headless(16, 16) {
            assert!(!std::env::var("RUSTPG_GPU_TESTS").is_ok_and(|v| v == "1"), "RUSTPG_GPU_TESTS=1, but: {e}");
            eprintln!("skipped (no graphics adapter): {e}");
            return;
        }
        let sizes: Vec<(u16, u16)> = (0..2000u16).map(|k| (6 + k * 7 % 31, 9 + k * 5 % 23)).collect();
        let first = atlas_of(&sizes);
        assert_eq!(first.0, 2048, "it grew twice from 512");
        for _ in 0..6 {
            assert_eq!(atlas_of(&sizes), first);
        }
        // (The first leaves 5 pixels of the row and the next one's gap needs 2 of them: 1 to 3 wide fit, 4 and 5 go below.)
        for w in 1..6 {
            let (side, at) = atlas_of(&[(503, 10), (w, 10)]);
            assert_eq!((side, at[1].1 > 0.0), (512, w > 3), "{w} wide: {at:?}");
        }
    }
}
