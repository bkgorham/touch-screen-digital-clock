use embedded_graphics::{
    mono_font::{
        ascii::{FONT_6X10, FONT_8X13_BOLD},
        MonoTextStyle,
    },
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
    text::{Alignment, Text},
};

use crate::{Canvas, ACCENT, BACKGROUND, FOREGROUND, KEY};

const KEYS: [[&str; 4]; 3] = [
    ["1234567890", "qwertyuiop", "asdfghjkl-", "zxcvbnm_./"],
    ["1234567890", "QWERTYUIOP", "ASDFGHJKL-", "ZXCVBNM_./"],
    ["!@#$%^&*()", "`~[]{}<>+=", "|:;'\",?\\_/", "          "],
];

pub(crate) enum Action {
    Redraw,
    Connect,
    SetTime,
    Cancel,
    Forget,
    None,
}

#[derive(Default)]
pub(crate) struct Setup {
    pub(crate) ssid: String,
    pub(crate) password: String,
    pub(crate) status: &'static str,
    password_selected: bool,
    page: usize,
    confirm_forget: bool,
}

impl Setup {
    pub(crate) fn tap(&mut self, x: i32, y: i32, configured: bool) -> Action {
        if self.confirm_forget {
            if (180..226).contains(&y) {
                self.confirm_forget = false;
                return if x >= 160 {
                    Action::Forget
                } else {
                    Action::Redraw
                };
            }
            return Action::None;
        }
        match y {
            2..=22 if (215..310).contains(&x) => return Action::SetTime,
            25..=50 => self.password_selected = false,
            51..=77 => self.password_selected = true,
            89..=188 if (10..310).contains(&x) => {
                let row = ((y - 89) / 25) as usize;
                let col = ((x - 10) / 30) as usize;
                let ch = KEYS[self.page][row].as_bytes()[col] as char;
                if ch != ' ' {
                    self.edit(Some(ch));
                }
            }
            190..=211 => match x {
                10..=69 => self.page = (self.page + 1) % 3,
                70..=219 => self.edit(Some(' ')),
                220..=309 => self.edit(None),
                _ => return Action::None,
            },
            212..=239 => match x {
                10..=99 => return Action::Cancel,
                100..=199 if configured => self.confirm_forget = true,
                200..=309 if self.ssid.is_empty() => self.status = "Enter the network name",
                200..=309 if !self.password.is_empty() && self.password.len() < 8 => {
                    self.status = "Password requires at least 8 characters";
                }
                200..=309 => return Action::Connect,
                _ => return Action::None,
            },
            _ => return Action::None,
        }
        Action::Redraw
    }

    fn edit(&mut self, ch: Option<char>) {
        let (value, max_len) = if self.password_selected {
            (&mut self.password, 63)
        } else {
            (&mut self.ssid, 32)
        };
        match ch {
            Some(ch) if value.len() < max_len => value.push(ch),
            None => {
                value.pop();
            }
            _ => {}
        }
        self.status = "";
    }

    pub(crate) fn draw(&self, canvas: &mut Canvas, configured: bool) {
        canvas.reset(BACKGROUND);
        if self.confirm_forget {
            label(
                canvas,
                160,
                105,
                "Forget saved Wi-Fi settings?",
                FOREGROUND,
                true,
            );
            key(canvas, 10, 180, 148, 46, "Cancel", KEY);
            key(canvas, 162, 180, 148, 46, "Forget Wi-Fi", ACCENT);
            return;
        }

        label(canvas, 160, 18, "Wi-Fi setup", ACCENT, true);
        key(canvas, 215, 2, 95, 21, "Set time", KEY);

        let mask = "*".repeat(self.password.len().min(26));
        let ssid = &self.ssid[self.ssid.len().saturating_sub(27)..];
        key(
            canvas,
            10,
            26,
            300,
            24,
            &format!("Network: {ssid}"),
            if self.password_selected { KEY } else { ACCENT },
        );
        key(
            canvas,
            10,
            52,
            300,
            24,
            &format!("Password: {mask}"),
            if self.password_selected { ACCENT } else { KEY },
        );
        label(canvas, 160, 85, self.status, FOREGROUND, false);

        for (row, letters) in KEYS[self.page].iter().enumerate() {
            for (col, letter) in letters.as_bytes().iter().enumerate() {
                if *letter != b' ' {
                    let letter = std::str::from_utf8(std::slice::from_ref(letter)).unwrap();
                    key(
                        canvas,
                        10 + col as i32 * 30,
                        89 + row as i32 * 25,
                        28,
                        23,
                        letter,
                        KEY,
                    );
                }
            }
        }
        key(
            canvas,
            10,
            190,
            58,
            21,
            ["ABC", "123!", "abc"][self.page],
            KEY,
        );
        key(canvas, 70, 190, 148, 21, "Space", KEY);
        key(canvas, 220, 190, 90, 21, "Backspace", KEY);
        key(
            canvas,
            10,
            213,
            88,
            24,
            if configured { "Cancel" } else { "Skip" },
            KEY,
        );
        if configured {
            key(canvas, 100, 213, 98, 24, "Forget Wi-Fi", KEY);
        }
        key(canvas, 200, 213, 110, 24, "Connect", ACCENT);
    }
}

pub(crate) fn key(canvas: &mut Canvas, x: i32, y: i32, w: u32, h: u32, text: &str, color: Rgb565) {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
        .into_styled(PrimitiveStyle::with_fill(color))
        .draw(canvas)
        .unwrap();
    let foreground = if color == ACCENT {
        BACKGROUND
    } else {
        FOREGROUND
    };
    label(
        canvas,
        x + w as i32 / 2,
        y + h as i32 / 2 + 4,
        text,
        foreground,
        true,
    );
}

pub(crate) fn label(canvas: &mut Canvas, x: i32, y: i32, text: &str, color: Rgb565, bold: bool) {
    let font = if bold { &FONT_8X13_BOLD } else { &FONT_6X10 };
    Text::with_alignment(
        text,
        Point::new(x, y),
        MonoTextStyle::new(font, color),
        Alignment::Center,
    )
    .draw(canvas)
    .unwrap();
}
