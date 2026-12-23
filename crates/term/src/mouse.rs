//! Mouse reports for programs that ask for them.

use alacritty_terminal::term::TermMode;

use crate::keys::Modifiers;

/// A button, or a wheel direction, which reports like one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
    WheelUp,
    WheelDown,
    WheelLeft,
    WheelRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseAction {
    Press(MouseButton),
    Release(MouseButton),
    /// Movement, with the button held down, if any.
    Move(Option<MouseButton>),
}

/// The report for a mouse event over the cell at `column` and `row` (from
/// 0), or `None` when the program didn't ask for it.
pub fn encode_mouse(
    action: MouseAction,
    column: usize,
    row: usize,
    modifiers: Modifiers,
    mode: TermMode,
) -> Option<Vec<u8>> {
    let wanted = match action {
        MouseAction::Press(_) => mode.intersects(TermMode::MOUSE_MODE),
        MouseAction::Release(button) => {
            mode.intersects(TermMode::MOUSE_MODE) && code(button) < WHEEL
        }
        MouseAction::Move(Some(_)) => {
            mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION)
        }
        MouseAction::Move(None) => mode.contains(TermMode::MOUSE_MOTION),
    };
    if !wanted {
        return None;
    }
    let sgr = mode.contains(TermMode::SGR_MOUSE);
    let button = match action {
        MouseAction::Press(button) => code(button),
        // Only SGR says which button went up.
        MouseAction::Release(button) if sgr => code(button),
        MouseAction::Release(_) => NO_BUTTON,
        MouseAction::Move(button) => MOTION + button.map_or(NO_BUTTON, code),
    };
    let button = button
        + if modifiers.shift { 4 } else { 0 }
        + if modifiers.alt { 8 } else { 0 }
        + if modifiers.ctrl { 16 } else { 0 };
    let (column, row) = (column + 1, row + 1);
    if sgr {
        let last = if matches!(action, MouseAction::Release(_)) {
            'm'
        } else {
            'M'
        };
        return Some(format!("\x1b[<{button};{column};{row}{last}").into_bytes());
    }
    let mut report = vec![0x1b, b'[', b'M', 32 + button];
    for position in [column, row] {
        if mode.contains(TermMode::UTF8_MOUSE) {
            let c = u32::try_from(position + 32)
                .ok()
                .filter(|p| *p < 2048)
                .and_then(char::from_u32)?;
            report.extend(c.encode_utf8(&mut [0; 2]).bytes());
        } else {
            // The old encoding can't reach further than column 223.
            report.push(u8::try_from(position + 32).ok()?);
        }
    }
    Some(report)
}

const NO_BUTTON: u8 = 3;
const MOTION: u8 = 32;
const WHEEL: u8 = 64;

fn code(button: MouseButton) -> u8 {
    match button {
        MouseButton::Left => 0,
        MouseButton::Middle => 1,
        MouseButton::Right => 2,
        MouseButton::WheelUp => WHEEL,
        MouseButton::WheelDown => WHEEL + 1,
        MouseButton::WheelLeft => WHEEL + 2,
        MouseButton::WheelRight => WHEEL + 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLICKS: TermMode = TermMode::MOUSE_REPORT_CLICK;

    fn report(action: MouseAction, at: (usize, usize), mode: TermMode) -> Option<Vec<u8>> {
        encode_mouse(action, at.0, at.1, Modifiers::default(), mode)
    }

    #[test]
    fn sgr_reports() {
        let mode = CLICKS | TermMode::SGR_MOUSE;
        let press = MouseAction::Press(MouseButton::Left);
        let release = MouseAction::Release(MouseButton::Right);
        assert_eq!(report(press, (0, 0), mode).unwrap(), b"\x1b[<0;1;1M");
        assert_eq!(report(release, (299, 9), mode).unwrap(), b"\x1b[<2;300;10m");
        let modifiers = Modifiers {
            ctrl: true,
            shift: true,
            alt: false,
        };
        let wheel = MouseAction::Press(MouseButton::WheelDown);
        assert_eq!(
            encode_mouse(wheel, 4, 5, modifiers, mode).unwrap(),
            b"\x1b[<85;5;6M"
        );
    }

    #[test]
    fn legacy_reports() {
        let press = MouseAction::Press(MouseButton::Middle);
        let release = MouseAction::Release(MouseButton::Middle);
        assert_eq!(report(press, (0, 1), CLICKS).unwrap(), b"\x1b[M!!\"");
        assert_eq!(report(release, (0, 1), CLICKS).unwrap(), b"\x1b[M#!\"");
        assert_eq!(report(press, (223, 0), CLICKS), None);
        let utf8 = CLICKS | TermMode::UTF8_MOUSE;
        assert_eq!(
            report(press, (223, 0), utf8).unwrap(),
            "\x1b[M!\u{100}!".as_bytes()
        );
        assert_eq!(report(press, (3000, 0), utf8), None);
    }

    #[test]
    fn only_what_the_program_asked_for() {
        let drag = MouseAction::Move(Some(MouseButton::Left));
        let hover = MouseAction::Move(None);
        let sgr = TermMode::SGR_MOUSE;
        assert_eq!(
            report(MouseAction::Press(MouseButton::Left), (0, 0), sgr),
            None
        );
        assert_eq!(report(drag, (0, 0), CLICKS | sgr), None);
        assert_eq!(
            report(drag, (0, 0), TermMode::MOUSE_DRAG | sgr).unwrap(),
            b"\x1b[<32;1;1M"
        );
        assert_eq!(report(hover, (0, 0), TermMode::MOUSE_DRAG | sgr), None);
        assert_eq!(
            report(hover, (0, 0), TermMode::MOUSE_MOTION | sgr).unwrap(),
            b"\x1b[<35;1;1M"
        );
        // Wheels don't go up again.
        let wheel = MouseAction::Release(MouseButton::WheelUp);
        assert_eq!(report(wheel, (0, 0), CLICKS | sgr), None);
    }
}
