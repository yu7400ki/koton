//! The bounds of outlines.

use read_fonts::model::glyph::outline::PathSink;

/// The bounds of the outline that is drawn to it. The control points of its curves do not
/// count.
#[derive(Default)]
pub(super) struct Bounds {
    pen: [f32; 2],
    /// The least and the greatest `x` and `y`.
    sides: Option<([f32; 2], [f32; 2])>,
}

impl Bounds {
    /// Returns the least and the greatest `x` and `y`, or `None` for an empty outline.
    pub(super) fn sides(&self) -> Option<([f32; 2], [f32; 2])> {
        self.sides
    }

    fn include(&mut self, point: [f32; 2]) {
        let (least, greatest) = self.sides.get_or_insert((point, point));
        for axis in 0..2 {
            least[axis] = least[axis].min(point[axis]);
            greatest[axis] = greatest[axis].max(point[axis]);
        }
    }

    fn move_pen(&mut self, point: [f32; 2]) {
        self.include(point);
        self.pen = point;
    }
}

impl PathSink for Bounds {
    fn move_to(&mut self, x: f32, y: f32) {
        self.move_pen([x, y]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.move_pen([x, y]);
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        // The cubic curve of the same shape.
        let toward = |end: f32, control: f32| end + (control - end) * 2.0 / 3.0;
        let [start_x, start_y] = self.pen;
        self.curve_to(
            toward(start_x, cx0),
            toward(start_y, cy0),
            toward(x, cx0),
            toward(y, cy0),
            x,
            y,
        );
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let [start_x, start_y] = self.pen;
        let (along_x, along_y) = ([start_x, cx0, cx1, x], [start_y, cy0, cy1, y]);
        for t in turns(along_x).into_iter().chain(turns(along_y)) {
            if 0.0 < t && t < 1.0 {
                self.include([value(along_x, t), value(along_y, t)]);
            }
        }
        self.move_pen([x, y]);
    }

    fn close(&mut self) {}
}

/// Returns the places where the cubic curve of `points` can turn along one axis. They are not
/// numbers when it does not turn.
fn turns([p0, p1, p2, p3]: [f32; 4]) -> [f32; 2] {
    // The derivative is a multiple of a * t^2 + 2 * b * t + c.
    let a = p3 - p0 + 3.0 * (p1 - p2);
    let b = p0 - 2.0 * p1 + p2;
    let c = p1 - p0;
    // This form keeps its precision when `a` is close to 0.
    let q = -(b + (b * b - a * c).sqrt().copysign(b));
    [q / a, c / q]
}

/// Returns the value of the cubic curve of `points` at `t`.
fn value([p0, p1, p2, p3]: [f32; 4], t: f32) -> f32 {
    let s = 1.0 - t;
    s * s * s * p0 + 3.0 * s * s * t * p1 + 3.0 * s * t * t * p2 + t * t * t * p3
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_sides(bounds: &Bounds, least: [f32; 2], greatest: [f32; 2]) {
        let sides = bounds.sides().expect("the outline is not empty");
        for (side, expected) in [(sides.0, least), (sides.1, greatest)] {
            for axis in 0..2 {
                assert!((side[axis] - expected[axis]).abs() < 0.01, "{sides:?}");
            }
        }
    }

    #[test]
    fn curves_do_not_reach_their_control_points() {
        // Both curves reach three quarters of the way to their control points or half of it.
        let mut cubic = Bounds::default();
        cubic.move_to(0.0, 0.0);
        cubic.curve_to(0.0, 100.0, 100.0, 100.0, 100.0, 0.0);
        assert_sides(&cubic, [0.0, 0.0], [100.0, 75.0]);

        let mut quadratic = Bounds::default();
        quadratic.move_to(0.0, 0.0);
        quadratic.quad_to(-100.0, 50.0, 0.0, 100.0);
        assert_sides(&quadratic, [-50.0, 0.0], [0.0, 100.0]);
    }

    #[test]
    fn a_curve_can_turn_twice_along_an_axis() {
        let mut bounds = Bounds::default();
        bounds.move_to(0.0, 0.0);
        bounds.curve_to(100.0, 100.0, 200.0, -100.0, 300.0, 0.0);
        // The turns are at 1/2 ± √3/6, where the value is ±100√3/6.
        assert_sides(&bounds, [0.0, -28.8675], [300.0, 28.8675]);
    }

    #[test]
    fn straight_curves_have_the_bounds_of_their_ends() {
        let mut bounds = Bounds::default();
        bounds.move_to(10.0, 20.0);
        bounds.curve_to(20.0, 20.0, 30.0, 20.0, 40.0, 20.0);
        bounds.quad_to(40.0, 20.0, 40.0, 20.0);
        assert_sides(&bounds, [10.0, 20.0], [40.0, 20.0]);
        assert!(Bounds::default().sides().is_none());
    }
}
