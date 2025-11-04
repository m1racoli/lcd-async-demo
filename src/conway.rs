use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::{DrawTarget, RgbColor},
};
use esp_hal::rng::Rng;
use static_cell::StaticCell;

const WIDTH: usize = 320;
const HEIGHT: usize = 170;
static CELLS_0: StaticCell<[Cell; WIDTH * HEIGHT]> = StaticCell::new();
static CELLS_1: StaticCell<[Cell; WIDTH * HEIGHT]> = StaticCell::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cell {
    Dead = 0,
    Alive = 1,
}

pub struct Universe {
    current: &'static mut [Cell],
    next: &'static mut [Cell],
}

impl Universe {
    pub fn init() -> Self {
        let rng = Rng::new();

        let cells_0 = CELLS_0.init_with(|| [Cell::Dead; WIDTH * HEIGHT]);
        let cells_1 = CELLS_1.init_with(|| [Cell::Dead; WIDTH * HEIGHT]);

        for cell in cells_0.iter_mut() {
            let random_value = rng.random();
            *cell = if random_value.is_multiple_of(2) {
                Cell::Alive
            } else {
                Cell::Dead
            };
        }

        Universe {
            current: cells_0,
            next: cells_1,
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
                count += self.current[idx] as u8;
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
                    (Cell::Alive, x) if x < 2 => Cell::Dead,
                    (Cell::Alive, 2) | (Cell::Alive, 3) => Cell::Alive,
                    (Cell::Alive, x) if x > 3 => Cell::Dead,
                    (Cell::Dead, 3) => Cell::Alive,
                    (otherwise, _) => otherwise,
                };

                self.next[idx] = next_cell;
            }
        }

        // current is next now
        core::mem::swap(&mut self.current, &mut self.next);
    }

    pub fn draw<D>(&self, target: &mut D) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = Rgb565>,
    {
        target.fill_contiguous(
            &target.bounding_box(),
            self.current.iter().map(|&cell| match cell {
                Cell::Alive => Rgb565::WHITE,
                Cell::Dead => Rgb565::BLACK,
            }),
        )
    }
}
