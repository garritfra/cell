use crate::action::{Action, CommandKind, SearchDirection};
use cell_sheet_core::formula::{ast::Expr, parser};
use cell_sheet_core::model::{MAX_COL_WIDTH, MIN_COL_WIDTH};
use crossterm::event::{KeyCode, KeyEvent};
use std::path::PathBuf;

/// Turn a submitted command line into an `Action`. The prompt prefix
/// (`:`, `/`, `?`) decides how `input` is parsed: ex-style command vs
/// search pattern.
pub fn submit(kind: CommandKind, input: &str) -> Action {
    match kind {
        CommandKind::Colon => parse_command(input),
        CommandKind::Slash => parse_search(input, SearchDirection::Forward),
        CommandKind::Question => parse_search(input, SearchDirection::Backward),
    }
}

fn parse_search(input: &str, direction: SearchDirection) -> Action {
    let pattern = input.trim();
    if pattern.is_empty() {
        Action::Noop
    } else {
        Action::Search {
            pattern: pattern.to_string(),
            direction,
        }
    }
}

pub fn parse_command(input: &str) -> Action {
    let input = input.trim_start();

    // Handle before trimming the end: the delimiter character may itself be
    // whitespace (e.g. Tab), so trim_end() must not run before this check.
    if let Some(stripped) = input.strip_prefix("set delimiter=") {
        let mut chars = stripped.chars();
        return match (chars.next(), chars.next()) {
            // Tab (0x09) is the standard TSV delimiter and is explicitly
            // allowed even though it is a control character (< 0x20).
            (Some(c), None)
                if c.is_ascii()
                    && !c.is_alphanumeric()
                    && c != '"'
                    && c != ' '
                    && ((c as u8) >= 0x20 || c == '\t') =>
            {
                Action::SetDelimiter(c as u8)
            }
            _ => Action::SetStatus(
                "Invalid delimiter: must be a single non-alphanumeric ASCII character (not \", \\n, \\r).".into()
            ),
        };
    }

    // For all other commands, trailing whitespace is ignored (Vim behaviour).
    let input = input.trim_end();

    if input == "q" {
        Action::Quit { force: false }
    } else if input == "q!" {
        Action::Quit { force: true }
    } else if input == "w" || input == "wq" {
        Action::Save(None)
    } else if let Some(stripped) = input.strip_prefix("w ") {
        let path = stripped.trim();
        Action::Save(Some(PathBuf::from(path)))
    } else if let Some(stripped) = input.strip_prefix("w! ") {
        let path = stripped.trim();
        Action::ForceSave(Some(PathBuf::from(path)))
    } else if input == "w!" {
        Action::ForceSave(None)
    } else if let Some(stripped) = input.strip_prefix("e ") {
        let path = stripped.trim();
        Action::Open(PathBuf::from(path))
    } else if let Some(stripped) = input.strip_prefix("sort ") {
        parse_sort_command(stripped)
    } else if input.split_whitespace().next() == Some("fill") {
        parse_fill_command(&input[4..])
    } else if input == "help" {
        Action::ShowHelp(None)
    } else if let Some(stripped) = input.strip_prefix("help ") {
        let topic = stripped.trim();
        if topic.is_empty() {
            Action::ShowHelp(None)
        } else {
            Action::ShowHelp(Some(topic.to_string()))
        }
    } else if input == "set mouse" {
        Action::SetStatus("Usage: :set mouse on|off|toggle".into())
    } else if let Some(rest) = input.strip_prefix("set mouse ") {
        match rest.trim() {
            "on" => Action::SetMouse(true),
            "off" => Action::SetMouse(false),
            "toggle" => Action::ToggleMouse,
            _ => Action::SetStatus("Usage: :set mouse on|off|toggle".into()),
        }
    } else if let Some(value) = input.strip_prefix("set width=") {
        let value = value.trim();
        if value.eq_ignore_ascii_case("auto") {
            return Action::AutoFitColumnWidth { col: None };
        }
        match value.parse::<u16>() {
            Ok(width) if (MIN_COL_WIDTH..=MAX_COL_WIDTH).contains(&width) => {
                Action::SetColumnWidth { col: None, width }
            }
            _ => Action::SetStatus(invalid_width_message()),
        }
    } else if input == "set width" {
        Action::SetStatus("Usage: :set width=N|auto".into())
    } else {
        Action::Noop
    }
}

pub fn invalid_width_message() -> String {
    format!("Invalid width: use auto or a whole number from {MIN_COL_WIDTH} to {MAX_COL_WIDTH}")
}

fn parse_fill_command(args: &str) -> Action {
    let args = args.trim();
    if args.is_empty() {
        return Action::Fill(None);
    }
    let range = match parser::parse(args) {
        Ok(Expr::CellRef(cell)) => Some(((cell.row, cell.col), (cell.row, cell.col))),
        Ok(Expr::Range { start, end }) => Some(((start.row, start.col), (end.row, end.col))),
        _ => None,
    };
    match range {
        Some(range) => Action::Fill(Some(range)),
        None => Action::SetStatus("Invalid fill range. Usage: :fill A1:B3".into()),
    }
}

fn parse_sort_command(args: &str) -> Action {
    let parts: Vec<&str> = args.split_whitespace().collect();
    if parts.is_empty() {
        return Action::Noop;
    }
    let col = cell_sheet_core::model::col_label_to_index(parts[0]).unwrap_or(0);
    let ascending = parts.get(1).map(|&s| s != "desc").unwrap_or(true);
    Action::Sort { col, ascending }
}

pub fn handle_command_key(key: KeyEvent, command_buffer: &str) -> CommandAction {
    match key.code {
        KeyCode::Esc => CommandAction::Cancel,
        KeyCode::Enter => CommandAction::Execute(command_buffer.to_string()),
        KeyCode::Backspace => CommandAction::Backspace,
        KeyCode::Up => CommandAction::HistoryPrev,
        KeyCode::Down => CommandAction::HistoryNext,
        KeyCode::Char(c) => CommandAction::InsertChar(c),
        _ => CommandAction::Noop,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CommandAction {
    Noop,
    InsertChar(char),
    Backspace,
    Execute(String),
    Cancel,
    HistoryPrev,
    HistoryNext,
}

#[cfg(test)]
mod tests {
    use super::*;
    use cell_sheet_core::help::HelpRegistry;
    use crossterm::event::KeyModifiers;

    // Keep in sync with `parse_command`: each new command needs a row here
    // (help tag, sample input) and a matching HelpEntry in entries.rs.
    const COMMANDS: &[(&str, &str)] = &[
        (":q", "q"),
        (":q!", "q!"),
        (":w", "w"),
        (":w", "w out.csv"),
        (":w!", "w!"),
        (":w!", "w! out.csv"),
        (":wq", "wq"),
        (":e", "e data.csv"),
        (":sort", "sort A desc"),
        (":help", "help"),
        (":help", "help dd"),
        (":set delimiter", "set delimiter=;"),
        (":set mouse", "set mouse toggle"),
        (":set width", "set width=12"),
        (":set width=auto", "set width=auto"),
    ];

    #[test]
    fn every_command_has_help_entry() {
        let registry = HelpRegistry::new();
        for (tag, input) in COMMANDS {
            assert_ne!(
                parse_command(input),
                Action::Noop,
                "sample `:{input}` for `{tag}` is not a command"
            );
            let documented = registry.all_entries().iter().any(|e| e.tags.contains(tag));
            assert!(
                documented,
                "command `{tag}` has no HelpEntry tag in cell-sheet-core/src/help/entries.rs"
            );
        }
    }

    #[test]
    fn parse_quit() {
        assert_eq!(parse_command("q"), Action::Quit { force: false });
    }

    #[test]
    fn parse_force_quit() {
        assert_eq!(parse_command("q!"), Action::Quit { force: true });
    }

    #[test]
    fn parse_write() {
        assert_eq!(parse_command("w"), Action::Save(None));
    }

    #[test]
    fn parse_write_path() {
        assert_eq!(
            parse_command("w foo.csv"),
            Action::Save(Some(PathBuf::from("foo.csv")))
        );
    }

    #[test]
    fn parse_force_write() {
        assert_eq!(parse_command("w!"), Action::ForceSave(None));
    }

    #[test]
    fn parse_edit() {
        assert_eq!(
            parse_command("e data.csv"),
            Action::Open(PathBuf::from("data.csv"))
        );
    }

    #[test]
    fn parse_sort_asc() {
        assert_eq!(
            parse_command("sort A asc"),
            Action::Sort {
                col: 0,
                ascending: true
            }
        );
    }

    #[test]
    fn parse_sort_desc() {
        assert_eq!(
            parse_command("sort B desc"),
            Action::Sort {
                col: 1,
                ascending: false
            }
        );
    }

    #[test]
    fn parse_fill_without_range_uses_selection() {
        for input in ["fill", "  fill  ", "fill\t"] {
            assert_eq!(parse_command(input), Action::Fill(None));
        }
    }

    #[test]
    fn parse_fill_with_explicit_range() {
        for input in ["fill B2:D5", "fill   b2:d5  ", "fill\tB2 : D5"] {
            assert_eq!(parse_command(input), Action::Fill(Some(((1, 1), (4, 3)))));
        }
        assert_eq!(
            parse_command("fill D5:B2"),
            Action::Fill(Some(((4, 3), (1, 1))))
        );
        assert_eq!(
            parse_command("fill C3"),
            Action::Fill(Some(((2, 2), (2, 2))))
        );
    }

    #[test]
    fn parse_fill_rejects_invalid_ranges() {
        for input in [
            "fill A0:B2",
            "fill A1:",
            "fill A1:B2:C3",
            "fill A1 B2",
            "fill A1:B2 extra",
            "fill 42",
            "fill SUM(A1:B2)",
            "fill A1+1",
        ] {
            assert!(
                matches!(parse_command(input), Action::SetStatus(_)),
                "{input}"
            );
        }
        assert_eq!(parse_command("filler"), Action::Noop);
    }

    #[test]
    fn parse_wq() {
        assert_eq!(parse_command("wq"), Action::Save(None));
    }

    #[test]
    fn parse_help_no_topic() {
        assert_eq!(parse_command("help"), Action::ShowHelp(None));
    }

    #[test]
    fn parse_help_with_topic() {
        assert_eq!(
            parse_command("help dd"),
            Action::ShowHelp(Some("dd".into()))
        );
    }

    #[test]
    fn parse_help_with_command_topic() {
        assert_eq!(
            parse_command("help :w"),
            Action::ShowHelp(Some(":w".into()))
        );
    }

    #[test]
    fn parse_set_delimiter_pipe() {
        assert_eq!(parse_command("set delimiter=|"), Action::SetDelimiter(b'|'));
    }

    #[test]
    fn parse_set_delimiter_semicolon() {
        assert_eq!(parse_command("set delimiter=;"), Action::SetDelimiter(b';'));
    }

    #[test]
    fn parse_set_delimiter_tab() {
        assert_eq!(
            parse_command("set delimiter=\t"),
            Action::SetDelimiter(b'\t')
        );
    }

    #[test]
    fn parse_set_delimiter_empty_is_error() {
        assert!(matches!(
            parse_command("set delimiter="),
            Action::SetStatus(_)
        ));
    }

    #[test]
    fn parse_set_delimiter_alphanumeric_is_error() {
        assert!(matches!(
            parse_command("set delimiter=a"),
            Action::SetStatus(_)
        ));
        assert!(matches!(
            parse_command("set delimiter=1"),
            Action::SetStatus(_)
        ));
    }

    #[test]
    fn parse_set_delimiter_multi_char_is_error() {
        assert!(matches!(
            parse_command("set delimiter=||"),
            Action::SetStatus(_)
        ));
    }

    #[test]
    fn parse_set_delimiter_non_ascii_is_error() {
        assert!(matches!(
            parse_command("set delimiter=€"),
            Action::SetStatus(_)
        ));
    }

    #[test]
    fn parse_quit_with_trailing_space() {
        // Trailing whitespace must be tolerated (Vim behaviour)
        assert_eq!(parse_command("q "), Action::Quit { force: false });
        assert_eq!(parse_command("wq "), Action::Save(None));
    }

    #[test]
    fn parse_set_delimiter_quote_is_error() {
        assert!(matches!(
            parse_command("set delimiter=\""),
            Action::SetStatus(_)
        ));
    }

    #[test]
    fn parse_set_delimiter_space_is_error() {
        assert!(matches!(
            parse_command("set delimiter= "),
            Action::SetStatus(_)
        ));
    }

    #[test]
    fn parse_set_delimiter_nul_is_error() {
        assert!(matches!(
            parse_command("set delimiter=\0"),
            Action::SetStatus(_)
        ));
    }

    #[test]
    fn parse_set_mouse_on() {
        assert_eq!(parse_command("set mouse on"), Action::SetMouse(true));
    }

    #[test]
    fn parse_set_mouse_off() {
        assert_eq!(parse_command("set mouse off"), Action::SetMouse(false));
    }

    #[test]
    fn parse_set_mouse_bogus_returns_status_error() {
        let Action::SetStatus(msg) = parse_command("set mouse bogus") else {
            panic!("expected SetStatus");
        };
        assert!(msg.contains("set mouse"), "got: {msg}");
    }

    #[test]
    fn parse_set_mouse_toggle() {
        assert_eq!(parse_command("set mouse toggle"), Action::ToggleMouse);
    }

    #[test]
    fn parse_set_mousepad_is_not_set_mouse() {
        // Ensure `set mouse` doesn't swallow longer commands.
        assert!(matches!(parse_command("set mousepad"), Action::Noop));
    }

    #[test]
    fn parse_set_mouse_extra_whitespace() {
        assert_eq!(parse_command("set mouse   on"), Action::SetMouse(true));
        assert_eq!(parse_command("set mouse  toggle"), Action::ToggleMouse);
    }

    #[test]
    fn parse_set_width() {
        assert_eq!(
            parse_command("set width=20"),
            Action::SetColumnWidth {
                col: None,
                width: 20
            }
        );
        assert_eq!(
            parse_command("set width= 7 "),
            Action::SetColumnWidth {
                col: None,
                width: 7
            }
        );
    }

    #[test]
    fn parse_set_width_auto() {
        for input in ["set width=auto", "set width= AUTO ", "set width=Auto"] {
            assert_eq!(
                parse_command(input),
                Action::AutoFitColumnWidth { col: None },
                "{input:?}"
            );
        }
        assert!(matches!(
            parse_command("set width=autos"),
            Action::SetStatus(_)
        ));
    }

    #[test]
    fn parse_set_width_accepts_limits() {
        for width in [MIN_COL_WIDTH, MAX_COL_WIDTH] {
            assert_eq!(
                parse_command(&format!("set width={width}")),
                Action::SetColumnWidth { col: None, width }
            );
        }
    }

    #[test]
    fn parse_set_width_rejects_invalid_values() {
        for input in [
            "set width=",
            "set width=0",
            "set width=201",
            "set width=-3",
            "set width=abc",
            "set width=1.5",
            "set width=99999999",
            "set width",
        ] {
            assert!(
                matches!(parse_command(input), Action::SetStatus(_)),
                "{input:?} should be rejected"
            );
        }
    }

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn command_esc_cancels() {
        assert_eq!(
            handle_command_key(key(KeyCode::Esc), ""),
            CommandAction::Cancel
        );
    }

    #[test]
    fn command_enter_executes() {
        assert_eq!(
            handle_command_key(key(KeyCode::Enter), "w"),
            CommandAction::Execute("w".into())
        );
    }

    #[test]
    fn command_char_inserts() {
        assert_eq!(
            handle_command_key(key(KeyCode::Char('q')), ""),
            CommandAction::InsertChar('q')
        );
    }

    #[test]
    fn submit_colon_routes_to_parse_command() {
        assert_eq!(
            submit(CommandKind::Colon, "q"),
            Action::Quit { force: false }
        );
    }

    #[test]
    fn submit_slash_dispatches_forward_search() {
        assert_eq!(
            submit(CommandKind::Slash, "foo"),
            Action::Search {
                pattern: "foo".into(),
                direction: SearchDirection::Forward,
            }
        );
    }

    #[test]
    fn submit_question_dispatches_backward_search() {
        assert_eq!(
            submit(CommandKind::Question, "bar"),
            Action::Search {
                pattern: "bar".into(),
                direction: SearchDirection::Backward,
            }
        );
    }

    #[test]
    fn submit_empty_search_is_noop() {
        assert_eq!(submit(CommandKind::Slash, ""), Action::Noop);
        assert_eq!(submit(CommandKind::Question, "   "), Action::Noop);
    }

    #[test]
    fn submit_search_trims_whitespace() {
        assert_eq!(
            submit(CommandKind::Slash, "  hello  "),
            Action::Search {
                pattern: "hello".into(),
                direction: SearchDirection::Forward,
            }
        );
    }
}
