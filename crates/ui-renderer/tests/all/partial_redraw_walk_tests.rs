#[path = "partial_redraw_walk/mod.rs"]
mod partial_redraw_walk;

use ui_renderer::DirtyRect;

/// Simple deterministic 64-bit LCG for reproducible renderer walks.
pub(crate) struct Lcg(u64);

impl Lcg {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub(crate) fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 32) as usize) % n
    }

    pub(crate) fn bool(&mut self) -> bool {
        self.below(2) == 1
    }

    pub(crate) fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }
}

/// Counts pixels differing between `a` and `b` outside `dirty`.
pub(crate) fn changed_outside(a: &[u8], b: &[u8], w: u32, h: u32, dirty: DirtyRect) -> usize {
    let mut changed = 0usize;
    for y in 0..h {
        for x in 0..w {
            let inside = x >= dirty.x
                && x < dirty.x + dirty.width
                && y >= dirty.y
                && y < dirty.y + dirty.height;
            let i = ((y * w + x) * 4) as usize;
            if !inside && a[i..i + 4] != b[i..i + 4] {
                changed += 1;
            }
        }
    }
    changed
}
