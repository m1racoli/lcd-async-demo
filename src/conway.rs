use core::fmt::Write;

use embedded_graphics::{
    mono_font::{MonoTextStyle, MonoTextStyleBuilder},
    pixelcolor::{Rgb565, Rgb888},
    prelude::*,
    text::{Text, TextStyle, TextStyleBuilder},
};
use esp_hal::rng::Rng;
use heapless::String;
use static_cell::StaticCell;

const WIDTH: usize = 320;
const HEIGHT: usize = 170;
static CELLS_0: StaticCell<[u8; WIDTH * HEIGHT]> = StaticCell::new();
static CELLS_1: StaticCell<[u8; WIDTH * HEIGHT]> = StaticCell::new();
static PALETTE: StaticCell<[Rgb565; 256]> = StaticCell::new();

pub struct Universe {
    generation: usize,
    current: &'static mut [u8],
    next: &'static mut [u8],
    character_style: MonoTextStyle<'static, Rgb565>,
    text_style: TextStyle,
    palette: &'static [Rgb565; 256],
    rng: Rng,
}

impl Universe {
    pub fn init() -> Self {
        let rng = Rng::new();

        let cells_0 = CELLS_0.init_with(|| [0; WIDTH * HEIGHT]);
        let cells_1 = CELLS_1.init_with(|| [0; WIDTH * HEIGHT]);

        for cell in cells_0.iter_mut() {
            let random_value = rng.random();
            *cell = if random_value.is_multiple_of(2) { 1 } else { 0 };
        }

        let character_style = MonoTextStyleBuilder::new()
            .font(&embedded_graphics::mono_font::ascii::FONT_6X10)
            .text_color(Rgb565::WHITE)
            .background_color(Rgb565::BLACK)
            .build();

        let text_style = TextStyleBuilder::new()
            .baseline(embedded_graphics::text::Baseline::Top)
            .build();

        let palette = PALETTE.init_with(create_color_palette);

        Universe {
            generation: 0,
            current: cells_0,
            next: cells_1,
            character_style,
            text_style,
            palette,
            rng,
        }
    }

    fn get_index(&self, row: usize, column: usize) -> usize {
        row * WIDTH + column
    }

    fn live_neighbor_count(&self, row: usize, column: usize) -> u8 {
        let mut count = 0;
        for delta_row in [HEIGHT - 1, 0, 1].iter().cloned() {
            for delta_col in [WIDTH - 1, 0, 1].iter().cloned() {
                if delta_row == 0 && delta_col == 0 {
                    continue;
                }

                let neighbor_row = (row + delta_row) % HEIGHT;
                let neighbor_col = (column + delta_col) % WIDTH;
                let idx = self.get_index(neighbor_row, neighbor_col);
                count += match self.current[idx] {
                    0 => 0,
                    _ => 1,
                };
            }
        }
        count
    }

    pub fn tick(&mut self) {
        for row in 0..HEIGHT {
            for col in 0..WIDTH {
                let idx = self.get_index(row, col);
                let cell = self.current[idx];
                let live_neighbors = self.live_neighbor_count(row, col);

                let next_cell = match (cell, live_neighbors) {
                    (n, x) if n > 0 && x < 2 => 0,
                    (255, 2) | (255, 3) => 255,
                    (n, 2) | (n, 3) if n > 0 => n + 1,
                    (n, x) if n > 0 && x > 3 => 0,
                    (0, 3) => 1,
                    (0, _) if self.rng.random().is_multiple_of(10000) => 1,
                    (otherwise, _) => otherwise,
                };

                self.next[idx] = next_cell;
            }
        }

        // current is next now
        core::mem::swap(&mut self.current, &mut self.next);
        self.generation += 1;
    }

    pub fn draw<D>(&self, target: &mut D) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = Rgb565>,
    {
        target.fill_contiguous(
            &target.bounding_box(),
            self.current.iter().map(|&cell| self.palette[cell as usize]),
        )?;

        let mut text = String::<64>::new();
        write!(&mut text, "Generation: {}", self.generation).unwrap();

        Text::with_text_style(
            &text,
            Point::new(5, 5),
            self.character_style,
            self.text_style,
        )
        .draw(target)?;

        Ok(())
    }
}

fn create_color_palette() -> [Rgb565; 256] {
    // Strong red/orange (≈20°) to cold bright blue (≈220°) in HSV, full saturation/value.
    const H_START_DEG: f32 = 20.0;
    const H_END_DEG: f32 = 220.0;
    const S: f32 = 1.0;
    const V: f32 = 1.0;

    let mut palette = [Rgb565::BLACK; 256];

    for (i, color) in palette.iter_mut().enumerate() {
        if i == 0 {
            *color = Rgb565::BLACK;
        } else if i == 255 {
            *color = Rgb565::WHITE;
        } else {
            let t = (i as f32 - 1.0) / 253.0; // map 1..=254 -> 0.0..=1.0
            let h = H_START_DEG + t * (H_END_DEG - H_START_DEG);
            let rgb888 = hsv_to_rgb888(h, S, V);
            // Convert 8-bit RGB to 5-6-5
            let r5 = rgb888.r() >> 3;
            let g6 = rgb888.g() >> 2;
            let b5 = rgb888.b() >> 3;
            *color = Rgb565::new(r5, g6, b5);
        }
    }

    palette
}

// h in degrees [0,360), s and v in [0,1]
fn hsv_to_rgb888(h: f32, s: f32, v: f32) -> Rgb888 {
    let c = v * s;
    let h_prime = (h / 60.0) % 6.0;
    let x = c * (1.0 - ((h_prime % 2.0) - 1.0).abs());
    let (r1, g1, b1) = if h_prime < 1.0 {
        (c, x, 0.0)
    } else if h_prime < 2.0 {
        (x, c, 0.0)
    } else if h_prime < 3.0 {
        (0.0, c, x)
    } else if h_prime < 4.0 {
        (0.0, x, c)
    } else if h_prime < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let m = v - c;
    let (r, g, b) = (r1 + m, g1 + m, b1 + m);
    Rgb888::new((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}
