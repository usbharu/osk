#[derive(Clone, Copy)]
pub enum Action {
    Character(char, char),
    Key(u32),
    Shift,
    Close,
}

#[derive(Clone, Copy)]
pub struct Key {
    pub label: &'static str,
    pub width: f64,
    pub action: Action,
}

const fn pair(label: &'static str, base: char, shift: char) -> Key {
    Key { label, width: 1., action: Action::Character(base, shift) }
}

const fn special(label: &'static str, width: f64, keysym: u32) -> Key {
    Key { label, width, action: Action::Key(keysym) }
}

const fn shift(width: f64) -> Key {
    Key { label: "Shift", width, action: Action::Shift }
}

pub const ESCAPE: Key = special("Esc", 1.25, 0xff1b);
pub const DELETE: Key = special("Delete", 1.5, 0xffff);

pub const NUMBERS: &[Key] = &[
    special("半角/全角", 1., 0xff2a),
    pair("", '1', '!'), pair("", '2', '"'), pair("", '3', '#'),
    pair("", '4', '$'), pair("", '5', '%'), pair("", '6', '&'),
    pair("", '7', '\''), pair("", '8', '('), pair("", '9', ')'),
    pair("", '0', '0'), pair("", '-', '='), pair("", '^', '~'), pair("¥", '\\', '|'),
    special("⌫", 1.5, 0xff08),
];

pub const QWERTY: &[Key] = &[
    special("Tab", 1.5, 0xff09),
    pair("", 'q', 'Q'), pair("", 'w', 'W'), pair("", 'e', 'E'), pair("", 'r', 'R'),
    pair("", 't', 'T'), pair("", 'y', 'Y'), pair("", 'u', 'U'), pair("", 'i', 'I'),
    pair("", 'o', 'O'), pair("", 'p', 'P'), pair("", '@', '`'), pair("", '[', '{'),
];

pub const HOME: &[Key] = &[
    special("英数", 1.75, 0xff30),
    pair("", 'a', 'A'), pair("", 's', 'S'), pair("", 'd', 'D'), pair("", 'f', 'F'),
    pair("", 'g', 'G'), pair("", 'h', 'H'), pair("", 'j', 'J'), pair("", 'k', 'K'),
    pair("", 'l', 'L'), pair("", ';', '+'), pair("", ':', '*'), pair("", ']', '}'),
];

pub const LOWER: &[Key] = &[
    shift(2.25),
    pair("", 'z', 'Z'), pair("", 'x', 'X'), pair("", 'c', 'C'), pair("", 'v', 'V'),
    pair("", 'b', 'B'), pair("", 'n', 'N'), pair("", 'm', 'M'), pair("", ',', '<'),
    pair("", '.', '>'), pair("", '/', '?'), pair("", '\\', '_'),
    shift(2.25),
];

pub const SPACE: &[Key] = &[
    special("無変換", 1.75, 0xff22),
    special("空白", 4.25, 0x20),
    special("変換", 1.75, 0xff23),
    special("かな", 1.5, 0xff27),
    special("←", 1., 0xff51), special("↑", 1., 0xff52),
    special("↓", 1., 0xff54), special("→", 1., 0xff53),
    Key { label: "閉じる", width: 2.25, action: Action::Close },
];

pub const ENTER: Key = special("Enter", 1.75, 0xff0d);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jis_positions_and_symbols() {
        assert!(matches!(ESCAPE.action, Action::Key(0xff1b)));
        assert!(matches!(NUMBERS[2].action, Action::Character('2', '"')));
        assert!(matches!(NUMBERS[13].action, Action::Character('\\', '|')));
        assert!(matches!(QWERTY[11].action, Action::Character('@', '`')));
        assert!(matches!(HOME[12].action, Action::Character(']', '}')));
        assert!(matches!(LOWER[11].action, Action::Character('\\', '_')));
        assert!(QWERTY[0].width < HOME[0].width && HOME[0].width < LOWER[0].width);
    }
}
