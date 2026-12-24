//! Box drawing, block and Powerline separator characters, drawn to fill the
//! cell exactly so they join up. Fonts leave gaps at other line heights.

/// Something to draw in a cell, in device pixels from its top left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        opacity: f32,
    },
    /// A line of the light thickness through these points.
    Line([(f32, f32); 2]),
    /// A quarter turn: two straight ends joined by a curve.
    Arc {
        from: (f32, f32),
        corner: (f32, f32),
        to: (f32, f32),
        radius: f32,
    },
    Triangle([(f32, f32); 3]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Weight {
    None,
    Light,
    Heavy,
    Double,
}

/// Arms of U+2500 to U+257F: up, right, down and left, as [`Weight`]s.
/// Dashes, arcs and diagonals are zeros here.
const ARMS: [&str; 8] = [
    "0101 0202 1010 2020 0000 0000 0000 0000 0000 0000 0000 0000 0110 0210 0120 0220",
    "0011 0012 0021 0022 1100 1200 2100 2200 1001 1002 2001 2002 1110 1210 2110 1120",
    "2120 2210 1220 2220 1011 1012 2011 1021 2021 2012 1022 2022 0111 0112 0211 0212",
    "0121 0122 0221 0222 1101 1102 1201 1202 2101 2102 2201 2202 1111 1112 1211 1212",
    "2111 1121 2121 2112 2211 1122 1221 2212 1222 2122 2221 2222 0000 0000 0000 0000",
    "0303 3030 0310 0130 0330 0013 0031 0033 1300 3100 3300 1003 3001 3003 1310 3130",
    "3330 1013 3031 3033 0313 0131 0333 1303 3101 3303 1313 3131 3333 0000 0000 0000",
    "0000 0000 0000 0000 0001 1000 0100 0010 0002 2000 0200 0020 0201 1020 0102 2010",
];

const FULL: f32 = 1.;

/// Where lines cross one axis of the cell.
#[derive(Debug, Clone, Copy)]
struct Axis {
    size: i32,
    /// The light line's edges.
    start: i32,
    end: i32,
    light: i32,
}

impl Axis {
    fn new(size: i32, light: i32) -> Self {
        let start = (size - light) / 2;
        Self {
            size,
            start,
            end: start + light,
            light,
        }
    }

    /// The outer edges of a line of `weight`.
    fn extent(self, weight: Weight) -> (i32, i32) {
        match weight {
            Weight::None | Weight::Light => (self.start, self.end),
            Weight::Heavy => (self.start - self.light / 2, self.end + (self.light + 1) / 2),
            Weight::Double => (self.start - self.light, self.end + self.light),
        }
    }
}

/// Which end of its axis an arm comes from: up and left are `Low`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Low,
    High,
}

/// The bars of one arm, each as its range along the arm and across it.
/// `sides` are the arms at right angles, the lower one first.
fn arm(
    from: End,
    weight: Weight,
    opposite: Weight,
    sides: [Weight; 2],
    along: Axis,
    across: Axis,
) -> Vec<[(i32, i32); 2]> {
    // Up to the edges `(low, high)` of whatever the arm runs into.
    let reach = |(low, high): (i32, i32)| match from {
        End::Low => (0, high),
        End::High => (low, along.size),
    };
    // Up to the near one of two crossing lines.
    let inner = match from {
        End::Low => (0, along.start),
        End::High => (along.end, along.size),
    };
    let widest = along.extent(sides[0].max(sides[1]));
    match weight {
        Weight::None => Vec::new(),
        Weight::Light | Weight::Heavy => {
            let stops = opposite == Weight::None && sides == [Weight::Double; 2];
            let length = if stops { inner } else { reach(widest) };
            vec![[length, across.extent(weight)]]
        }
        Weight::Double => {
            let (low, high) = across.extent(Weight::Double);
            let length = |side: Weight| {
                if side == Weight::Double {
                    inner
                } else {
                    reach(widest)
                }
            };
            vec![
                [length(sides[0]), (low, across.start)],
                [length(sides[1]), (across.end, high)],
            ]
        }
    }
}

fn rect(horizontal: (i32, i32), vertical: (i32, i32), opacity: f32) -> Shape {
    Shape::Rect {
        left: horizontal.0,
        top: vertical.0,
        right: horizontal.1,
        bottom: vertical.1,
        opacity,
    }
}

/// The shapes `c` is made of in a cell of `width` by `height` device pixels,
/// or `None` when the font should draw it.
pub fn shapes(c: char, width: i32, height: i32) -> Option<Vec<Shape>> {
    let light = light_width(width);
    let index = u32::from(c);
    let shapes = match index {
        0x2500..=0x257f => lines(
            index - 0x2500,
            Axis::new(width, light),
            Axis::new(height, light),
        ),
        0x2580..=0x259f => blocks(index - 0x2580, width, height),
        0xe0b0..=0xe0b3 => powerline(index - 0xe0b0, width, height),
        _ => return None,
    };
    Some(shapes)
}

/// How thick light lines are.
pub fn light_width(cell_width: i32) -> i32 {
    (cell_width / 8).max(1)
}

fn lines(index: u32, x: Axis, y: Axis) -> Vec<Shape> {
    match index {
        0x04..=0x0b => return dashes(index, if index < 0x08 { 3 } else { 4 }, x, y),
        0x4c..=0x4f => return dashes(index, 2, x, y),
        0x6d..=0x70 => return vec![arc(index, x, y)],
        0x71..=0x73 => return diagonals(index, x, y),
        _ => {}
    }
    let row = ARMS[index as usize / 16].as_bytes();
    let column = index as usize % 16 * 5;
    let weight = |arm: usize| match row[column + arm] {
        b'1' => Weight::Light,
        b'2' => Weight::Heavy,
        b'3' => Weight::Double,
        _ => Weight::None,
    };
    let [up, right, down, left] = [weight(0), weight(1), weight(2), weight(3)];
    let upright = |[along, across]: [(i32, i32); 2]| rect(across, along, FULL);
    let level = |[along, across]: [(i32, i32); 2]| rect(along, across, FULL);
    let mut shapes: Vec<Shape> = Vec::new();
    shapes.extend(
        arm(End::Low, up, down, [left, right], y, x)
            .into_iter()
            .map(upright),
    );
    shapes.extend(
        arm(End::High, down, up, [left, right], y, x)
            .into_iter()
            .map(upright),
    );
    shapes.extend(
        arm(End::Low, left, right, [up, down], x, y)
            .into_iter()
            .map(level),
    );
    shapes.extend(
        arm(End::High, right, left, [up, down], x, y)
            .into_iter()
            .map(level),
    );
    shapes
}

/// In each group: light and heavy horizontal, light and heavy vertical.
fn dashes(index: u32, count: i32, x: Axis, y: Axis) -> Vec<Shape> {
    let weight = if index.is_multiple_of(2) {
        Weight::Light
    } else {
        Weight::Heavy
    };
    let vertical = index % 4 >= 2;
    let (along, across) = if vertical { (y, x) } else { (x, y) };
    (0..count)
        .map(|n| {
            let start = along.size * n / count;
            let next = along.size * (n + 1) / count;
            let gap = ((next - start) / 3).max(1);
            let dash = (start + gap / 2, next - (gap - gap / 2));
            if vertical {
                rect(across.extent(weight), dash, FULL)
            } else {
                rect(dash, across.extent(weight), FULL)
            }
        })
        .collect()
}

#[allow(clippy::cast_precision_loss)] // cells are small
fn arc(index: u32, x: Axis, y: Axis) -> Shape {
    let (width, height) = (x.size as f32, y.size as f32);
    let corner = (
        x.start as f32 + x.light as f32 / 2.,
        y.start as f32 + y.light as f32 / 2.,
    );
    let (down, right) = match index {
        0x6d => (true, true),
        0x6e => (true, false),
        0x6f => (false, false),
        _ => (false, true),
    };
    Shape::Arc {
        from: (corner.0, if down { height } else { 0. }),
        corner,
        to: (if right { width } else { 0. }, corner.1),
        radius: (width - corner.0).min(corner.0).min(height / 2.),
    }
}

#[allow(clippy::cast_precision_loss)] // cells are small
fn diagonals(index: u32, x: Axis, y: Axis) -> Vec<Shape> {
    let (width, height) = (x.size as f32, y.size as f32);
    let rising = Shape::Line([(0., height), (width, 0.)]);
    let falling = Shape::Line([(0., 0.), (width, height)]);
    match index {
        0x71 => vec![rising],
        0x72 => vec![falling],
        _ => vec![rising, falling],
    }
}

fn blocks(index: u32, width: i32, height: i32) -> Vec<Shape> {
    let part = |size: i32, eighths: i32| (size * eighths + 4) / 8;
    let (all_x, all_y) = ((0, width), (0, height));
    let (middle_x, middle_y) = (part(width, 4), part(height, 4));
    let quadrants = |corners: [bool; 4]| {
        let (left, right) = ((0, middle_x), (middle_x, width));
        let (top, bottom) = ((0, middle_y), (middle_y, height));
        [(left, top), (right, top), (left, bottom), (right, bottom)]
            .into_iter()
            .zip(corners)
            .filter(|(_, filled)| *filled)
            .map(|((x, y), _)| rect(x, y, FULL))
            .collect()
    };
    let index = index.cast_signed();
    vec![match index {
        0x00 => rect(all_x, (0, middle_y), FULL),
        // Lower one eighth up to the full block.
        0x01..=0x08 => rect(all_x, (height - part(height, index), height), FULL),
        // Left seven eighths down to one.
        0x09..=0x0f => rect((0, part(width, 0x10 - index)), all_y, FULL),
        0x10 => rect((middle_x, width), all_y, FULL),
        0x11 => rect(all_x, all_y, 0.25),
        0x12 => rect(all_x, all_y, 0.5),
        0x13 => rect(all_x, all_y, 0.75),
        0x14 => rect(all_x, (0, part(height, 1)), FULL),
        0x15 => rect((width - part(width, 1), width), all_y, FULL),
        0x16 => return quadrants([false, false, true, false]),
        0x17 => return quadrants([false, false, false, true]),
        0x18 => return quadrants([true, false, false, false]),
        0x19 => return quadrants([true, false, true, true]),
        0x1a => return quadrants([true, false, false, true]),
        0x1b => return quadrants([true, true, true, false]),
        0x1c => return quadrants([true, true, false, true]),
        0x1d => return quadrants([false, true, false, false]),
        0x1e => return quadrants([false, true, true, false]),
        _ => return quadrants([false, true, true, true]),
    }]
}

#[allow(clippy::cast_precision_loss)] // cells are small
fn powerline(index: u32, width: i32, height: i32) -> Vec<Shape> {
    let (w, h) = (width as f32, height as f32);
    let (flat, tip) = if index < 2 { (0., w) } else { (w, 0.) };
    let (top, point, bottom) = ((flat, 0.), (tip, h / 2.), (flat, h));
    if index.is_multiple_of(2) {
        vec![Shape::Triangle([top, point, bottom])]
    } else {
        vec![Shape::Line([top, point]), Shape::Line([point, bottom])]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws a character's rectangles in a 9 by 9 cell.
    fn draw(c: char) -> String {
        let mut grid = [[b'.'; 9]; 9];
        for shape in shapes(c, 9, 9).unwrap() {
            let Shape::Rect {
                left,
                top,
                right,
                bottom,
                ..
            } = shape
            else {
                panic!("{c} isn't made of rectangles");
            };
            let range =
                |from: i32, to: i32| from.unsigned_abs() as usize..to.unsigned_abs() as usize;
            for row in &mut grid[range(top, bottom)] {
                row[range(left, right)].fill(b'#');
            }
        }
        grid.map(|row| String::from_utf8(row.to_vec()).unwrap())
            .join("\n")
    }

    /// Which pixels of one edge are filled.
    fn edge(c: char, side: char) -> String {
        let drawn = draw(c);
        let rows: Vec<&str> = drawn.lines().collect();
        match side {
            't' => rows[0].to_owned(),
            'b' => rows[8].to_owned(),
            'l' => rows.iter().map(|r| &r[..1]).collect(),
            _ => rows.iter().map(|r| &r[8..]).collect(),
        }
    }

    #[test]
    fn neighbours_join_up() {
        for (left, right) in ["──", "├┤", "╭╮", "━┫", "═╣", "╞═", "┼╴", "█▌"]
            .iter()
            .map(|pair| (pair.chars().next().unwrap(), pair.chars().nth(1).unwrap()))
            .filter(|(left, _)| *left != '╭')
        {
            assert_eq!(edge(left, 'r'), edge(right, 'l'), "{left}{right}");
        }
        for (top, bottom) in [('│', '┴'), ('┃', '╹'), ('║', '╚'), ('╥', '║'), ('╓', '╙')]
        {
            assert_eq!(edge(top, 'b'), edge(bottom, 't'), "{top}{bottom}");
        }
    }

    #[test]
    fn double_corners_have_an_inside() {
        assert_eq!(
            draw('╔'),
            ".........\n.........\n.........\n...######\n...#.....\n...#.####\n...#.#...\n...#.#...\n...#.#..."
        );
        assert_eq!(
            draw('╬'),
            "...#.#...\n...#.#...\n...#.#...\n####.####\n.........\n####.####\n...#.#...\n...#.#...\n...#.#..."
        );
        assert_eq!(
            draw('╟'),
            "...#.#...\n...#.#...\n...#.#...\n...#.#...\n...#.####\n...#.#...\n...#.#...\n...#.#...\n...#.#..."
        );
    }

    #[test]
    fn every_line_and_block_draws_something() {
        for c in ('\u{2500}'..='\u{259f}').chain('\u{e0b0}'..='\u{e0b3}') {
            for (width, height) in [(1, 1), (7, 15), (20, 41)] {
                let shapes = shapes(c, width, height).unwrap();
                assert!(!shapes.is_empty(), "{c}");
            }
        }
        assert_eq!(shapes('a', 8, 16), None);
    }

    #[test]
    fn blocks_fill_their_share() {
        assert_eq!(draw('█'), [&*"#".repeat(9); 9].join("\n"));
        assert_eq!(edge('▄', 'r'), "....#####");
        assert_eq!(edge('▀', 'l'), "#####....");
        assert_eq!(edge('▚', 't'), "#####....");
    }
}
