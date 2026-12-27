//! Where the bar and the list go. Only sums, no Windows calls.

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// The nearest place that is fully inside `work`.
pub fn pull_back(at: (i32, i32), size: (i32, i32), work: Rect) -> (i32, i32) {
    let fit = |x: i32, size: i32, from: i32, to: i32| x.min(to - size).max(from);
    (fit(at.0, size.0, work.left, work.right), fit(at.1, size.1, work.top, work.bottom))
}

/// 4 pixels under the text cursor, or above it when there is no room.
pub fn list_at(caret: Rect, size: (i32, i32), work: Rect) -> (i32, i32) {
    let below = caret.bottom + 4;
    let y = if below + size.1 > work.bottom { caret.top - 4 - size.1 } else { below };
    pull_back((caret.left, y), size, work)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1040 };

    #[test]
    fn bar_comes_back_on_screen() {
        let size = (264, 36);
        assert_eq!(pull_back((5000, -900), size, WORK), (1656, 0));
        assert_eq!(pull_back((100, 200), size, WORK), (100, 200));
        assert_eq!(pull_back((-50, 1039), size, WORK), (0, 1004));
        let left_screen = Rect { left: -1280, top: 0, right: 0, bottom: 984 };
        assert_eq!(pull_back((-300, 5), size, left_screen), (-300, 5));
    }

    #[test]
    fn list_stays_on_screen() {
        let cursor = |left, top, right, bottom| Rect { left, top, right, bottom };
        assert_eq!(list_at(cursor(100, 100, 101, 120), (170, 200), WORK), (100, 124));
        // No room below: above the cursor.
        assert_eq!(list_at(cursor(1900, 1000, 1901, 1020), (170, 200), WORK), (1750, 796));
    }
}
