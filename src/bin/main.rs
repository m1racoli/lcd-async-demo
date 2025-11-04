#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]

use defmt::info;
use display_demo::conway::Universe;
use embassy_embedded_hal::shared_bus::asynch::spi::SpiDevice;
use embassy_executor::Spawner;
use embassy_sync::{blocking_mutex::raw::NoopRawMutex, mutex::Mutex};
use embassy_time::{Delay, Instant};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use esp_hal::{
    Async,
    clock::CpuClock,
    dma::{DmaRxBuf, DmaTxBuf},
    gpio::{Level, Output, OutputConfig},
    spi::{
        Mode,
        master::{Config, Spi, SpiDmaBus},
    },
    time::Rate,
    timer::timg::TimerGroup,
};
use lcd_async::{
    Builder,
    interface::SpiInterface,
    models::ST7789,
    options::{ColorInversion, Orientation, Rotation},
    raw_framebuf::RawFrameBuf,
};
use static_cell::StaticCell;
use {esp_backtrace as _, esp_println as _};

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

// Display
const DISPLAY_WIDTH: u16 = 170;
const DISPLAY_HEIGHT: u16 = 320;
const WIDTH: u16 = DISPLAY_HEIGHT;
const HEIGHT: u16 = DISPLAY_WIDTH;
const PIXEL_SIZE: usize = 2; // RGB565 = 2 bytes per pixel
const FRAME_SIZE: usize = (WIDTH as usize) * (HEIGHT as usize) * PIXEL_SIZE;

static FRAME_BUFFER: StaticCell<[u8; FRAME_SIZE]> = StaticCell::new();

#[esp_rtos::main]
async fn main(_spawner: Spawner) -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    let sw_interrupt =
        esp_hal::interrupt::software::SoftwareInterruptControl::new(peripherals.SW_INTERRUPT);
    esp_rtos::start(timg0.timer0, sw_interrupt.software_interrupt0);

    info!("Embassy initialized!");

    let din = peripherals.GPIO0; // DIN
    let clk = peripherals.GPIO1; // CLK
    let cs = peripherals.GPIO2; // CS
    let dc = peripherals.GPIO3; // DC
    let rst = peripherals.GPIO4; // RST

    // Create DMA buffers for SPI
    let (rx_buffer, rx_descriptors, tx_buffer, tx_descriptors) = esp_hal::dma_buffers!(4, 3 * 4096);
    let dma_rx_buf = DmaRxBuf::new(rx_descriptors, rx_buffer).unwrap();
    let dma_tx_buf = DmaTxBuf::new(tx_descriptors, tx_buffer).unwrap();

    let bus = Spi::new(
        peripherals.SPI2,
        Config::default()
            .with_frequency(Rate::from_mhz(40))
            .with_mode(Mode::_0),
    )
    .expect("Failed to construct SPI device")
    .with_sck(clk)
    .with_mosi(din)
    .with_dma(peripherals.DMA_CH0)
    .with_buffers(dma_rx_buf, dma_tx_buf)
    .into_async();
    let cs = Output::new(cs, Level::High, OutputConfig::default());
    let mut delay = Delay;

    static SPI_BUS: StaticCell<Mutex<NoopRawMutex, SpiDmaBus<'static, Async>>> = StaticCell::new();
    let spi_bus = Mutex::new(bus);
    let spi_bus = SPI_BUS.init(spi_bus);
    let spi_device = SpiDevice::new(spi_bus, cs);

    info!("SPI initialized!");

    let dc = Output::new(dc, Level::Low, OutputConfig::default());
    let rst = Output::new(rst, Level::Low, OutputConfig::default());
    let di = SpiInterface::new(spi_device, dc);

    let mut display = Builder::new(ST7789, di)
        .reset_pin(rst)
        .display_size(DISPLAY_WIDTH, DISPLAY_HEIGHT)
        .invert_colors(ColorInversion::Inverted)
        .orientation(Orientation::new().rotate(Rotation::Deg90))
        .display_offset(35, 0)
        .init(&mut delay)
        .await
        .expect("Failed to init display");

    info!("Display initialized!");

    let frame_buffer = FRAME_BUFFER.init_with(|| [0; FRAME_SIZE]);

    info!("Frame buffer initialized!");

    {
        let mut raw_fb =
            RawFrameBuf::<Rgb565, _>::new(frame_buffer.as_mut_slice(), WIDTH.into(), HEIGHT.into());

        raw_fb.clear(Rgb565::BLACK).unwrap();
    }
    display
        .show_raw_data(0, 0, WIDTH, HEIGHT, frame_buffer)
        .await
        .unwrap();

    let mut universe = Universe::init();
    universe
        .draw(&mut RawFrameBuf::<Rgb565, _>::new(
            frame_buffer.as_mut_slice(),
            WIDTH.into(),
            HEIGHT.into(),
        ))
        .unwrap();
    display
        .show_raw_data(0, 0, WIDTH, HEIGHT, frame_buffer)
        .await
        .unwrap();

    loop {
        let start = Instant::now();
        universe.tick();
        universe
            .draw(&mut RawFrameBuf::<Rgb565, _>::new(
                frame_buffer.as_mut_slice(),
                WIDTH.into(),
                HEIGHT.into(),
            ))
            .unwrap();
        display
            .show_raw_data(0, 0, WIDTH, HEIGHT, frame_buffer)
            .await
            .unwrap();
        let elapsed = Instant::now() - start;
        info!("Iteration took {} us", elapsed.as_micros());
    }
}
