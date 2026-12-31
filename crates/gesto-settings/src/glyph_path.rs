//! A gesture as one line, for the pictures of the tutorial. Coordinates lie between 0 and 1.

use gesto_core::Direction;

/// How far the line steps aside before it goes back the way it came, so that both stay visible.
const ASIDE: f32 = 0.25;

/// The corners of the line, from its start to its tip.
pub fn path(directions: &[Direction]) -> Vec<[f32; 2]> {
    let mut at = [0.0_f32, 0.0];
    let mut points = vec![at];
    let mut last: Option<Direction> = None;
    for &direction in directions {
        let [x, y] = step(direction);
        if let Some(last) = last
            && step(last) == [-x, -y]
        {
            at = [at[0] + y.abs() * ASIDE, at[1] + x.abs() * ASIDE];
            points.push(at);
        }
        at = [at[0] + x, at[1] + y];
        points.push(at);
        last = Some(direction);
    }
    fit(points)
}

/// The part of the line that is drawn once `fraction` of its length is.
pub fn partial(points: &[[f32; 2]], fraction: f32) -> Vec<[f32; 2]> {
    let length = |pair: &[[f32; 2]]| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
    let mut left = points.windows(2).map(length).sum::<f32>() * fraction.clamp(0.0, 1.0);
    let mut drawn: Vec<[f32; 2]> = points.first().copied().into_iter().collect();
    for pair in points.windows(2) {
        let whole = length(pair);
        if left >= whole {
            drawn.push(pair[1]);
            left -= whole;
            continue;
        }
        if left > 0.0 {
            let part = left / whole;
            drawn.push([
                pair[0][0] + (pair[1][0] - pair[0][0]) * part,
                pair[0][1] + (pair[1][1] - pair[0][1]) * part,
            ]);
        }
        break;
    }
    drawn
}

fn step(direction: Direction) -> [f32; 2] {
    match direction {
        Direction::Up => [0.0, -1.0],
        Direction::Down => [0.0, 1.0],
        Direction::Left => [-1.0, 0.0],
        Direction::Right => [1.0, 0.0],
    }
}

/// Scales the line into the unit square without distorting it, and centers it there.
fn fit(mut points: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    let mut low = [f32::MAX; 2];
    let mut high = [f32::MIN; 2];
    for &[x, y] in &points {
        low = [low[0].min(x), low[1].min(y)];
        high = [high[0].max(x), high[1].max(y)];
    }
    let size = (high[0] - low[0]).max(high[1] - low[1]).max(1.0);
    let center = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];
    for point in &mut points {
        *point = [
            0.5 + (point[0] - center[0]) / size,
            0.5 + (point[1] - center[1]) / size,
        ];
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;
    use gesto_core::Direction::{Down, Left, Right, Up};

    #[test]
    fn one_direction_crosses_the_square() {
        assert_eq!(path(&[Right]), [[0.0, 0.5], [1.0, 0.5]]);
        assert_eq!(path(&[Up]), [[0.5, 1.0], [0.5, 0.0]]);
    }

    #[test]
    fn several_directions_are_one_line() {
        assert_eq!(path(&[Up, Left]), [[1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
    }

    #[test]
    fn the_way_back_lies_beside_the_way_there() {
        let points = path(&[Down, Up]);

        assert_eq!(points.len(), 4);
        assert!(points[2][0] > points[0][0]);
    }

    #[test]
    fn the_way_back_of_a_level_line_lies_below() {
        let points = path(&[Left, Right]);

        assert!(points[2][1] > points[0][1]);
        assert!(points.iter().flatten().all(|at| (0.0..=1.0).contains(at)));
    }

    #[test]
    fn a_part_of_the_line_follows_its_corners() {
        let line = path(&[Up, Left]);

        assert_eq!(partial(&line, 0.0), [[1.0, 1.0]]);
        assert_eq!(partial(&line, 0.25), [[1.0, 1.0], [1.0, 0.5]]);
        assert_eq!(partial(&line, 0.75), [[1.0, 1.0], [1.0, 0.0], [0.5, 0.0]]);
        assert_eq!(partial(&line, 1.0), line);
    }
}
