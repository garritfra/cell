mod keymap;

use crate::action::Action;
use crate::app::App;
use cell_sheet_core::help::HelpEntry;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use keymap::{parse_keys, Binding, Run, COUNT_HELP, NORMAL_KEYMAP};
use std::sync::OnceLock;

/// Cap the count buffer at a sane upper bound. Vim accepts huge counts
/// (and most ops degrade to "until end of buffer"), but we don't want a
/// stray `9999999999G` to wedge the loop, allocate gigantic vecs in
/// `dd` / `yy`, or overflow `usize` on 32-bit targets.
const COUNT_CAP: usize = 1_000_000;

/// One keypress, normalized for keymap lookup. Modifiers other than Ctrl
/// are ignored, so Shift+g arrives as `Char('G')`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Ctrl(char),
    Code(KeyCode),
}

impl Key {
    fn from_event(event: KeyEvent) -> Self {
        match event.code {
            KeyCode::Char(c) if event.modifiers.contains(KeyModifiers::CONTROL) => Key::Ctrl(c),
            KeyCode::Char(c) => Key::Char(c),
            code => Key::Code(code),
        }
    }
}

/// The counts typed before a binding fired. `outer` is typed before the
/// first key (`5dd`), `motion` after an operator key (`d3j`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Count {
    outer: Option<usize>,
    motion: Option<usize>,
}

impl Count {
    /// The outer count, defaulting to 1.
    fn or_one(self) -> usize {
        self.outer.unwrap_or(1).max(1)
    }

    /// The outer count, if one was typed (`5G` vs `G`).
    fn typed(self) -> Option<usize> {
        self.outer
    }

    /// Outer × motion count, each defaulting to 1: `5d2j` → 10.
    fn with_motion(self) -> usize {
        self.or_one()
            .saturating_mul(self.motion.unwrap_or(1).max(1))
    }

    fn width_step(self) -> i32 {
        self.or_one().min(i32::MAX as usize) as i32
    }
}

enum Lookup {
    Exact(&'static Binding),
    Prefix,
    None,
}

fn keymap() -> &'static [(Vec<Key>, &'static Binding)] {
    static TABLE: OnceLock<Vec<(Vec<Key>, &'static Binding)>> = OnceLock::new();
    TABLE.get_or_init(|| {
        NORMAL_KEYMAP
            .iter()
            .flat_map(|binding| {
                binding.keys.iter().map(move |spec| {
                    let keys = parse_keys(spec)
                        .unwrap_or_else(|| panic!("invalid key notation `{spec}` in keymap"));
                    (keys, binding)
                })
            })
            .collect()
    })
}

fn lookup(pending: &[Key]) -> Lookup {
    let mut is_prefix = false;
    for (keys, binding) in keymap() {
        if keys.as_slice() == pending {
            return Lookup::Exact(binding);
        }
        is_prefix |= keys.starts_with(pending);
    }
    if is_prefix {
        Lookup::Prefix
    } else {
        Lookup::None
    }
}

/// Help entries for Normal mode, in display order.
pub fn help_entries() -> impl Iterator<Item = &'static HelpEntry> {
    std::iter::once(&COUNT_HELP).chain(NORMAL_KEYMAP.iter().map(|binding| &binding.help))
}

pub struct NormalState {
    /// Keys of a partially typed sequence (`g`, `gu`, `d`, `m`).
    pending: Vec<Key>,
    /// Vim-style numeric count prefix accumulated from digit keys. `None`
    /// means "no count typed" — most commands then use a default of 1.
    /// `0` only starts a count *after* the first non-zero digit; before
    /// that, `0` is the `goto-first-column` motion.
    pending_count: Option<usize>,
    /// Count typed *after* an operator key in operator-pending mode (e.g.
    /// the `3` in `d3j`). When both `pending_count` (outer) and this inner
    /// count are present, they are multiplied: `5d2j` → effective count 10.
    pending_motion_count: Option<usize>,
}

impl NormalState {
    pub fn new() -> Self {
        NormalState {
            pending: Vec::new(),
            pending_count: None,
            pending_motion_count: None,
        }
    }

    /// Snapshot of the current pending count (for `showcmd`-style status
    /// rendering). Does not consume.
    pub fn pending_count(&self) -> Option<usize> {
        self.pending_count
    }

    /// The partially typed key sequence (for `showcmd`-style status
    /// rendering), e.g. `"g"` or `"gu"`.
    pub fn pending_keys(&self) -> String {
        self.pending
            .iter()
            .map(|key| match key {
                Key::Char(c) => c.to_string(),
                Key::Ctrl(c) => format!("^{}", c.to_ascii_uppercase()),
                Key::Code(_) => String::new(),
            })
            .collect()
    }

    fn reset(&mut self) {
        self.pending.clear();
        self.pending_count = None;
        self.pending_motion_count = None;
    }

    fn take_count(&mut self) -> Count {
        let count = Count {
            outer: self.pending_count,
            motion: self.pending_motion_count,
        };
        self.reset();
        count
    }

    fn push_digit(slot: &mut Option<usize>, d: u32) {
        let next = slot
            .unwrap_or(0)
            .saturating_mul(10)
            .saturating_add(d as usize)
            .min(COUNT_CAP);
        *slot = Some(next);
    }

    pub fn handle_key(&mut self, event: KeyEvent, app: &App) -> Action {
        // A binding such as `f` or `m` consumes the next keypress as its
        // argument, regardless of modifier (so `f<Shift+a>` still hits 'A').
        if let Lookup::Exact(Binding {
            run: Run::WithArg(run),
            ..
        }) = lookup(&self.pending)
        {
            self.reset();
            return match event.code {
                KeyCode::Char(c) => run(app, c),
                _ => Action::Noop,
            };
        }

        // Esc clears any partially-typed command (count + pending keys).
        // Match vim: a half-typed `5d` followed by Esc cancels.
        if event.code == KeyCode::Esc {
            self.reset();
            return Action::Noop;
        }

        let key = Key::from_event(event);

        // Digit handling: build up a count prefix.
        // - `1`-`9` always start/extend a count.
        // - `0` is `goto-first-column` ONLY when no count is pending and no
        //   keys are pending; otherwise it extends the count.
        // - When keys are already pending (e.g. after `d`), digits feed
        //   the *motion* count so that `d3j` works as expected.
        if let Key::Char(c) = key {
            if let Some(d) = c.to_digit(10) {
                if !self.pending.is_empty() {
                    Self::push_digit(&mut self.pending_motion_count, d);
                    return Action::Noop;
                }
                if d != 0 || self.pending_count.is_some() {
                    Self::push_digit(&mut self.pending_count, d);
                    return Action::Noop;
                }
            }
        }

        self.pending.push(key);
        match lookup(&self.pending) {
            Lookup::Exact(binding) => match binding.run {
                Run::Now(run) => {
                    let count = self.take_count();
                    run(app, count)
                }
                // Wait for the argument key.
                Run::WithArg(_) => Action::Noop,
            },
            Lookup::Prefix => Action::Noop,
            Lookup::None => {
                // Unknown sequence: reset everything (vim's behavior is to
                // bell-and-cancel) so a stray count isn't applied later.
                self.reset();
                Action::Noop
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::{CaseOp, Direction, Mode, SearchDirection};
    use cell_sheet_core::help::{HelpCategory, HelpRegistry};
    use crossterm::event::KeyEvent;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn ctrl_key(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
    }

    #[test]
    fn hjkl_navigation() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('h')), &app),
            Action::MoveCursor(Direction::Left, 1)
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('j')), &app),
            Action::MoveCursor(Direction::Down, 1)
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('k')), &app),
            Action::MoveCursor(Direction::Up, 1)
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('l')), &app),
            Action::MoveCursor(Direction::Right, 1)
        );
    }

    #[test]
    fn angle_brackets_adjust_cursor_column_width() {
        let mut app = App::new();
        app.cursor = (3, 2);
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('>')), &app),
            Action::AdjustColumnWidth { col: 2, delta: 1 }
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('<')), &app),
            Action::AdjustColumnWidth { col: 2, delta: -1 }
        );
    }

    #[test]
    fn angle_brackets_accept_count_prefix() {
        let app = App::new();
        let mut state = NormalState::new();
        state.handle_key(key(KeyCode::Char('5')), &app);
        assert_eq!(
            state.handle_key(key(KeyCode::Char('>')), &app),
            Action::AdjustColumnWidth { col: 0, delta: 5 }
        );
        state.handle_key(key(KeyCode::Char('1')), &app);
        state.handle_key(key(KeyCode::Char('2')), &app);
        assert_eq!(
            state.handle_key(key(KeyCode::Char('<')), &app),
            Action::AdjustColumnWidth { col: 0, delta: -12 }
        );
        // The count is consumed.
        assert_eq!(
            state.handle_key(key(KeyCode::Char('>')), &app),
            Action::AdjustColumnWidth { col: 0, delta: 1 }
        );
    }

    #[test]
    fn gg_goes_to_first_row() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('g')), &app),
            Action::Noop
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('g')), &app),
            Action::GotoFirstRow
        );
    }

    #[test]
    fn shift_g_goes_to_last_row() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('G')), &app),
            Action::GotoLastRow
        );
    }

    #[test]
    fn dd_deletes_row() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('d')), &app),
            Action::Noop
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('d')), &app),
            Action::DeleteRow { start: 0, count: 1 }
        );
    }

    #[test]
    fn yy_yanks_row() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('y')), &app),
            Action::Noop
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('y')), &app),
            Action::YankRow { start: 0, count: 1 }
        );
    }

    #[test]
    fn i_enters_insert_mode() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('i')), &app),
            Action::ChangeMode(Mode::Insert)
        );
    }

    #[test]
    fn colon_enters_command_mode() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char(':')), &app),
            Action::ChangeMode(Mode::Command)
        );
    }

    #[test]
    fn x_clears_cell() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('x')), &app),
            Action::ClearCell((0, 0))
        );
    }

    #[test]
    fn ctrl_d_half_page_down() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(state.handle_key(ctrl_key('d'), &app), Action::HalfPageDown);
    }

    #[test]
    fn slash_enters_forward_search_prompt() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('/')), &app),
            Action::EnterSearch(SearchDirection::Forward)
        );
    }

    #[test]
    fn question_enters_backward_search_prompt() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('?')), &app),
            Action::EnterSearch(SearchDirection::Backward)
        );
    }

    #[test]
    fn f_then_char_emits_forward_find() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('f')), &app),
            Action::Noop
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('a')), &app),
            Action::FindCharInRow {
                ch: 'a',
                forward: true,
                inclusive: true,
            }
        );
    }

    #[test]
    fn shift_f_then_char_emits_backward_find() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('F')), &app),
            Action::Noop
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('Z')), &app),
            Action::FindCharInRow {
                ch: 'Z',
                forward: false,
                inclusive: true,
            }
        );
    }

    #[test]
    fn pending_find_consumes_only_one_key() {
        let app = App::new();
        let mut state = NormalState::new();
        state.handle_key(key(KeyCode::Char('f')), &app);
        state.handle_key(key(KeyCode::Char('a')), &app);
        // After the find resolves, hjkl should resume working normally.
        assert_eq!(
            state.handle_key(key(KeyCode::Char('l')), &app),
            Action::MoveCursor(Direction::Right, 1)
        );
    }

    #[test]
    fn pending_find_swallows_non_char_keys() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('f')), &app),
            Action::Noop
        );
        // Esc-as-target cancels the find without dispatching anything.
        assert_eq!(state.handle_key(key(KeyCode::Esc), &app), Action::Noop);
        // And it doesn't leave the state stuck.
        assert_eq!(
            state.handle_key(key(KeyCode::Char('h')), &app),
            Action::MoveCursor(Direction::Left, 1)
        );
    }

    #[test]
    fn semicolon_repeats_find() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char(';')), &app),
            Action::RepeatFind { reversed: false }
        );
    }

    #[test]
    fn comma_repeats_find_reversed() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char(',')), &app),
            Action::RepeatFind { reversed: true }
        );
    }

    #[test]
    fn zz_scrolls_cursor_to_center() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('z')), &app),
            Action::Noop
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('z')), &app),
            Action::ScrollCursorCenter
        );
    }

    #[test]
    fn zt_scrolls_cursor_to_top() {
        let app = App::new();
        let mut state = NormalState::new();
        state.handle_key(key(KeyCode::Char('z')), &app);
        assert_eq!(
            state.handle_key(key(KeyCode::Char('t')), &app),
            Action::ScrollCursorTop
        );
    }

    #[test]
    fn zb_scrolls_cursor_to_bottom() {
        let app = App::new();
        let mut state = NormalState::new();
        state.handle_key(key(KeyCode::Char('z')), &app);
        assert_eq!(
            state.handle_key(key(KeyCode::Char('b')), &app),
            Action::ScrollCursorBottom
        );
    }

    #[test]
    fn z_followed_by_unknown_is_noop_and_clears_pending() {
        let app = App::new();
        let mut state = NormalState::new();
        state.handle_key(key(KeyCode::Char('z')), &app);
        assert_eq!(
            state.handle_key(key(KeyCode::Char('q')), &app),
            Action::Noop
        );
        assert!(state.pending.is_empty());
    }

    #[test]
    fn capital_h_m_l_jump_within_viewport() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('H')), &app),
            Action::CursorToViewportTop
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('M')), &app),
            Action::CursorToViewportMiddle
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('L')), &app),
            Action::CursorToViewportBottom
        );
    }

    #[test]
    fn ctrl_e_scrolls_line_down() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(ctrl_key('e'), &app),
            Action::ScrollLineDown
        );
    }

    #[test]
    fn ctrl_y_scrolls_line_up() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(state.handle_key(ctrl_key('y'), &app), Action::ScrollLineUp);
    }

    #[test]
    fn ma_sets_mark() {
        let app = App::new();
        let mut state = NormalState::new();
        state.handle_key(key(KeyCode::Char('m')), &app);
        assert_eq!(
            state.handle_key(key(KeyCode::Char('a')), &app),
            Action::SetMark('a')
        );
    }

    #[test]
    fn apostrophe_a_jumps_line_wise() {
        let app = App::new();
        let mut state = NormalState::new();
        state.handle_key(key(KeyCode::Char('\'')), &app);
        assert_eq!(
            state.handle_key(key(KeyCode::Char('a')), &app),
            Action::JumpToMark {
                name: 'a',
                line_wise: true
            }
        );
    }

    #[test]
    fn backtick_a_jumps_cell_wise() {
        let app = App::new();
        let mut state = NormalState::new();
        state.handle_key(key(KeyCode::Char('`')), &app);
        assert_eq!(
            state.handle_key(key(KeyCode::Char('a')), &app),
            Action::JumpToMark {
                name: 'a',
                line_wise: false
            }
        );
    }

    #[test]
    fn gv_reselects_last_visual() {
        let app = App::new();
        let mut state = NormalState::new();
        state.handle_key(key(KeyCode::Char('g')), &app);
        assert_eq!(
            state.handle_key(key(KeyCode::Char('v')), &app),
            Action::ReselectLastVisual
        );
    }

    #[test]
    fn star_searches_cell_value_forward() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('*')), &app),
            Action::SearchCellValue { backward: false }
        );
    }

    #[test]
    fn hash_searches_cell_value_backward() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('#')), &app),
            Action::SearchCellValue { backward: true }
        );
    }

    #[test]
    fn brace_open_jumps_block_up() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('{')), &app),
            Action::BlockJumpUp
        );
    }

    #[test]
    fn brace_close_jumps_block_down() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('}')), &app),
            Action::BlockJumpDown
        );
    }

    #[test]
    fn ctrl_o_jumps_back() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(state.handle_key(ctrl_key('o'), &app), Action::JumpBack);
    }

    #[test]
    fn ctrl_a_emits_adjust_number_increment() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(ctrl_key('a'), &app),
            Action::AdjustNumber {
                pos: (0, 0),
                delta: 1
            }
        );
    }

    #[test]
    fn ctrl_x_emits_adjust_number_decrement() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(ctrl_key('x'), &app),
            Action::AdjustNumber {
                pos: (0, 0),
                delta: -1
            }
        );
    }

    #[test]
    fn count_ctrl_a_uses_count_as_delta() {
        let app = App::new();
        let mut state = NormalState::new();
        let _ = state.handle_key(key(KeyCode::Char('5')), &app);
        assert_eq!(
            state.handle_key(ctrl_key('a'), &app),
            Action::AdjustNumber {
                pos: (0, 0),
                delta: 5
            }
        );
        assert!(state.pending_count.is_none(), "count must be consumed");
    }

    #[test]
    fn count_ctrl_x_uses_count_as_negative_delta() {
        let app = App::new();
        let mut state = NormalState::new();
        let _ = state.handle_key(key(KeyCode::Char('3')), &app);
        assert_eq!(
            state.handle_key(ctrl_key('x'), &app),
            Action::AdjustNumber {
                pos: (0, 0),
                delta: -3
            }
        );
        assert!(state.pending_count.is_none(), "count must be consumed");
    }

    #[test]
    fn tab_jumps_forward() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Tab), &app),
            Action::JumpForward
        );
    }

    #[test]
    fn dot_emits_repeat_last_change() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('.')), &app),
            Action::RepeatLastChange
        );
    }

    #[test]
    fn mark_rejects_non_lowercase_char() {
        let app = App::new();
        let mut state = NormalState::new();
        state.handle_key(key(KeyCode::Char('m')), &app);
        assert_eq!(
            state.handle_key(key(KeyCode::Char('A')), &app),
            Action::Noop
        );
    }

    // --- count prefix tests ----------------------------------------------

    fn feed(state: &mut NormalState, app: &App, keys: &str) -> Action {
        let mut last = Action::Noop;
        for c in keys.chars() {
            last = state.handle_key(key(KeyCode::Char(c)), app);
        }
        last
    }

    #[test]
    fn single_digit_count_repeats_motion() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            feed(&mut state, &app, "5j"),
            Action::MoveCursor(Direction::Down, 5)
        );
        assert!(state.pending_count.is_none(), "count must be consumed");
    }

    #[test]
    fn multi_digit_count_repeats_motion() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            feed(&mut state, &app, "42k"),
            Action::MoveCursor(Direction::Up, 42)
        );
    }

    #[test]
    fn zero_after_digit_extends_count_not_first_col() {
        let app = App::new();
        let mut state = NormalState::new();
        // `10j` must move down 10, not move to first column then down 1.
        assert_eq!(
            state.handle_key(key(KeyCode::Char('1')), &app),
            Action::Noop
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('0')), &app),
            Action::Noop
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('j')), &app),
            Action::MoveCursor(Direction::Down, 10)
        );
    }

    #[test]
    fn zero_alone_is_first_col() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('0')), &app),
            Action::GotoFirstCol
        );
        assert!(state.pending_count.is_none());
    }

    #[test]
    fn count_then_g_jumps_to_specific_row() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(feed(&mut state, &app, "5G"), Action::GotoRow(5));
    }

    #[test]
    fn bare_g_still_goes_to_last_row() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('G')), &app),
            Action::GotoLastRow
        );
    }

    #[test]
    fn count_then_gg_jumps_to_specific_row() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(feed(&mut state, &app, "7gg"), Action::GotoRow(7));
    }

    #[test]
    fn bare_gg_still_goes_to_first_row() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(feed(&mut state, &app, "gg"), Action::GotoFirstRow);
    }

    #[test]
    fn count_dd_deletes_n_rows() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            feed(&mut state, &app, "3dd"),
            Action::DeleteRow { start: 0, count: 3 }
        );
    }

    #[test]
    fn count_yy_yanks_n_rows() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            feed(&mut state, &app, "4yy"),
            Action::YankRow { start: 0, count: 4 }
        );
    }

    #[test]
    fn count_w_and_b() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(feed(&mut state, &app, "3w"), Action::NextNonEmpty(3));
        assert_eq!(feed(&mut state, &app, "2b"), Action::PrevNonEmpty(2));
    }

    #[test]
    fn count_resets_after_action() {
        let app = App::new();
        let mut state = NormalState::new();
        let _ = feed(&mut state, &app, "5j");
        // Next key without a count should be 1.
        assert_eq!(
            state.handle_key(key(KeyCode::Char('j')), &app),
            Action::MoveCursor(Direction::Down, 1)
        );
    }

    #[test]
    fn count_discarded_by_non_counted_command() {
        let app = App::new();
        let mut state = NormalState::new();
        // `5i` enters insert mode and silently drops the count.
        let action = feed(&mut state, &app, "5i");
        assert_eq!(action, Action::ChangeMode(Mode::Insert));
        assert!(state.pending_count.is_none());
    }

    #[test]
    fn esc_clears_pending_count_and_op() {
        let app = App::new();
        let mut state = NormalState::new();
        let _ = state.handle_key(key(KeyCode::Char('5')), &app);
        let _ = state.handle_key(key(KeyCode::Char('d')), &app);
        assert_eq!(state.pending_count, Some(5));
        assert_eq!(state.pending_keys(), "d");
        let _ = state.handle_key(key(KeyCode::Esc), &app);
        assert!(state.pending_count.is_none());
        assert!(state.pending.is_empty());
        assert!(state.pending_motion_count.is_none());
    }

    #[test]
    fn count_is_capped() {
        let app = App::new();
        let mut state = NormalState::new();
        // 10 nines = 9_999_999_999 — must clamp to COUNT_CAP.
        let huge = "9999999999j";
        let action = feed(&mut state, &app, huge);
        assert_eq!(action, Action::MoveCursor(Direction::Down, COUNT_CAP));
    }

    #[test]
    fn unknown_key_resets_count() {
        let app = App::new();
        let mut state = NormalState::new();
        let _ = state.handle_key(key(KeyCode::Char('5')), &app);
        // An unbound key (Tab is here used in the outer digit path where it is unrecognised as a digit).
        // Use BackTab which is not bound in normal mode.
        let _ = state.handle_key(key(KeyCode::BackTab), &app);
        assert!(state.pending_count.is_none());
        // Next motion should NOT carry the orphaned 5.
        assert_eq!(
            state.handle_key(key(KeyCode::Char('j')), &app),
            Action::MoveCursor(Direction::Down, 1)
        );
    }

    #[test]
    fn ctrl_combo_clears_count() {
        let app = App::new();
        let mut state = NormalState::new();
        let _ = state.handle_key(key(KeyCode::Char('5')), &app);
        // Ctrl-d shouldn't smuggle the count along.
        let _ = state.handle_key(ctrl_key('d'), &app);
        assert!(state.pending_count.is_none());
    }

    #[test]
    fn count_carries_through_pending_operator() {
        let app = App::new();
        let mut state = NormalState::new();
        // `5` `d` `d` — count must persist past the pending `d`.
        let _ = state.handle_key(key(KeyCode::Char('5')), &app);
        assert_eq!(state.pending_count, Some(5));
        let _ = state.handle_key(key(KeyCode::Char('d')), &app);
        assert_eq!(state.pending_count, Some(5), "count survives pending op");
        assert_eq!(
            state.handle_key(key(KeyCode::Char('d')), &app),
            Action::DeleteRow { start: 0, count: 5 }
        );
    }

    #[test]
    fn pending_count_accessor() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(state.pending_count(), None);
        let _ = state.handle_key(key(KeyCode::Char('1')), &app);
        let _ = state.handle_key(key(KeyCode::Char('2')), &app);
        assert_eq!(state.pending_count(), Some(12));
    }

    #[test]
    fn pending_keys_accessor() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(state.pending_keys(), "");
        let _ = state.handle_key(key(KeyCode::Char('d')), &app);
        assert_eq!(state.pending_keys(), "d");
    }

    // --- operator-pending + motion tests ---------------------------------

    #[test]
    fn d_j_clears_rows_downward() {
        // `d3j` from row 0 clears rows 0..=3 (inclusive).
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            feed(&mut state, &app, "d3j"),
            Action::ClearRange {
                start: (0, 0),
                end: (3, usize::MAX),
            }
        );
    }

    #[test]
    fn d_k_clears_rows_upward() {
        // `d2k` from row 5 clears rows 3..=5.
        let mut app = App::new();
        app.cursor = (5, 0);
        let mut state = NormalState::new();
        assert_eq!(
            feed(&mut state, &app, "d2k"),
            Action::ClearRange {
                start: (3, 0),
                end: (5, usize::MAX),
            }
        );
    }

    #[test]
    fn d_l_clears_cells_rightward() {
        // `d3l` from (0, 0) clears cells (0,0) through (0,3).
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            feed(&mut state, &app, "d3l"),
            Action::ClearRange {
                start: (0, 0),
                end: (0, 3),
            }
        );
    }

    #[test]
    fn y_l_yanks_cells_rightward() {
        // `y3l` from (0, 0) yanks cells (0,0) through (0,3).
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            feed(&mut state, &app, "y3l"),
            Action::YankRange {
                start: (0, 0),
                end: (0, 3),
            }
        );
    }

    #[test]
    fn y_j_yanks_rows_downward() {
        // `y2j` from row 1 yanks rows 1..=3.
        let mut app = App::new();
        app.cursor = (1, 2);
        let mut state = NormalState::new();
        assert_eq!(
            feed(&mut state, &app, "y2j"),
            Action::YankRange {
                start: (1, 0),
                end: (3, usize::MAX),
            }
        );
    }

    #[test]
    fn outer_inner_count_multiplication() {
        // `5d2j` — outer=5, inner=2, effective=10 → clears rows 0..=10.
        let app = App::new();
        let mut state = NormalState::new();
        let _ = state.handle_key(key(KeyCode::Char('5')), &app);
        let _ = state.handle_key(key(KeyCode::Char('d')), &app);
        let _ = state.handle_key(key(KeyCode::Char('2')), &app);
        assert_eq!(state.pending_motion_count, Some(2));
        let action = state.handle_key(key(KeyCode::Char('j')), &app);
        assert_eq!(
            action,
            Action::ClearRange {
                start: (0, 0),
                end: (10, usize::MAX),
            }
        );
        assert!(state.pending_count.is_none());
        assert!(state.pending_motion_count.is_none());
    }

    #[test]
    fn operator_no_motion_count_defaults_to_one() {
        // `dj` with no count clears 1 row below (rows 0..=1).
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            feed(&mut state, &app, "dj"),
            Action::ClearRange {
                start: (0, 0),
                end: (1, usize::MAX),
            }
        );
    }

    #[test]
    fn operator_then_esc_cancels_cleanly() {
        // `d5` then Esc: all state cleared, next `j` behaves normally.
        let app = App::new();
        let mut state = NormalState::new();
        let _ = state.handle_key(key(KeyCode::Char('d')), &app);
        let _ = state.handle_key(key(KeyCode::Char('5')), &app);
        assert_eq!(state.pending_keys(), "d");
        assert_eq!(state.pending_motion_count, Some(5));
        let _ = state.handle_key(key(KeyCode::Esc), &app);
        assert!(state.pending.is_empty());
        assert!(state.pending_count.is_none());
        assert!(state.pending_motion_count.is_none());
        // Next keypress should not carry any orphaned counts.
        assert_eq!(
            state.handle_key(key(KeyCode::Char('j')), &app),
            Action::MoveCursor(Direction::Down, 1)
        );
    }

    #[test]
    fn motion_digit_does_not_affect_outer_count() {
        // `5d3j`: outer count (5) and motion count (3) multiply → 15 rows.
        let app = App::new();
        let mut state = NormalState::new();
        let _ = state.handle_key(key(KeyCode::Char('5')), &app);
        assert_eq!(state.pending_count, Some(5));
        let _ = state.handle_key(key(KeyCode::Char('d')), &app);
        assert_eq!(state.pending_count, Some(5), "outer count survives 'd'");
        let _ = state.handle_key(key(KeyCode::Char('3')), &app);
        assert_eq!(
            state.pending_count,
            Some(5),
            "outer count unchanged by motion digit"
        );
        assert_eq!(state.pending_motion_count, Some(3));
        let action = state.handle_key(key(KeyCode::Char('j')), &app);
        assert_eq!(
            action,
            Action::ClearRange {
                start: (0, 0),
                end: (15, usize::MAX),
            }
        );
    }

    // --- case-op key-binding tests ----------------------------------------

    #[test]
    fn tilde_emits_toggle_first() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('~')), &app),
            Action::CaseOpCell {
                pos: (0, 0),
                op: CaseOp::ToggleFirst,
            }
        );
    }

    #[test]
    fn guu_emits_to_lower() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('g')), &app),
            Action::Noop
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('u')), &app),
            Action::Noop
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('u')), &app),
            Action::CaseOpCell {
                pos: (0, 0),
                op: CaseOp::ToLower,
            }
        );
    }

    #[test]
    fn guu_emits_to_lower_cursor_set() {
        let mut app = App::new();
        app.cursor = (2, 3);
        let mut state = NormalState::new();
        feed(&mut state, &app, "gu");
        assert_eq!(
            state.handle_key(key(KeyCode::Char('u')), &app),
            Action::CaseOpCell {
                pos: (2, 3),
                op: CaseOp::ToLower,
            }
        );
    }

    #[test]
    fn g_upper_u_u_emits_to_upper() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('g')), &app),
            Action::Noop
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('U')), &app),
            Action::Noop
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('U')), &app),
            Action::CaseOpCell {
                pos: (0, 0),
                op: CaseOp::ToUpper,
            }
        );
    }

    #[test]
    fn g_tilde_tilde_emits_toggle_all() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('g')), &app),
            Action::Noop
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('~')), &app),
            Action::Noop
        );
        assert_eq!(
            state.handle_key(key(KeyCode::Char('~')), &app),
            Action::CaseOpCell {
                pos: (0, 0),
                op: CaseOp::ToggleAll,
            }
        );
    }

    #[test]
    fn gu_followed_by_non_u_is_noop() {
        let app = App::new();
        let mut state = NormalState::new();
        feed(&mut state, &app, "gu");
        assert_eq!(
            state.handle_key(key(KeyCode::Char('x')), &app),
            Action::Noop
        );
        assert!(state.pending.is_empty());
    }

    #[test]
    fn arrow_keys_move_cursor_with_count() {
        let app = App::new();
        let mut state = NormalState::new();
        for (code, dir) in [
            (KeyCode::Left, Direction::Left),
            (KeyCode::Down, Direction::Down),
            (KeyCode::Up, Direction::Up),
            (KeyCode::Right, Direction::Right),
        ] {
            state.handle_key(key(KeyCode::Char('3')), &app);
            assert_eq!(
                state.handle_key(key(code), &app),
                Action::MoveCursor(dir, 3)
            );
        }
    }

    #[test]
    fn ctrl_i_jumps_forward() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(state.handle_key(ctrl_key('i'), &app), Action::JumpForward);
    }

    #[test]
    fn pending_keys_shows_whole_sequence() {
        let app = App::new();
        let mut state = NormalState::new();
        feed(&mut state, &app, "gu");
        assert_eq!(state.pending_keys(), "gu");
    }

    #[test]
    fn ctrl_key_after_prefix_cancels_sequence() {
        let app = App::new();
        let mut state = NormalState::new();
        state.handle_key(key(KeyCode::Char('g')), &app);
        assert_eq!(state.handle_key(ctrl_key('d'), &app), Action::Noop);
        assert!(state.pending.is_empty());
    }

    // --- keymap structure ------------------------------------------------

    #[test]
    fn every_key_notation_parses() {
        for binding in NORMAL_KEYMAP {
            for spec in binding.keys {
                assert!(parse_keys(spec).is_some(), "invalid key notation `{spec}`");
            }
        }
    }

    #[test]
    fn binding_keys_are_help_tags() {
        for binding in NORMAL_KEYMAP {
            for spec in binding.keys {
                assert!(
                    binding.help.tags.contains(spec),
                    "key `{spec}` is not a tag of its help entry, so `:help {spec}` would fail"
                );
            }
        }
    }

    #[test]
    fn help_entries_are_in_normal_category() {
        for entry in help_entries() {
            assert_eq!(
                entry.category,
                HelpCategory::Normal,
                "help entry {:?} is not in the Normal category",
                entry.tags
            );
        }
    }

    #[test]
    fn no_key_sequence_shadows_another() {
        let table = keymap();
        for (i, (a, _)) in table.iter().enumerate() {
            for (j, (b, _)) in table.iter().enumerate() {
                assert!(
                    i == j || !b.starts_with(a),
                    "key sequence {a:?} is bound twice or makes {b:?} unreachable"
                );
            }
        }
    }

    // --- r{char} replace ---------------------------------------------------

    #[test]
    fn r_then_char_edits_cursor_cell() {
        let mut app = App::new();
        app.cursor = (2, 1);
        let mut state = NormalState::new();
        assert_eq!(
            state.handle_key(key(KeyCode::Char('r')), &app),
            Action::Noop
        );
        assert_eq!(state.pending_keys(), "r");
        assert_eq!(
            state.handle_key(key(KeyCode::Char('x')), &app),
            Action::EditCell((2, 1), "x".into())
        );
        assert_eq!(state.pending_keys(), "");
    }

    #[test]
    fn r_then_digit_replaces_instead_of_counting() {
        let app = App::new();
        let mut state = NormalState::new();
        assert_eq!(
            feed(&mut state, &app, "3r5"),
            Action::EditCell((0, 0), "5".into())
        );
        assert!(state.pending_count().is_none());
        assert_eq!(
            state.handle_key(key(KeyCode::Char('j')), &app),
            Action::MoveCursor(Direction::Down, 1)
        );
    }

    #[test]
    fn r_accepts_shifted_and_command_chars() {
        let app = App::new();
        let mut state = NormalState::new();
        for c in ['A', 'r', ':', 'd', '0'] {
            state.handle_key(key(KeyCode::Char('r')), &app);
            assert_eq!(
                state.handle_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::SHIFT), &app),
                Action::EditCell((0, 0), c.to_string())
            );
        }
    }

    #[test]
    fn r_then_esc_cancels_cleanly() {
        let app = App::new();
        let mut state = NormalState::new();
        feed(&mut state, &app, "3r");
        assert_eq!(state.handle_key(key(KeyCode::Esc), &app), Action::Noop);
        assert_eq!(state.pending_keys(), "");
        assert!(state.pending_count().is_none());
        assert_eq!(
            state.handle_key(key(KeyCode::Char('j')), &app),
            Action::MoveCursor(Direction::Down, 1)
        );
    }

    #[test]
    fn registry_includes_keymap_entries() {
        let registry = HelpRegistry::with_keymap(help_entries());
        for tag in ["count", "gg", "Ctrl+O", "Tab", ":", "Left", "guu"] {
            let entry = registry
                .find(tag)
                .unwrap_or_else(|| panic!("missing help for `{tag}`"));
            assert_eq!(entry.category, HelpCategory::Normal, "`{tag}`");
        }
    }
}
