/// A half-open rectangle in screen pixels: `right` and `bottom` are not part of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelRect {
    /// First column.
    pub left: i32,
    /// First row.
    pub top: i32,
    /// Column after the last one.
    pub right: i32,
    /// Row after the last one.
    pub bottom: i32,
}

impl PixelRect {
    /// Number of columns, negative for a rectangle that is inside out.
    pub fn width(&self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    /// Number of rows, negative for a rectangle that is inside out.
    pub fn height(&self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }

    /// Whether the rectangle holds no pixel.
    pub fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    /// Whether every pixel of `other` is part of this rectangle.
    pub fn contains(&self, other: &Self) -> bool {
        other.is_empty()
            || (self.left <= other.left
                && self.top <= other.top
                && self.right >= other.right
                && self.bottom >= other.bottom)
    }

    /// The smallest rectangle that holds both.
    pub fn union(&self, other: &Self) -> Self {
        if other.is_empty() {
            return *self;
        }
        if self.is_empty() {
            return *other;
        }
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    /// The pixels both hold, an empty rectangle if there is none.
    pub fn intersection(&self, other: &Self) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> PixelRect {
        PixelRect {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn size_and_emptiness_follow_the_edges() {
        let area = rect(-10, 5, 30, 25);

        assert_eq!((area.width(), area.height()), (40, 20));
        assert!(!area.is_empty());
        assert!(rect(3, 0, 3, 5).is_empty());
        assert!(rect(0, 5, 5, 4).is_empty());
    }

    #[test]
    fn huge_rectangles_do_not_overflow() {
        let all = rect(i32::MIN, i32::MIN, i32::MAX, i32::MAX);

        assert_eq!((all.width(), all.height()), (i32::MAX, i32::MAX));
    }

    #[test]
    fn union_and_intersection_ignore_empty_rectangles() {
        let area = rect(0, 0, 10, 10);
        let other = rect(5, -5, 20, 5);
        let empty = rect(100, 100, 100, 100);

        assert_eq!(area.union(&other), rect(0, -5, 20, 10));
        assert_eq!(area.union(&empty), area);
        assert_eq!(empty.union(&area), area);
        assert_eq!(area.intersection(&other), rect(5, 0, 10, 5));
        assert!(area.intersection(&empty).is_empty());
        assert!(area.intersection(&rect(10, 0, 20, 10)).is_empty());
    }

    #[test]
    fn containment_includes_the_edges() {
        let area = rect(0, 0, 10, 10);

        assert!(area.contains(&area));
        assert!(area.contains(&rect(2, 2, 2, 2)));
        assert!(area.contains(&rect(50, 50, 40, 40)));
        assert!(!area.contains(&rect(0, 0, 11, 10)));
        assert!(!area.contains(&rect(-1, 0, 10, 10)));
    }
}
