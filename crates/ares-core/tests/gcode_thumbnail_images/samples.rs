pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

pub fn asymmetric() -> Frame {
    let (width, height) = (32, 24);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            pixels.extend_from_slice(&[
                ((x * 7 + y * 3) % 256) as u8,
                ((x * 3 + y * 11) % 256) as u8,
                ((x * y + 19) % 256) as u8,
                [0, 1, 127, 255][((x + y) % 4) as usize],
            ]);
        }
    }
    Frame {
        width,
        height,
        pixels,
    }
}
