//! Keep the release output readable in narrow terminals and log files.

const WIDTH: usize = 80;

fn visible(text: &str) -> usize {
    atoms(text).filter(|(_, width)| *width != 0).count()
}

/// Allow only SGR color escapes from our own CLI; convert other control or
/// non-ASCII characters to printable ASCII without touching files or Git data.
fn atoms(mut text: &str) -> impl Iterator<Item = (String, usize)> + '_ {
    std::iter::from_fn(move || {
        if text.is_empty() {
            return None;
        }
        if let Some(rest) = text.strip_prefix("\x1b[") {
            if let Some(i) = rest.find(|c: char| !c.is_ascii_digit() && c != ';') {
                if rest.as_bytes()[i] == b'm' {
                    let n = i + 3;
                    let code = text[..n].to_owned();
                    text = &text[n..];
                    return Some((code, 0));
                }
            }
        }
        let value = text.chars().next()?;
        text = &text[value.len_utf8()..];
        let value = if value == '\t' {
            ' '
        } else if value.is_ascii() && !value.is_ascii_control() {
            value
        } else {
            '?'
        };
        Some((value.to_string(), 1))
    })
}

fn wrap_line(line: &str) -> String {
    if line.trim().is_empty() {
        return String::new();
    }
    let indent = line
        .bytes()
        .take_while(|b| *b == b' ')
        .count()
        .min(WIDTH - 4);
    if visible(line) <= WIDTH {
        return atoms(line).map(|(text, _)| text).collect();
    }
    let continuation = indent + 2;
    let mut output = " ".repeat(indent);
    let mut col = indent;
    let mut content = false;
    let mut words = line.split_whitespace().peekable();
    while let Some(word) = words.next() {
        let length = visible(word);
        if content && col + 1 + length > WIDTH {
            output.push('\n');
            output.push_str(&" ".repeat(continuation));
            col = continuation;
        } else if content {
            output.push(' ');
            col += 1;
        }
        for (atom, width) in atoms(word) {
            if col + width > WIDTH {
                output.push('\n');
                output.push_str(&" ".repeat(continuation));
                col = continuation;
            }
            output.push_str(&atom);
            col += width;
        }
        content = true;
    }
    output
}

fn wrap(text: &str) -> String {
    text.split('\n')
        .map(wrap_line)
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn line(text: &str) {
    println!("{}", wrap(text));
}

pub(crate) fn error(text: &str) {
    eprintln!("{}", wrap(text));
}

pub(crate) fn prompt(text: &str) {
    let rendered = wrap(text.trim_end());
    if rendered
        .lines()
        .last()
        .is_some_and(|line| visible(line) >= WIDTH)
    {
        print!("{rendered}\n    ");
    } else {
        print!("{rendered} ");
    }
}

macro_rules! console_println {
    () => { $crate::cli::display::line("") };
    ($($args:tt)*) => { $crate::cli::display::line(&format!($($args)*)) };
}

macro_rules! console_eprintln {
    ($($args:tt)*) => { $crate::cli::display::error(&format!($($args)*)) };
}

pub(crate) use console_eprintln;
pub(crate) use console_println;

#[cfg(test)]
mod tests {
    use super::{visible, wrap};

    #[test]
    fn wraps_words_and_long_tokens_under_their_block() {
        let result = wrap(
            "    [..] tmp/sources/alternateNamesV2.zip: compare remote SHA-256 without changing the source",
        );
        let lines: Vec<_> = result.lines().collect();
        assert!(lines[0].starts_with("    [..]"));
        assert!(lines[1..].iter().all(|line| line.starts_with("      ")));
        assert!(lines.iter().all(|line| visible(line) <= 80));
        let digest = wrap(&format!("    Manifest: {}", "0".repeat(64)));
        assert_eq!(digest.matches('0').count(), 64);
        assert!(digest.lines().all(|line| visible(line) <= 80));
    }

    #[test]
    fn preserves_color_and_emits_no_unicode() {
        let result = wrap("    \x1b[32m[OK]\x1b[0m Données");
        assert!(result.contains("\x1b[32m"));
        assert!(result.is_ascii());
        assert_eq!(visible(&result), 16);
    }
}
