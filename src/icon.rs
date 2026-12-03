//! Icon tray vẽ bằng code (chấm tròn đổi màu theo mức), khỏi phải kèm file ảnh.

use bloatwatch_core::monitor::Level;
use tray_icon::Icon;

const SIZE: u32 = 32;

pub fn for_level(level: Level) -> Icon {
    let (r, g, b) = match level {
        Level::Ok => (52, 199, 89),
        Level::Warn => (255, 179, 0),
        Level::Alert => (255, 59, 48),
    };
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let c = (SIZE as f32 - 1.0) / 2.0;
    let radius = SIZE as f32 * 0.36;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let d = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt();
            // khử răng cưa 1px ở viền
            let alpha = (radius + 0.5 - d).clamp(0.0, 1.0);
            rgba.extend_from_slice(&[r, g, b, (alpha * 255.0) as u8]);
        }
    }
    Icon::from_rgba(rgba, SIZE, SIZE).expect("icon hợp lệ")
}
