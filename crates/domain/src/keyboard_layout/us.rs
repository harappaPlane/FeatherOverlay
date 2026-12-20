use super::{KeyDef, KeyKind, ModKey};

#[allow(clippy::too_many_arguments)]
const fn k(
    id: u8,
    label: &'static str,
    shift_label: &'static str,
    row: u8,
    x0: f32,
    x1: f32,
    total_x: f32,
    scancode: u16,
    extended: bool,
    kind: KeyKind,
) -> KeyDef {
    let u_min = if x0 <= 0.0 {
        0.0
    } else {
        x0 / total_x + 0.0015
    };
    let u_max = if x1 >= total_x {
        1.0
    } else {
        x1 / total_x - 0.0015
    };
    let v_min = if row == 0 {
        0.0
    } else {
        (row as f32) / 6.0 + 0.002
    };
    let v_max = if row >= 5 {
        1.0
    } else {
        ((row + 1) as f32) / 6.0 - 0.002
    };
    KeyDef {
        id,
        label,
        shift_label,
        u_min,
        v_min,
        u_max,
        v_max,
        scancode,
        extended,
        kind,
    }
}

#[allow(clippy::too_many_arguments)]
const fn n(
    id: u8,
    label: &'static str,
    shift_label: &'static str,
    row: u8,
    x0: f32,
    x1: f32,
    total_x: f32,
    scancode: u16,
) -> KeyDef {
    k(
        id,
        label,
        shift_label,
        row,
        x0,
        x1,
        total_x,
        scancode,
        false,
        KeyKind::Normal,
    )
}

const fn ext(
    id: u8,
    label: &'static str,
    row: u8,
    x0: f32,
    x1: f32,
    total_x: f32,
    scancode: u16,
) -> KeyDef {
    k(
        id,
        label,
        label,
        row,
        x0,
        x1,
        total_x,
        scancode,
        true,
        KeyKind::Normal,
    )
}

/// Static US 104 keyboard layout with IBM PC Set 1 scancodes.
pub static KEYS: &[KeyDef] = &[
    // Row 0: Function & Navigation (total_x = 19.0)
    n(0, "Esc", "Esc", 0, 0.0, 1.0, 19.0, 0x01),
    n(1, "F1", "F1", 0, 1.0, 2.0, 19.0, 0x3B),
    n(2, "F2", "F2", 0, 2.0, 3.0, 19.0, 0x3C),
    n(3, "F3", "F3", 0, 3.0, 4.0, 19.0, 0x3D),
    n(4, "F4", "F4", 0, 4.0, 5.0, 19.0, 0x3E),
    n(5, "F5", "F5", 0, 5.0, 6.0, 19.0, 0x3F),
    n(6, "F6", "F6", 0, 6.0, 7.0, 19.0, 0x40),
    n(7, "F7", "F7", 0, 7.0, 8.0, 19.0, 0x41),
    n(8, "F8", "F8", 0, 8.0, 9.0, 19.0, 0x42),
    n(9, "F9", "F9", 0, 9.0, 10.0, 19.0, 0x43),
    n(10, "F10", "F10", 0, 10.0, 11.0, 19.0, 0x44),
    n(11, "F11", "F11", 0, 11.0, 12.0, 19.0, 0x57),
    n(12, "F12", "F12", 0, 12.0, 13.0, 19.0, 0x58),
    ext(13, "Ins", 0, 13.0, 14.0, 19.0, 0x52),
    ext(14, "Del", 0, 14.0, 15.0, 19.0, 0x53),
    ext(15, "Home", 0, 15.0, 16.0, 19.0, 0x47),
    ext(16, "End", 0, 16.0, 17.0, 19.0, 0x4F),
    ext(17, "PgUp", 0, 17.0, 18.0, 19.0, 0x49),
    ext(18, "PgDn", 0, 18.0, 19.0, 19.0, 0x51),
    // Row 1: Numbers (total_x = 15.0)
    n(19, "`", "~", 1, 0.0, 1.0, 15.0, 0x29),
    n(20, "1", "!", 1, 1.0, 2.0, 15.0, 0x02),
    n(21, "2", "@", 1, 2.0, 3.0, 15.0, 0x03),
    n(22, "3", "#", 1, 3.0, 4.0, 15.0, 0x04),
    n(23, "4", "$", 1, 4.0, 5.0, 15.0, 0x05),
    n(24, "5", "%", 1, 5.0, 6.0, 15.0, 0x06),
    n(25, "6", "^", 1, 6.0, 7.0, 15.0, 0x07),
    n(26, "7", "&", 1, 7.0, 8.0, 15.0, 0x08),
    n(27, "8", "*", 1, 8.0, 9.0, 15.0, 0x09),
    n(28, "9", "(", 1, 9.0, 10.0, 15.0, 0x0A),
    n(29, "0", ")", 1, 10.0, 11.0, 15.0, 0x0B),
    n(30, "-", "_", 1, 11.0, 12.0, 15.0, 0x0C),
    n(31, "=", "+", 1, 12.0, 13.0, 15.0, 0x0D),
    n(32, "BS", "BS", 1, 13.0, 15.0, 15.0, 0x0E),
    // Row 2: QWERTY (total_x = 15.0)
    n(33, "Tab", "Tab", 2, 0.0, 1.5, 15.0, 0x0F),
    n(34, "q", "Q", 2, 1.5, 2.5, 15.0, 0x10),
    n(35, "w", "W", 2, 2.5, 3.5, 15.0, 0x11),
    n(36, "e", "E", 2, 3.5, 4.5, 15.0, 0x12),
    n(37, "r", "R", 2, 4.5, 5.5, 15.0, 0x13),
    n(38, "t", "T", 2, 5.5, 6.5, 15.0, 0x14),
    n(39, "y", "Y", 2, 6.5, 7.5, 15.0, 0x15),
    n(40, "u", "U", 2, 7.5, 8.5, 15.0, 0x16),
    n(41, "i", "I", 2, 8.5, 9.5, 15.0, 0x17),
    n(42, "o", "O", 2, 9.5, 10.5, 15.0, 0x18),
    n(43, "p", "P", 2, 10.5, 11.5, 15.0, 0x19),
    n(44, "[", "{", 2, 11.5, 12.5, 15.0, 0x1A),
    n(45, "]", "}", 2, 12.5, 13.5, 15.0, 0x1B),
    n(46, "\\", "|", 2, 13.5, 15.0, 15.0, 0x2B),
    // Row 3: ASDF (total_x = 15.0)
    n(47, "Caps", "Caps", 3, 0.0, 1.75, 15.0, 0x3A),
    n(48, "a", "A", 3, 1.75, 2.75, 15.0, 0x1E),
    n(49, "s", "S", 3, 2.75, 3.75, 15.0, 0x1F),
    n(50, "d", "D", 3, 3.75, 4.75, 15.0, 0x20),
    n(51, "f", "F", 3, 4.75, 5.75, 15.0, 0x21),
    n(52, "g", "G", 3, 5.75, 6.75, 15.0, 0x22),
    n(53, "h", "H", 3, 6.75, 7.75, 15.0, 0x23),
    n(54, "j", "J", 3, 7.75, 8.75, 15.0, 0x24),
    n(55, "k", "K", 3, 8.75, 9.75, 15.0, 0x25),
    n(56, "l", "L", 3, 9.75, 10.75, 15.0, 0x26),
    n(57, ";", ":", 3, 10.75, 11.75, 15.0, 0x27),
    n(58, "'", "\"", 3, 11.75, 12.75, 15.0, 0x28),
    n(59, "Enter", "Enter", 3, 12.75, 15.0, 15.0, 0x1C),
    // Row 4: ZXCV (total_x = 15.0)
    k(
        60,
        "Shift",
        "Shift",
        4,
        0.0,
        2.0,
        15.0,
        0x2A,
        false,
        KeyKind::Modifier(ModKey::Shift),
    ),
    n(61, "z", "Z", 4, 2.0, 3.0, 15.0, 0x2C),
    n(62, "x", "X", 4, 3.0, 4.0, 15.0, 0x2D),
    n(63, "c", "C", 4, 4.0, 5.0, 15.0, 0x2E),
    n(64, "v", "V", 4, 5.0, 6.0, 15.0, 0x2F),
    n(65, "b", "B", 4, 6.0, 7.0, 15.0, 0x30),
    n(66, "n", "N", 4, 7.0, 8.0, 15.0, 0x31),
    n(67, "m", "M", 4, 8.0, 9.0, 15.0, 0x32),
    n(68, ",", "<", 4, 9.0, 10.0, 15.0, 0x33),
    n(69, ".", ">", 4, 10.0, 11.0, 15.0, 0x34),
    n(70, "/", "?", 4, 11.0, 12.0, 15.0, 0x35),
    k(
        71,
        "R-Shift",
        "R-Shift",
        4,
        12.0,
        13.0,
        15.0,
        0x36,
        false,
        KeyKind::Modifier(ModKey::Shift),
    ),
    ext(72, "↑", 4, 13.0, 14.0, 15.0, 0x48),
    // Row 5: Bottom modifiers, IME toggle & Arrows (total_x = 15.0)
    k(
        73,
        "Ctrl",
        "Ctrl",
        5,
        0.0,
        1.25,
        15.0,
        0x1D,
        false,
        KeyKind::Modifier(ModKey::Ctrl),
    ),
    k(
        74,
        "Win",
        "Win",
        5,
        1.25,
        2.25,
        15.0,
        0x5B,
        true,
        KeyKind::Modifier(ModKey::Win),
    ),
    k(
        75,
        "Alt",
        "Alt",
        5,
        2.25,
        3.25,
        15.0,
        0x38,
        false,
        KeyKind::Modifier(ModKey::Alt),
    ),
    k(
        76,
        "IME",
        "IME",
        5,
        3.25,
        4.25,
        15.0,
        0x29,
        false,
        KeyKind::ImeToggle,
    ),
    n(77, "Space", "Space", 5, 4.25, 9.5, 15.0, 0x39),
    k(
        78,
        "R-Alt",
        "R-Alt",
        5,
        9.5,
        10.75,
        15.0,
        0x38,
        true,
        KeyKind::Modifier(ModKey::Alt),
    ),
    k(
        79,
        "R-Ctrl",
        "R-Ctrl",
        5,
        10.75,
        12.0,
        15.0,
        0x1D,
        true,
        KeyKind::Modifier(ModKey::Ctrl),
    ),
    ext(80, "←", 5, 12.0, 13.0, 15.0, 0x4B),
    ext(81, "↓", 5, 13.0, 14.0, 15.0, 0x50),
    ext(82, "→", 5, 14.0, 15.0, 15.0, 0x4D),
];
