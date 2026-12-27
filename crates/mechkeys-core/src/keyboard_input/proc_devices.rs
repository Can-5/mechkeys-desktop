//! Lists attached keyboards from `/proc/bus/input/devices`, which is readable
//! without any special permission.

pub struct Keyboard {
    pub name: String,
    /// Device node name, for example `event4`.
    pub node: String,
}

/// Keys that only a real typing keyboard has: Q, Enter, A, Z, Space.
const REQUIRED: [usize; 5] = [16, 28, 30, 44, 57];

pub fn list() -> Vec<Keyboard> {
    std::fs::read_to_string("/proc/bus/input/devices").map(|t| parse(&t)).unwrap_or_default()
}

fn parse(text: &str) -> Vec<Keyboard> {
    text.split("\n\n").filter_map(parse_block).collect()
}

fn parse_block(block: &str) -> Option<Keyboard> {
    let field = |prefix: &str| block.lines().find_map(|l| l.strip_prefix(prefix));
    let bits = field("B: KEY=")?;
    // Words are hexadecimal, most significant first, one machine word each.
    let words: Vec<u64> =
        bits.split_whitespace().rev().map(|w| u64::from_str_radix(w, 16)).collect::<Result<_, _>>().ok()?;
    let has = |key: usize| {
        let size = usize::BITS as usize;
        words.get(key / size).is_some_and(|w| w >> (key % size) & 1 == 1)
    };
    if !REQUIRED.iter().all(|k| has(*k)) {
        return None;
    }
    Some(Keyboard {
        name: field("N: Name=")?.trim_matches('"').to_string(),
        node: field("H: Handlers=")?.split_whitespace().find(|h| h.starts_with("event"))?.to_string(),
    })
}

#[cfg(all(test, target_pointer_width = "64"))]
mod tests {
    use super::*;

    #[test]
    fn keeps_keyboards_and_skips_buttons_and_mice() {
        let text = r#"I: Bus=0019 Vendor=0000 Product=0001 Version=0000
N: Name="Power Button"
H: Handlers=kbd event1 
B: EV=3
B: KEY=10000000000000 0

I: Bus=0011 Vendor=0001 Product=0001 Version=ab83
N: Name="AT Translated Set 2 keyboard"
H: Handlers=sysrq kbd leds event4 
B: EV=120013
B: KEY=402000000 3803078f800d001 feffffdfffefffff fffffffffffffffe

I: Bus=0003 Vendor=1532 Product=0099 Version=0111
N: Name="Some Mouse"
H: Handlers=mouse0 event5 
B: EV=17
B: KEY=1f0000 0 0 0 0
"#;
        let found = parse(text);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].name.as_str(), found[0].node.as_str()), ("AT Translated Set 2 keyboard", "event4"));
    }
}
