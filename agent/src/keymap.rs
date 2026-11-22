//! HID usage (page 0x07) → Linux `input-event-codes` / X11 keysym mappings.
//!
//! The phone sends `Key { usage }` using HID keyboard usages; each backend
//! converts them to whatever the OS expects. Layout assumptions: US QWERTY.

/// HID keyboard usage → Linux `KEY_*` code (`input-event-codes.h`).
pub fn linux_keycode(usage: u16) -> Option<u16> {
    let code = match usage {
        0x04..=0x1D => [30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16,
            19, 31, 20, 22, 47, 17, 45, 21, 44][(usage - 0x04) as usize],
        0x1E..=0x26 => 2 + (usage - 0x1E), // 1..9
        0x27 => 11,                        // 0
        0x28 => 28,                        // Enter
        0x29 => 1,                         // Esc
        0x2A => 14,                        // Backspace
        0x2B => 15,                        // Tab
        0x2C => 57,                        // Space
        0x2D => 12,                        // -
        0x2E => 13,                        // =
        0x2F => 26,                        // [
        0x30 => 27,                        // ]
        0x31 => 43,                        // backslash
        0x33 => 39,                        // ;
        0x34 => 40,                        // '
        0x35 => 41,                        // `
        0x36 => 51,                        // ,
        0x37 => 52,                        // .
        0x38 => 53,                        // /
        0x39 => 58,                        // CapsLock
        0x3A..=0x44 => 59 + (usage - 0x3A), // F1..F10
        0x45 => 87,                        // F11
        0x46 => 88,                        // F12
        0x49 => 110,                       // Insert
        0x4A => 102,                       // Home
        0x4B => 104,                       // PageUp
        0x4C => 111,                       // Delete
        0x4D => 107,                       // End
        0x4E => 109,                       // PageDown
        0x4F => 106,                       // Right
        0x50 => 105,                       // Left
        0x51 => 108,                       // Down
        0x52 => 103,                       // Up
        0xE0 => 29,                        // LeftCtrl
        0xE1 => 42,                        // LeftShift
        0xE2 => 56,                        // LeftAlt
        0xE3 => 125,                       // LeftMeta
        0xE4 => 97,                        // RightCtrl
        0xE5 => 54,                        // RightShift
        0xE6 => 100,                       // RightAlt
        0xE7 => 126,                       // RightMeta
        _ => return None,
    };
    Some(code)
}

/// Modifier bit → Linux keycode, in the protocol's bit order.
pub const LINUX_MODIFIERS: [(u8, u16); 4] = [(0b0001, 29), (0b0010, 42), (0b0100, 56), (0b1000, 125)];

/// HID keyboard usage → X11 keysym.
pub fn x11_keysym(usage: u16) -> Option<u64> {
    let sym = match usage {
        0x04..=0x1D => 0x61 + (usage - 0x04) as u64, // a..z
        0x1E..=0x26 => 0x31 + (usage - 0x1E) as u64, // 1..9
        0x27 => 0x30,                                // 0
        0x28 => 0xff0d,                              // Return
        0x29 => 0xff1b,                              // Escape
        0x2A => 0xff08,                              // BackSpace
        0x2B => 0xff09,                              // Tab
        0x2C => 0x20,                                // space
        0x2D => 0x2d,                                // minus
        0x2E => 0x3d,                                // equal
        0x2F => 0x5b,                                // bracketleft
        0x30 => 0x5d,                                // bracketright
        0x31 => 0x5c,                                // backslash
        0x33 => 0x3b,                                // semicolon
        0x34 => 0x27,                                // apostrophe
        0x35 => 0x60,                                // grave
        0x36 => 0x2c,                                // comma
        0x37 => 0x2e,                                // period
        0x38 => 0x2f,                                // slash
        0x39 => 0xffe5,                              // Caps_Lock
        0x3A..=0x44 => 0xffbe + (usage - 0x3A) as u64, // F1..F10
        0x45 => 0xffc8,                              // F11
        0x46 => 0xffc9,                              // F12
        0x49 => 0xff63,                              // Insert
        0x4A => 0xff50,                              // Home
        0x4B => 0xff55,                              // Page_Up
        0x4C => 0xffff,                              // Delete
        0x4D => 0xff57,                              // End
        0x4E => 0xff56,                              // Page_Down
        0x4F => 0xff53,                              // Right
        0x50 => 0xff51,                              // Left
        0x51 => 0xff54,                              // Down
        0x52 => 0xff52,                              // Up
        0xE0 => 0xffe3,                              // Control_L
        0xE1 => 0xffe1,                              // Shift_L
        0xE2 => 0xffe9,                              // Alt_L
        0xE3 => 0xffeb,                              // Super_L
        0xE4 => 0xffe4,                              // Control_R
        0xE5 => 0xffe2,                              // Shift_R
        0xE6 => 0xffea,                              // Alt_R
        0xE7 => 0xffec,                              // Super_R
        _ => return None,
    };
    Some(sym)
}

/// Modifier bit → X11 keysym.
pub const X11_MODIFIERS: [(u8, u64); 4] = [
    (0b0001, 0xffe3),
    (0b0010, 0xffe1),
    (0b0100, 0xffe9),
    (0b1000, 0xffeb),
];

/// US-QWERTY character → (HID usage, needs shift).
pub fn char_to_hid(c: char) -> Option<(u16, bool)> {
    let (usage, shift) = match c {
        'a'..='z' => (0x04 + (c as u16 - 'a' as u16), false),
        'A'..='Z' => (0x04 + (c as u16 - 'A' as u16), true),
        '1'..='9' => (0x1E + (c as u16 - '1' as u16), false),
        '0' => (0x27, false),
        ' ' => (0x2C, false),
        '\n' => (0x28, false),
        '\t' => (0x2B, false),
        '-' => (0x2D, false),
        '_' => (0x2D, true),
        '=' => (0x2E, false),
        '+' => (0x2E, true),
        '[' => (0x2F, false),
        '{' => (0x2F, true),
        ']' => (0x30, false),
        '}' => (0x30, true),
        '\\' => (0x31, false),
        '|' => (0x31, true),
        ';' => (0x33, false),
        ':' => (0x33, true),
        '\'' => (0x34, false),
        '"' => (0x34, true),
        '`' => (0x35, false),
        '~' => (0x35, true),
        ',' => (0x36, false),
        '<' => (0x36, true),
        '.' => (0x37, false),
        '>' => (0x37, true),
        '/' => (0x38, false),
        '?' => (0x38, true),
        '!' => (0x1E, true),
        '@' => (0x1F, true),
        '#' => (0x20, true),
        '$' => (0x21, true),
        '%' => (0x22, true),
        '^' => (0x23, true),
        '&' => (0x24, true),
        '*' => (0x25, true),
        '(' => (0x26, true),
        ')' => (0x27, true),
        _ => return None,
    };
    Some((usage, shift))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_and_digits() {
        assert_eq!(linux_keycode(0x04), Some(30)); // A
        assert_eq!(linux_keycode(0x1D), Some(44)); // Z
        assert_eq!(linux_keycode(0x1E), Some(2)); // 1
        assert_eq!(linux_keycode(0x27), Some(11)); // 0
        assert_eq!(x11_keysym(0x04), Some(0x61)); // a
        assert_eq!(x11_keysym(0x2C), Some(0x20)); // space
    }

    #[test]
    fn modifiers_and_specials() {
        assert_eq!(linux_keycode(0xE1), Some(42)); // LeftShift
        assert_eq!(linux_keycode(0x28), Some(28)); // Enter
        assert_eq!(x11_keysym(0xE3), Some(0xffeb)); // Super_L
        assert_eq!(x11_keysym(0x52), Some(0xff52)); // Up
        assert_eq!(linux_keycode(0x99), None);
    }

    #[test]
    fn chars_map_to_usage_and_shift() {
        assert_eq!(char_to_hid('a'), Some((0x04, false)));
        assert_eq!(char_to_hid('A'), Some((0x04, true)));
        assert_eq!(char_to_hid('1'), Some((0x1E, false)));
        assert_eq!(char_to_hid('!'), Some((0x1E, true)));
        assert_eq!(char_to_hid(' '), Some((0x2C, false)));
        assert_eq!(char_to_hid('?'), Some((0x38, true)));
        assert_eq!(char_to_hid('中'), None);
    }

    #[test]
    fn every_char_has_a_keysym_path() {
        for c in "abcXYZ019 -_=+[]{};:'\",<.>/?\\|`~!@#$%^&*()\n\t".chars() {
            let (usage, _) = char_to_hid(c).unwrap_or_else(|| panic!("missing {c:?}"));
            assert!(linux_keycode(usage).is_some(), "no linux code for {c:?}");
            assert!(x11_keysym(usage).is_some(), "no keysym for {c:?}");
        }
    }
}
