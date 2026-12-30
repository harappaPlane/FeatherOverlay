#![allow(dead_code)]

pub fn pixel(frame: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * width + x) * 4) as usize;
    [frame[i], frame[i + 1], frame[i + 2], frame[i + 3]]
}

pub fn changed_in(a: &[u8], b: &[u8], width: u32, rect: (u32, u32, u32, u32)) -> usize {
    let (rx, ry, rw, rh) = rect;
    let mut changed = 0usize;
    for y in ry..ry + rh {
        for x in rx..rx + rw {
            if pixel(a, width, x, y) != pixel(b, width, x, y) {
                changed += 1;
            }
        }
    }
    changed
}

pub fn changed_outside(
    a: &[u8],
    b: &[u8],
    width: u32,
    height: u32,
    rect: (u32, u32, u32, u32),
) -> usize {
    let (rx, ry, rw, rh) = rect;
    let mut changed = 0usize;
    for y in 0..height {
        for x in 0..width {
            let inside = x >= rx && x < rx + rw && y >= ry && y < ry + rh;
            if !inside && pixel(a, width, x, y) != pixel(b, width, x, y) {
                changed += 1;
            }
        }
    }
    changed
}

pub fn rect_has_visible(frame: &[u8], width: u32, rect: (u32, u32, u32, u32)) -> bool {
    let (rx, ry, rw, rh) = rect;
    (ry..ry + rh).any(|y| (rx..rx + rw).any(|x| pixel(frame, width, x, y)[3] > 0))
}

pub fn rect_is_transparent(frame: &[u8], width: u32, rect: (u32, u32, u32, u32)) -> bool {
    let (rx, ry, rw, rh) = rect;
    (ry..ry + rh).all(|y| (rx..rx + rw).all(|x| pixel(frame, width, x, y)[3] == 0))
}

pub fn frame_is_clear(frame: &[u8]) -> bool {
    frame
        .as_chunks::<4>()
        .0
        .iter()
        .all(|px| *px == [0, 0, 0, 0])
}
