//! Streaming display allowlist. Parse before forwarding, including when a
//! clipboard command, terminator or UTF-8 scalar crosses a read boundary.
#[derive(Default)]
pub(super) struct Filter {
    mode: Mode,
    utf8: Vec<u8>,
    params: String,
}

#[derive(Default, Clone, Copy)]
enum Mode {
    #[default]
    Text,
    Escape,
    Csi,
    Reject,
    String(bool),
}

impl Filter {
    pub fn feed(&mut self, bytes: &[u8], mut emit: impl FnMut(&str, bool)) {
        let mut input = std::mem::take(&mut self.utf8);
        input.extend_from_slice(bytes);
        let mut remaining = input.as_slice();
        let mut out = String::new();
        while !remaining.is_empty() {
            let (text, skip) = match std::str::from_utf8(remaining) {
                Ok(s) => (s, Some(0)),
                Err(e) => (
                    std::str::from_utf8(&remaining[..e.valid_up_to()]).expect("valid prefix"),
                    e.error_len(),
                ),
            };
            for ch in text.chars() {
                match self.mode {
                    Mode::Text => match ch {
                        '\x1b' => self.mode = Mode::Escape,
                        '\u{9b}' => self.csi(),
                        '\u{90}' | '\u{9d}' | '\u{9f}' | '\u{9e}' | '\u{98}' => {
                            self.mode = Mode::String(false)
                        }
                        '\n' | '\r' | '\t' | '\x08' => out.push(ch),
                        c if !c.is_control() => out.push(c),
                        _ => {}
                    },
                    Mode::String(esc) => {
                        self.mode = if matches!(ch, '\x07' | '\u{9c}') || (esc && ch == '\\') {
                            Mode::Text
                        } else {
                            Mode::String(ch == '\x1b')
                        };
                    }
                    Mode::Escape => match ch {
                        '[' => self.csi(),
                        ']' | 'P' | '_' | '^' | 'X' => self.mode = Mode::String(false),
                        '\x1b' => {}
                        _ => self.mode = Mode::Text,
                    },
                    Mode::Reject => {
                        if ('@'..='~').contains(&ch) {
                            self.mode = Mode::Text
                        }
                    }
                    Mode::Csi => {
                        if ('@'..='~').contains(&ch) {
                            let p = self.params.as_str();
                            let numeric = p
                                .split(';')
                                .all(|v| v.is_empty() || v.parse::<u16>().is_ok_and(|n| n <= 4096));
                            if (ch == 'n' && p == "6") || (ch == 'c' && p.is_empty()) {
                                if !out.is_empty() {
                                    emit(&out, false);
                                    out.clear();
                                }
                                emit(if ch == 'n' { "\x1b[6n" } else { "\x1b[c" }, true);
                            } else if (numeric && "ABCDEFGHJKSTdfm".contains(ch))
                                || (matches!(ch, 'h' | 'l')
                                    && matches!(p, "?25" | "?1049" | "?2004"))
                            {
                                out.push_str("\x1b[");
                                out.push_str(p);
                                out.push(ch);
                            }
                            self.mode = Mode::Text;
                        } else if self.params.len() < 48
                            && (ch.is_ascii_digit() || matches!(ch, ';' | '?'))
                        {
                            self.params.push(ch);
                        } else {
                            self.mode = Mode::Reject
                        }
                    }
                }
            }
            remaining = &remaining[text.len()..];
            if let Some(n) = skip {
                remaining = &remaining[n..]
            } else {
                self.utf8.extend_from_slice(remaining);
                break;
            }
        }
        if !out.is_empty() {
            emit(&out, false)
        }
    }
    fn csi(&mut self) {
        self.params.clear();
        self.mode = Mode::Csi;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_controls_and_unicode_are_filtered_before_forwarding() {
        let input = "A界🦀\x1b]52;c;private\x1b\\\x1bPpayload\x1b\\\u{9d}title\x07\x1b[2J\x1b[6nB";
        for n in 1..=input.len() {
            let mut filter = Filter::default();
            let mut display = String::new();
            let mut questions = String::new();
            for part in input.as_bytes().chunks(n) {
                filter.feed(part, |s, q| {
                    if q {
                        questions.push_str(s)
                    } else {
                        display.push_str(s)
                    }
                });
            }
            assert_eq!(display, "A界🦀\x1b[2JB");
            assert_eq!(questions, "\x1b[6n");
        }
    }
}
