//! Physical keyboard geometry, in key units, keyed by evdev code.

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Key {
    pub code: u16,
    pub label: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Layout {
    pub id: &'static str,
    pub name: &'static str,
    pub width: f32,
    pub height: f32,
    pub keys: Vec<Key>,
}

pub const IDS: [&str; 5] = ["full", "tkl", "75", "65", "60"];

/// One entry in a row: a gap, or a key with its width.
enum Cell {
    Gap(f32),
    K(u16, &'static str, f32),
}
use Cell::{Gap, K};

const fn k(code: u16, label: &'static str) -> Cell {
    K(code, label, 1.0)
}

fn row(keys: &mut Vec<Key>, x: f32, y: f32, cells: &[Cell]) {
    let mut x = x;
    for c in cells {
        match *c {
            Gap(w) => x += w,
            K(code, label, w) => {
                keys.push(Key { code, label, x, y, w, h: 1.0 });
                x += w;
            }
        }
    }
}

fn digits(keys: &mut Vec<Key>, y: f32, first: Cell) {
    row(keys, 0.0, y, &[
        first, k(2, "1"), k(3, "2"), k(4, "3"), k(5, "4"), k(6, "5"), k(7, "6"), k(8, "7"),
        k(9, "8"), k(10, "9"), k(11, "0"), k(12, "-"), k(13, "="), K(14, "Backspace", 2.0),
    ]);
}

/// The three letter rows, identical on every layout.
fn letters(keys: &mut Vec<Key>, y: f32, right_shift: f32) {
    row(keys, 0.0, y, &[
        K(15, "Tab", 1.5), k(16, "Q"), k(17, "W"), k(18, "E"), k(19, "R"), k(20, "T"), k(21, "Y"),
        k(22, "U"), k(23, "I"), k(24, "O"), k(25, "P"), k(26, "["), k(27, "]"), K(43, "\\", 1.5),
    ]);
    row(keys, 0.0, y + 1.0, &[
        K(58, "Caps", 1.75), k(30, "A"), k(31, "S"), k(32, "D"), k(33, "F"), k(34, "G"), k(35, "H"),
        k(36, "J"), k(37, "K"), k(38, "L"), k(39, ";"), k(40, "'"), K(28, "Enter", 2.25),
    ]);
    row(keys, 0.0, y + 2.0, &[
        K(42, "Shift", 2.25), k(44, "Z"), k(45, "X"), k(46, "C"), k(47, "V"), k(48, "B"), k(49, "N"),
        k(50, "M"), k(51, ","), k(52, "."), k(53, "/"), K(54, "Shift", right_shift),
    ]);
}

fn bottom_standard(keys: &mut Vec<Key>, y: f32) {
    row(keys, 0.0, y, &[
        K(29, "Ctrl", 1.25), K(125, "Super", 1.25), K(56, "Alt", 1.25), K(57, "", 6.25),
        K(100, "Alt", 1.25), K(126, "Super", 1.25), K(127, "Menu", 1.25), K(97, "Ctrl", 1.25),
    ]);
}

fn bottom_compact(keys: &mut Vec<Key>, y: f32) {
    row(keys, 0.0, y, &[
        K(29, "Ctrl", 1.25), K(125, "Super", 1.25), K(56, "Alt", 1.25), K(57, "", 6.25),
        k(100, "Alt"), k(464, "Fn"), k(97, "Ctrl"), k(105, "←"), k(108, "↓"), k(106, "→"),
    ]);
}

fn function_row(keys: &mut Vec<Key>, group_gap: f32) {
    let first_gap = if group_gap > 0.0 { 1.0 } else { 0.0 };
    row(keys, 0.0, 0.0, &[
        k(1, "Esc"), Gap(first_gap), k(59, "F1"), k(60, "F2"), k(61, "F3"), k(62, "F4"),
        Gap(group_gap), k(63, "F5"), k(64, "F6"), k(65, "F7"), k(66, "F8"), Gap(group_gap),
        k(67, "F9"), k(68, "F10"), k(87, "F11"), k(88, "F12"),
    ]);
}

fn tkl(keys: &mut Vec<Key>) {
    function_row(keys, 0.5);
    digits(keys, 1.25, k(41, "`"));
    letters(keys, 2.25, 2.75);
    bottom_standard(keys, 5.25);
    row(keys, 15.25, 0.0, &[k(99, "PrtSc"), k(70, "ScrLk"), k(119, "Pause")]);
    row(keys, 15.25, 1.25, &[k(110, "Ins"), k(102, "Home"), k(104, "PgUp")]);
    row(keys, 15.25, 2.25, &[k(111, "Del"), k(107, "End"), k(109, "PgDn")]);
    row(keys, 16.25, 4.25, &[k(103, "↑")]);
    row(keys, 15.25, 5.25, &[k(105, "←"), k(108, "↓"), k(106, "→")]);
}

pub fn build(id: &str) -> Option<Layout> {
    let mut keys = Vec::with_capacity(104);
    let (id, name) = match id {
        "full" => {
            tkl(&mut keys);
            let x = 18.5;
            row(&mut keys, x, 1.25, &[k(69, "Num"), k(98, "/"), k(55, "*"), k(74, "-")]);
            row(&mut keys, x, 2.25, &[k(71, "7"), k(72, "8"), k(73, "9")]);
            row(&mut keys, x, 3.25, &[k(75, "4"), k(76, "5"), k(77, "6")]);
            row(&mut keys, x, 4.25, &[k(79, "1"), k(80, "2"), k(81, "3")]);
            row(&mut keys, x, 5.25, &[K(82, "0", 2.0), k(83, ".")]);
            keys.push(Key { code: 78, label: "+", x: x + 3.0, y: 2.25, w: 1.0, h: 2.0 });
            keys.push(Key { code: 96, label: "Enter", x: x + 3.0, y: 4.25, w: 1.0, h: 2.0 });
            ("full", "Full size")
        }
        "tkl" => {
            tkl(&mut keys);
            ("tkl", "Tenkeyless")
        }
        "75" => {
            function_row(&mut keys, 0.0);
            row(&mut keys, 13.0, 0.0, &[k(99, "PrtSc"), k(110, "Ins"), k(111, "Del")]);
            digits(&mut keys, 1.0, k(41, "`"));
            letters(&mut keys, 2.0, 1.75);
            bottom_compact(&mut keys, 5.0);
            for (i, (code, label)) in
                [(102, "Home"), (104, "PgUp"), (109, "PgDn"), (107, "End")].into_iter().enumerate()
            {
                keys.push(Key { code, label, x: 15.0, y: 1.0 + i as f32, w: 1.0, h: 1.0 });
            }
            row(&mut keys, 14.0, 4.0, &[k(103, "↑")]);
            ("75", "75%")
        }
        "65" => {
            digits(&mut keys, 0.0, k(1, "Esc"));
            letters(&mut keys, 1.0, 1.75);
            bottom_compact(&mut keys, 4.0);
            for (i, (code, label)) in
                [(111, "Del"), (104, "PgUp"), (109, "PgDn"), (107, "End")].into_iter().enumerate()
            {
                keys.push(Key { code, label, x: 15.0, y: i as f32, w: 1.0, h: 1.0 });
            }
            row(&mut keys, 14.0, 3.0, &[k(103, "↑")]);
            ("65", "65%")
        }
        "60" => {
            digits(&mut keys, 0.0, k(1, "Esc"));
            letters(&mut keys, 1.0, 2.75);
            bottom_standard(&mut keys, 4.0);
            ("60", "60%")
        }
        _ => return None,
    };
    let width = keys.iter().fold(0.0, |m: f32, k| m.max(k.x + k.w));
    let height = keys.iter().fold(0.0, |m: f32, k| m.max(k.y + k.h));
    Some(Layout { id, name, width, height, keys })
}

/// Horizontal position of every key on a full-size board, from -1 to 1.
/// Used for subtle stereo placement; unknown keys sit in the centre.
pub fn pan_table() -> [f32; 256] {
    let mut table = [0.0; 256];
    let full = build("full").expect("built-in layout");
    for k in &full.keys {
        if let Some(p) = table.get_mut(k.code as usize) {
            *p = (k.x + k.w / 2.0) / full.width * 2.0 - 1.0;
        }
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_have_expected_sizes_and_no_duplicates_or_overlaps() {
        for (id, count) in [("full", 104), ("tkl", 87), ("75", 84), ("65", 68), ("60", 61)] {
            let l = build(id).unwrap();
            assert_eq!(l.keys.len(), count, "{id}");
            for (i, a) in l.keys.iter().enumerate() {
                for b in &l.keys[i + 1..] {
                    assert_ne!(a.code, b.code, "{id}: {} twice", a.label);
                    let apart = a.x + a.w <= b.x + 1e-3
                        || b.x + b.w <= a.x + 1e-3
                        || a.y + a.h <= b.y + 1e-3
                        || b.y + b.h <= a.y + 1e-3;
                    assert!(apart, "{id}: {} overlaps {}", a.label, b.label);
                }
            }
        }
    }

    #[test]
    fn pan_runs_left_to_right() {
        let p = pan_table();
        assert!(p[1] < -0.9 && p[96] > 0.9 && p[30] < p[38]);
    }
}
