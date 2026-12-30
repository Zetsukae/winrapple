//! The long Apple calculator: six columns of functions beside the plain keys. Each key types what the field understands.
use super::num::RADIANS;
use std::{cell::Cell, hash::{BuildHasher, Hasher}};

pub(super) const FIRST: usize = 300; // control ids
pub(super) const MC: usize = FIRST + 2;
pub(super) const MR: usize = FIRST + 5;
const SECOND: usize = 6;
const RAND: usize = 24;
const ANGLE: usize = 29;

thread_local!(static SHIFTED: Cell<bool> = const { Cell::new(false) }); // the key "2nd" is down

/// (what stands on the key, what it types), from the left, row by row.
const KEYS: [(&str, &str); 30] = [
    ("(", "("), (")", ")"), ("mc", "MC"), ("m+", "M+"), ("m−", "M−"), ("mr", "MR"),
    ("2ⁿᵈ", ""), ("x²", "^2"), ("x³", "^3"), ("xʸ", "^"), ("eˣ", "exp"), ("10ˣ", "10^("),
    ("¹⁄ₓ", "^-1"), ("²√x", "sqrt"), ("³√x", "cbrt"), ("ʸ√x", "^(1/"), ("ln", "ln"), ("log₁₀", "log"),
    ("x!", "!"), ("sin", "sin"), ("cos", "cos"), ("tan", "tan"), ("e", "e"), ("EE", "EE"),
    ("Rand", ""), ("sinh", "sinh"), ("cosh", "cosh"), ("tanh", "tanh"), ("π", "π"), ("Rad", ""),
];
/// What the key "2nd" makes of some of them.
const OTHERS: [(usize, &str, &str); 8] = [
    (11, "2ˣ", "2^("), (17, "log₂", "lb"), (19, "sin⁻¹", "asin"), (20, "cos⁻¹", "acos"), (21, "tan⁻¹", "atan"),
    (25, "sinh⁻¹", "asinh"), (26, "cosh⁻¹", "acosh"), (27, "tanh⁻¹", "atanh"),
];

fn key(i: usize) -> (&'static str, &'static str) {
    OTHERS.iter().find(|o| SHIFTED.get() && o.0 == i).map_or(KEYS[i], |o| (o.1, o.2))
}

pub(super) fn label(i: usize) -> &'static str {
    // the key offers the other unit
    if i == ANGLE && RADIANS.get() { "Deg" } else { key(i).0 }
}

pub(super) fn shifted(i: usize) -> bool {
    i == SECOND && SHIFTED.get()
}

/// The key `i` was pressed: what to type, or None when only the labels changed.
pub(super) fn press(i: usize) -> Option<String> {
    match i {
        SECOND => SHIFTED.set(!SHIFTED.get()),
        ANGLE => RADIANS.set(!RADIANS.get()),
        RAND => {
            let bits = std::hash::RandomState::new().build_hasher().finish() >> 11;
            return Some(format!("{:.12}", bits as f64 / (1u64 << 53) as f64));
        }
        _ => return Some(key(i).1.to_string()),
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{super::{eval::{calc_with, clean}, ui::Mode}, *};

    #[test]
    fn what_the_keys_type_is_understood() {
        let typed = |i: usize| match press(i).unwrap() {
            k if k == "EE" => "E".to_string(),
            k if k.chars().all(char::is_alphabetic) && !matches!(k.as_str(), "e" | "π") => k + "(",
            k => k,
        };
        for (shift, before, i, after, want) in [(false, "5", 7, "", "25"), (false, "2", 8, "", "8"), (false, "4", 12, "", "0.25"), (false, "", 13, "9", "3"), (false, "", 14, "-27", "-3"),
            (false, "81", 15, "4", "3"), (false, "", 11, "3", "1000"), (false, "4", 18, "", "24"), (false, "2", 23, "3", "2000"), (false, "", 25, "0", "0"), (false, "", 26, "0", "1"),
            (false, "", 17, "1000", "3"), (true, "", 11, "5", "32"), (true, "", 17, "8", "3"), (true, "", 19, "1", "90"), (true, "", 25, "0", "0"), (true, "", 26, "1", "0"), (true, "", 27, "0", "0")] {
            SHIFTED.set(shift);
            let s = format!("{before}{}{after}", typed(i));
            assert_eq!(clean(&s, Mode::Scientific), s);
            assert_eq!(calc_with(&s, false).map(|n| n.show()).as_deref(), Some(want), "{s}");
        }
        SHIFTED.set(false);
        assert!((0.0..1.0).contains(&press(RAND).unwrap().parse::<f64>().unwrap()));
        assert_eq!((press(SECOND), label(19), shifted(SECOND)), (None, "sin⁻¹", true));
    }
}
