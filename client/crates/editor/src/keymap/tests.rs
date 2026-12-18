use crate::caret::{Key, Keys, Motion, Press};
use crate::commands::Command;
use crate::document::{Kind, MarkKind};
use crate::keymap::{Edit, edit, types};

fn with(key: Key, change: impl Fn(&mut Press)) -> Press {
    let mut press = Press::plain(key);
    change(&mut press);
    press
}

fn mac(key: Key, change: impl Fn(&mut Press)) -> Option<Edit> {
    edit(Keys::Apple, with(key, change))
}

fn windows(key: Key, change: impl Fn(&mut Press)) -> Option<Edit> {
    edit(Keys::Other, with(key, change))
}

fn run(command: Command) -> Option<Edit> {
    Some(Edit::Run(command))
}

fn delete(forward: bool, motion: Motion) -> Option<Edit> {
    Some(Edit::Delete { forward, motion })
}

#[test]
fn backspace_and_delete_follow_the_platform() {
    assert_eq!(mac(Key::Backspace, |_| {}), delete(false, Motion::Left));
    assert_eq!(
        mac(Key::Backspace, |p| p.alt = true),
        delete(false, Motion::WordLeft)
    );
    assert_eq!(
        mac(Key::Backspace, |p| p.meta = true),
        delete(false, Motion::LineStart)
    );
    assert_eq!(
        mac(Key::Delete, |p| p.alt = true),
        delete(true, Motion::WordRight)
    );
    assert_eq!(
        mac(Key::Char('h'), |p| p.control = true),
        delete(false, Motion::Left)
    );
    assert_eq!(
        mac(Key::Char('d'), |p| p.control = true),
        delete(true, Motion::Right)
    );
    assert_eq!(
        windows(Key::Backspace, |p| p.control = true),
        delete(false, Motion::WordLeft)
    );
    assert_eq!(
        windows(Key::Delete, |p| p.control = true),
        delete(true, Motion::WordRight)
    );
    assert_eq!(windows(Key::Delete, |_| {}), delete(true, Motion::Right));
    assert_eq!(windows(Key::Char('h'), |p| p.control = true), None);
}

#[test]
fn return_and_tab() {
    assert_eq!(mac(Key::Enter, |_| {}), run(Command::Enter));
    assert_eq!(mac(Key::Enter, |p| p.shift = true), run(Command::HardBreak));
    assert_eq!(mac(Key::Enter, |p| p.meta = true), run(Command::HardBreak));
    assert_eq!(
        windows(Key::Enter, |p| p.control = true),
        run(Command::HardBreak)
    );
    assert_eq!(windows(Key::Tab, |_| {}), run(Command::Indent));
    assert_eq!(windows(Key::Tab, |p| p.shift = true), run(Command::Outdent));
    // Ctrl+Tab is the window's.
    assert_eq!(windows(Key::Tab, |p| p.control = true), None);
}

#[test]
fn formats_blocks_and_history_use_the_command_key() {
    let command = |c: char| with(Key::Char(c), |p| p.meta = true);
    assert_eq!(
        edit(Keys::Apple, command('b')),
        run(Command::Mark(MarkKind::Bold))
    );
    assert_eq!(
        edit(Keys::Apple, command('i')),
        run(Command::Mark(MarkKind::Italic))
    );
    assert_eq!(
        edit(Keys::Apple, command('u')),
        run(Command::Mark(MarkKind::Underline))
    );
    assert_eq!(
        edit(Keys::Apple, command('e')),
        run(Command::Mark(MarkKind::Code))
    );
    assert_eq!(edit(Keys::Apple, command('z')), run(Command::Undo));
    assert_eq!(edit(Keys::Apple, command('y')), run(Command::Redo));
    // ⌘ on a Mac, Ctrl elsewhere.
    assert_eq!(edit(Keys::Other, command('b')), None);
    assert_eq!(
        windows(Key::Char('b'), |p| p.control = true),
        run(Command::Mark(MarkKind::Bold))
    );
    assert_eq!(mac(Key::Char('b'), |p| p.control = true), None);

    let shifted = |c: char| {
        with(Key::Char(c), |p| {
            p.meta = true;
            p.shift = true;
        })
    };
    assert_eq!(edit(Keys::Apple, shifted('Z')), run(Command::Redo));
    assert_eq!(
        edit(Keys::Apple, shifted('S')),
        run(Command::Mark(MarkKind::Strike))
    );
    assert_eq!(edit(Keys::Apple, shifted('B')), run(Command::Quote));
    for (character, kind) in [
        ('7', Kind::OrderedList),
        ('&', Kind::OrderedList),
        ('/', Kind::OrderedList),
        ('8', Kind::BulletList),
        ('*', Kind::BulletList),
        ('(', Kind::BulletList),
        ('9', Kind::TaskList),
        (')', Kind::TaskList),
    ] {
        assert_eq!(
            edit(Keys::Apple, shifted(character)),
            run(Command::List(kind)),
            "{character}"
        );
    }

    let alt = |c: char| {
        with(Key::Char(c), |p| {
            p.control = true;
            p.alt = true;
        })
    };
    assert_eq!(edit(Keys::Other, alt('0')), run(Command::Paragraph));
    assert_eq!(edit(Keys::Other, alt('2')), run(Command::Heading(2)));
    assert_eq!(edit(Keys::Other, alt('c')), run(Command::Code));
    assert_eq!(edit(Keys::Other, alt('7')), None);
    let mac_alt = |c: char| {
        with(Key::Char(c), |p| {
            p.meta = true;
            p.alt = true;
        })
    };
    assert_eq!(edit(Keys::Apple, mac_alt('¡')), run(Command::Heading(1)));
    assert_eq!(edit(Keys::Apple, mac_alt('ç')), run(Command::Code));
}

#[test]
fn letters_type_unless_the_command_key_is_held() {
    let plain = Press::plain(Key::Char('a'));
    assert!(types(Keys::Apple, plain, "a"));
    assert!(types(
        Keys::Apple,
        with(Key::Char('ğ'), |p| p.alt = true),
        "ğ"
    ));
    assert!(!types(
        Keys::Apple,
        with(Key::Char('a'), |p| p.meta = true),
        "a"
    ));
    assert!(!types(
        Keys::Other,
        with(Key::Char('a'), |p| p.control = true),
        "a"
    ));
    // AltGr on Windows is Ctrl+Alt.
    let altgr = with(Key::Char('@'), |p| {
        p.control = true;
        p.alt = true;
    });
    assert!(types(Keys::Other, altgr, "@"));
    assert!(!types(
        Keys::Apple,
        Press::plain(Key::Char('\u{1b}')),
        "\u{1b}"
    ));
    assert!(!types(Keys::Apple, Press::plain(Key::Left), "\u{f702}"));
}
