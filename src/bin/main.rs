#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]

use defmt::info;
use embassy_executor::Spawner;
use embedded_graphics::{
    Drawable,
    mono_font::{MonoTextStyleBuilder, ascii::FONT_10X20},
    pixelcolor::Rgb565,
    prelude::*,
    text::{Alignment, Baseline, Text, TextStyleBuilder},
};
use embedded_hal_bus::spi::ExclusiveDevice;
use esp_hal::{
    clock::CpuClock,
    delay::Delay,
    gpio::{Level, Output, OutputConfig},
    spi::master::{Config, Spi},
    time::Rate,
    timer::timg::TimerGroup,
};
use mipidsi::{
    Builder, TestImage,
    interface::SpiInterface,
    models::ST7789,
    options::{ColorInversion, Orientation, Rotation},
};
use {esp_backtrace as _, esp_println as _};

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

// Display
const W: i32 = 240;
const H: i32 = 320;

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

    let bus = Spi::new(
        peripherals.SPI2,
        Config::default().with_frequency(Rate::from_mhz(40)),
    )
    .expect("Failed to construct SPI device")
    .with_sck(clk)
    .with_mosi(din);
    let cs = Output::new(cs, Level::High, OutputConfig::default());
    let mut delay = Delay::default();
    let spi = ExclusiveDevice::new(bus, cs, delay).unwrap();

    info!("SPI initialized!");

    let mut buffer = [0_u8; 4096];
    let dc = Output::new(dc, Level::Low, OutputConfig::default());
    let rst = Output::new(rst, Level::Low, OutputConfig::default());
    let di = SpiInterface::new(spi, dc, &mut buffer);

    let mut display = Builder::new(ST7789, di)
        .reset_pin(rst)
        .display_size(W as u16, H as u16)
        .invert_colors(ColorInversion::Inverted)
        .orientation(Orientation::new().rotate(Rotation::Deg90))
        .init(&mut delay)
        .expect("Failed to init display");

    info!("Display initialized!");

    display.clear(Rgb565::RED).unwrap();

    delay.delay_millis(1_000);

    display.clear(Rgb565::BLACK).unwrap();

    delay.delay_millis(1_000);

    let character_style = MonoTextStyleBuilder::new()
        .font(&FONT_10X20)
        .text_color(Rgb565::GREEN)
        .reset_background_color()
        .build();
    let text_style = TextStyleBuilder::new()
        .alignment(Alignment::Center)
        .baseline(Baseline::Middle)
        .build();
    Text::with_text_style(
        "Hello World",
        Point::new(H / 2, W / 2),
        character_style,
        text_style,
    )
    .draw(&mut display)
    .unwrap();

    delay.delay_millis(1_000);

    TestImage::new().draw(&mut display).unwrap();

    delay.delay_millis(5_000);

    display.clear(Rgb565::BLACK).unwrap();

    info!("Done");

    loop {
        delay.delay_millis(1_000);
    }
}
