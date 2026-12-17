use super::{apply_case_op, App};
use crate::action::{Action, CaseOp, CommandKind, Direction, Mode};
use crate::clipboard::Register;
use crate::file_format::FileFormat;
use crate::mode::command::invalid_width_message;
use crate::undo::UndoEntry;
use cell_sheet_core::model::{CellPos, MAX_COL_WIDTH, MIN_COL_WIDTH};

impl App {
    pub fn process_action(&mut self, action: Action) {
        // Any other action ends a border drag whose mouse-up was lost, so
        // the drag's undo step lands before the new action's.
        if !matches!(
            action,
            Action::Noop | Action::ResizeColumnDrag { .. } | Action::ResizeColumnEnd
        ) {
            self.finish_column_resize();
        }
        match action {
            Action::Noop => {}
            Action::MoveCursor(dir, count) => {
                let count = count.max(1);
                let (row, col) = self.cursor;
                self.cursor = match dir {
                    Direction::Up => (row.saturating_sub(count), col),
                    Direction::Down => (row.saturating_add(count), col),
                    Direction::Left => (row, col.saturating_sub(count)),
                    Direction::Right => (row, col.saturating_add(count)),
                };
                self.viewport
                    .ensure_visible(self.cursor, &self.sheet.col_widths);
            }
            Action::MoveCursorTo(pos) => {
                self.record_jump();
                self.cursor = pos;
                self.viewport
                    .ensure_visible(self.cursor, &self.sheet.col_widths);
            }
            Action::EditCell(pos, raw) => {
                let old_raw = self
                    .sheet
                    .get_cell(pos)
                    .map(|c| c.raw.clone())
                    .unwrap_or_default();
                self.undo_stack.push(UndoEntry::CellEdit {
                    pos,
                    old_raw,
                    new_raw: raw.clone(),
                });
                self.set_cell_raw(pos, &raw);
                if self.batch_depth == 0 {
                    self.recalculate();
                }
                self.dirty = true;
                self.last_change = Some(Action::EditCell(pos, raw));
            }
            Action::ChangeMode(mode) => {
                if mode == Mode::Normal {
                    self.command.selection = None;
                }
                if mode == Mode::Insert {
                    self.insert_buffer = self
                        .sheet
                        .get_cell(self.cursor)
                        .map(|c| c.raw.clone())
                        .unwrap_or_default();
                }
                if mode == Mode::Command {
                    self.command.enter(CommandKind::Colon);
                }
                self.mode = mode;
            }
            Action::EnterVisualCommand { source, start, end } => {
                self.command.enter(CommandKind::Colon);
                self.command.selection =
                    Some(crate::command_state::CommandSelection { source, start, end });
                self.mode = Mode::Command;
            }
            Action::Quit { force } => {
                if !force && self.dirty {
                    self.status
                        .set("No write since last change (use :q! to override)");
                } else {
                    self.should_quit = true;
                }
            }
            Action::ClearCell(pos) => {
                let old_raw = self
                    .sheet
                    .get_cell(pos)
                    .map(|c| c.raw.clone())
                    .unwrap_or_default();
                if !old_raw.is_empty() {
                    self.undo_stack.push(UndoEntry::CellEdit {
                        pos,
                        old_raw,
                        new_raw: String::new(),
                    });
                    self.write_cell_raw(pos, "");
                    if self.batch_depth == 0 {
                        self.recalculate();
                    }
                    self.dirty = true;
                }
                self.last_change = Some(Action::ClearCell(pos));
            }
            Action::ChangeCell(pos) => {
                let old_raw = self
                    .sheet
                    .get_cell(pos)
                    .map(|c| c.raw.clone())
                    .unwrap_or_default();
                if !old_raw.is_empty() {
                    self.undo_stack.push(UndoEntry::CellEdit {
                        pos,
                        old_raw,
                        new_raw: String::new(),
                    });
                    self.write_cell_raw(pos, "");
                    if self.batch_depth == 0 {
                        self.recalculate();
                    }
                    self.dirty = true;
                }
                self.insert_buffer = String::new();
                self.mode = Mode::Insert;
            }
            Action::ChangeRange { start, end } => {
                let max_col = end.1.min(self.sheet.col_count.saturating_sub(1));
                let mut changes = Vec::new();
                self.begin_batch();
                for row in start.0..=end.0 {
                    for col in start.1..=max_col {
                        let old_raw = self
                            .sheet
                            .get_cell((row, col))
                            .map(|c| c.raw.clone())
                            .unwrap_or_default();
                        if !old_raw.is_empty() {
                            changes.push(((row, col), old_raw, String::new()));
                            self.write_cell_raw((row, col), "");
                        }
                    }
                }
                if !changes.is_empty() {
                    self.undo_stack.push(UndoEntry::MultiCellEdit { changes });
                    self.dirty = true;
                }
                self.commit_batch();
                self.insert_buffer = String::new();
                self.mode = Mode::Insert;
            }
            Action::GotoFirstRow => {
                self.record_jump();
                self.cursor = (0, self.cursor.1);
                self.viewport
                    .ensure_visible(self.cursor, &self.sheet.col_widths);
            }
            Action::GotoLastRow => {
                self.record_jump();
                let last = if self.sheet.row_count > 0 {
                    self.sheet.row_count - 1
                } else {
                    0
                };
                self.cursor = (last, self.cursor.1);
                self.viewport
                    .ensure_visible(self.cursor, &self.sheet.col_widths);
            }
            Action::GotoRow(target_1based) => {
                self.record_jump();
                let row = target_1based.saturating_sub(1);
                self.cursor = (row, self.cursor.1);
                self.viewport
                    .ensure_visible(self.cursor, &self.sheet.col_widths);
            }
            Action::GotoFirstCol => {
                self.cursor = (self.cursor.0, 0);
                self.viewport
                    .ensure_visible(self.cursor, &self.sheet.col_widths);
            }
            Action::GotoLastCol => {
                let last = if self.sheet.col_count > 0 {
                    self.sheet.col_count - 1
                } else {
                    0
                };
                self.cursor = (self.cursor.0, last);
                self.viewport
                    .ensure_visible(self.cursor, &self.sheet.col_widths);
            }
            Action::HalfPageDown => {
                self.cursor.0 += self.viewport.visible_rows / 2;
                self.viewport
                    .ensure_visible(self.cursor, &self.sheet.col_widths);
            }
            Action::HalfPageUp => {
                self.cursor.0 = self.cursor.0.saturating_sub(self.viewport.visible_rows / 2);
                self.viewport
                    .ensure_visible(self.cursor, &self.sheet.col_widths);
            }
            Action::PageDown => {
                self.cursor.0 += self.viewport.visible_rows;
                self.viewport
                    .ensure_visible(self.cursor, &self.sheet.col_widths);
            }
            Action::PageUp => {
                self.cursor.0 = self.cursor.0.saturating_sub(self.viewport.visible_rows);
                self.viewport
                    .ensure_visible(self.cursor, &self.sheet.col_widths);
            }
            Action::Undo => {
                if let Some(entry) = self.undo_stack.undo() {
                    self.apply_undo_entry(&entry, false);
                    self.dirty = true;
                }
            }
            Action::Redo => {
                if let Some(entry) = self.undo_stack.redo() {
                    self.apply_undo_entry(&entry, true);
                    self.dirty = true;
                }
            }
            Action::Save(path_opt) => {
                let path = path_opt.or(self.file_path.clone());
                if let Some(path) = path {
                    let format = Self::format_from_path(&path);
                    if !matches!(format, FileFormat::Cell) && self.has_formulas() {
                        self.status.set(
                            "Sheet contains formulas that will be lost. Use :w file.cell to preserve, or :w! to save as CSV anyway."
                        );
                        return;
                    }
                    if let Some(expected_delim) = format.canonical_delimiter() {
                        if self.delimiter != expected_delim {
                            self.status.set(format!(
                                "Non-standard delimiter '{}' will be used. Use :w! to force, or save as .tsv / .psv.",
                                self.delimiter as char
                            ));
                            return;
                        }
                    }
                    self.do_save(&path, format);
                } else {
                    self.status.set("No file name");
                }
            }
            Action::ForceSave(path_opt) => {
                // ForceSave intentionally bypasses both the formula-flatten warning and the
                // non-standard-delimiter warning. The user has explicitly opted in via :w!
                let path = path_opt.or(self.file_path.clone());
                if let Some(path) = path {
                    let format = Self::format_from_path(&path);
                    self.do_save(&path, format);
                } else {
                    self.status.set("No file name");
                }
            }
            action @ (Action::Search { .. }
            | Action::EnterSearch(_)
            | Action::SearchIncremental { .. }
            | Action::CancelSearch
            | Action::FindCharInRow { .. }
            | Action::RepeatFind { .. }
            | Action::SearchNext
            | Action::SearchPrev
            | Action::SearchCellValue { .. }) => self.process_search_action(action),
            Action::Sort { col, ascending } => {
                cell_sheet_core::engine::SheetEngine::new(&mut self.sheet, &mut self.deps)
                    .sort_by_column_and_recalculate(col, ascending);
                self.dirty = true;
                self.status.set(format!(
                    "Sorted by column {} {}",
                    cell_sheet_core::model::col_index_to_label(col),
                    if ascending { "ascending" } else { "descending" }
                ));
            }
            Action::YankCell(pos) => {
                if let Some(cell) = self.sheet.get_cell(pos) {
                    self.register = Some(Register::Cell(pos, cell.raw.clone()));
                }
            }
            Action::YankRow { start, count } => {
                let count = count.max(1);
                let cols = self.sheet.col_count;
                if count == 1 {
                    let mut cells = Vec::with_capacity(cols);
                    for col in 0..cols {
                        let raw = self
                            .sheet
                            .get_cell((start, col))
                            .map(|c| c.raw.clone())
                            .unwrap_or_default();
                        cells.push(raw);
                    }
                    self.register = Some(Register::Row(start, cells));
                } else {
                    let mut rows: Vec<Vec<String>> = Vec::with_capacity(count);
                    for r in start..start.saturating_add(count) {
                        let mut row_cells = Vec::with_capacity(cols);
                        for col in 0..cols {
                            let raw = self
                                .sheet
                                .get_cell((r, col))
                                .map(|c| c.raw.clone())
                                .unwrap_or_default();
                            row_cells.push(raw);
                        }
                        rows.push(row_cells);
                    }
                    self.register = Some(Register::Rows(start, rows));
                }
            }
            Action::YankRange { start, end } => {
                let max_col = end.1.min(self.sheet.col_count.saturating_sub(1));
                let mut block = Vec::new();
                for row in start.0..=end.0 {
                    let mut row_data = Vec::new();
                    for col in start.1..=max_col {
                        let raw = self
                            .sheet
                            .get_cell((row, col))
                            .map(|c| c.raw.clone())
                            .unwrap_or_default();
                        row_data.push(raw);
                    }
                    block.push(row_data);
                }
                self.register = Some(Register::Block(start, block));
            }
            Action::Fill(range) => {
                let selection = self.command.selection.take();
                let source = selection.map_or(self.cursor, |selection| selection.source);
                let range =
                    range.or_else(|| selection.map(|selection| (selection.start, selection.end)));
                if let Some((start, end)) = range {
                    self.process_action(Action::FillRange { source, start, end });
                } else {
                    self.status
                        .set("Usage: :fill <range>, or select cells before :fill");
                }
            }
            Action::FillRange { source, start, end } => {
                let changes =
                    cell_sheet_core::engine::SheetEngine::new(&mut self.sheet, &mut self.deps)
                        .fill_range(source, start, end);
                if !changes.is_empty() {
                    let count = changes.len();
                    self.undo_stack.push(UndoEntry::MultiCellEdit { changes });
                    self.dirty = true;
                    if self.batch_depth == 0 {
                        self.recalculate();
                    }
                    self.status.set(format!("Filled {count} cells"));
                }
            }
            Action::ClearRange { start, end } => {
                let max_col = end.1.min(self.sheet.col_count.saturating_sub(1));
                let mut block = Vec::new();
                let mut changes = Vec::new();
                self.begin_batch();
                for row in start.0..=end.0 {
                    let mut row_data = Vec::new();
                    for col in start.1..=max_col {
                        let raw = self
                            .sheet
                            .get_cell((row, col))
                            .map(|c| c.raw.clone())
                            .unwrap_or_default();
                        if !raw.is_empty() {
                            changes.push(((row, col), raw.clone(), String::new()));
                            self.write_cell_raw((row, col), "");
                        }
                        row_data.push(raw);
                    }
                    block.push(row_data);
                }
                self.register = Some(Register::Block(start, block));
                if !changes.is_empty() {
                    self.undo_stack.push(UndoEntry::MultiCellEdit { changes });
                    self.dirty = true;
                }
                self.commit_batch();
                self.last_change = Some(Action::ClearRange { start, end });
            }
            Action::ReplaceRange { start, end, raw } => {
                // Unlike clearing, filling must reach selected cells past the
                // data extent; only line-wise selections (`usize::MAX`) clamp.
                let max_col = if end.1 == usize::MAX {
                    self.sheet.col_count.saturating_sub(1)
                } else {
                    end.1
                };
                let mut changes = Vec::new();
                self.begin_batch();
                for row in start.0..=end.0 {
                    for col in start.1..=max_col {
                        let old_raw = self
                            .sheet
                            .get_cell((row, col))
                            .map(|c| c.raw.clone())
                            .unwrap_or_default();
                        if old_raw != raw {
                            self.write_cell_raw((row, col), &raw);
                            changes.push(((row, col), old_raw, raw.clone()));
                        }
                    }
                }
                if !changes.is_empty() {
                    self.undo_stack.push(UndoEntry::MultiCellEdit { changes });
                    self.dirty = true;
                }
                self.commit_batch();
                self.last_change = Some(Action::ReplaceRange { start, end, raw });
            }
            Action::DeleteRow { start, count } => {
                let count = count.max(1);
                let cols = self.sheet.col_count;
                let mut changes = Vec::new();
                self.begin_batch();
                if count == 1 {
                    let mut cells = Vec::with_capacity(cols);
                    for col in 0..cols {
                        let raw = self
                            .sheet
                            .get_cell((start, col))
                            .map(|c| c.raw.clone())
                            .unwrap_or_default();
                        if !raw.is_empty() {
                            changes.push(((start, col), raw.clone(), String::new()));
                            self.write_cell_raw((start, col), "");
                        }
                        cells.push(raw);
                    }
                    self.register = Some(Register::Row(start, cells));
                } else {
                    let mut rows: Vec<Vec<String>> = Vec::with_capacity(count);
                    for r in start..start.saturating_add(count) {
                        let mut row_cells = Vec::with_capacity(cols);
                        for col in 0..cols {
                            let raw = self
                                .sheet
                                .get_cell((r, col))
                                .map(|c| c.raw.clone())
                                .unwrap_or_default();
                            if !raw.is_empty() {
                                changes.push(((r, col), raw.clone(), String::new()));
                                self.write_cell_raw((r, col), "");
                            }
                            row_cells.push(raw);
                        }
                        rows.push(row_cells);
                    }
                    self.register = Some(Register::Rows(start, rows));
                }
                if !changes.is_empty() {
                    self.undo_stack.push(UndoEntry::MultiCellEdit { changes });
                    self.dirty = true;
                }
                self.commit_batch();
                self.last_change = Some(Action::DeleteRow { start, count });
            }
            Action::Paste(pos) | Action::PasteBefore(pos) => {
                let is_after = matches!(action, Action::Paste(_));
                if let Some(reg) = &self.register.clone() {
                    let mut changes: Vec<(CellPos, String, String)> = Vec::new();
                    self.begin_batch();
                    match reg {
                        Register::Cell(from, raw) => {
                            let adjusted = crate::clipboard::adjust_formula(
                                raw,
                                pos.0 as isize - from.0 as isize,
                                pos.1 as isize - from.1 as isize,
                            );
                            let old_raw = self
                                .sheet
                                .get_cell(pos)
                                .map(|c| c.raw.clone())
                                .unwrap_or_default();
                            if adjusted != old_raw {
                                changes.push((pos, old_raw, adjusted.clone()));
                                self.write_cell_raw(pos, &adjusted);
                            }
                        }
                        Register::Row(from_row, cells) => {
                            // Row (yy/dd): p pastes on line below, P on current line
                            let dest_row = if is_after { pos.0 + 1 } else { pos.0 };
                            for (col, raw) in cells.iter().enumerate() {
                                if raw.is_empty() {
                                    continue;
                                }
                                let adjusted = crate::clipboard::adjust_formula(
                                    raw,
                                    dest_row as isize - *from_row as isize,
                                    0,
                                );
                                let dest = (dest_row, col);
                                let old_raw = self
                                    .sheet
                                    .get_cell(dest)
                                    .map(|c| c.raw.clone())
                                    .unwrap_or_default();
                                if adjusted != old_raw {
                                    changes.push((dest, old_raw, adjusted.clone()));
                                    self.write_cell_raw(dest, &adjusted);
                                }
                            }
                        }
                        Register::Rows(from_row, rows) => {
                            // Multi-row line-wise (3dd/3yy): p pastes the whole
                            // block starting at the line below; P starts at the
                            // current line. Cursor column is ignored.
                            let dest_row_start = if is_after { pos.0 + 1 } else { pos.0 };
                            for (r_off, row_data) in rows.iter().enumerate() {
                                let dest_row = dest_row_start + r_off;
                                for (col, raw) in row_data.iter().enumerate() {
                                    if raw.is_empty() {
                                        continue;
                                    }
                                    let adjusted = crate::clipboard::adjust_formula(
                                        raw,
                                        dest_row_start as isize - *from_row as isize,
                                        0,
                                    );
                                    let dest = (dest_row, col);
                                    let old_raw = self
                                        .sheet
                                        .get_cell(dest)
                                        .map(|c| c.raw.clone())
                                        .unwrap_or_default();
                                    if adjusted != old_raw {
                                        changes.push((dest, old_raw, adjusted.clone()));
                                        self.write_cell_raw(dest, &adjusted);
                                    }
                                }
                            }
                        }
                        Register::Block(from, block) => {
                            // Block (visual selection): p pastes at cursor position
                            for (r_off, row_data) in block.iter().enumerate() {
                                for (c_off, raw) in row_data.iter().enumerate() {
                                    if raw.is_empty() {
                                        continue;
                                    }
                                    let adjusted = crate::clipboard::adjust_formula(
                                        raw,
                                        pos.0 as isize - from.0 as isize,
                                        pos.1 as isize - from.1 as isize,
                                    );
                                    let dest = (pos.0 + r_off, pos.1 + c_off);
                                    let old_raw = self
                                        .sheet
                                        .get_cell(dest)
                                        .map(|c| c.raw.clone())
                                        .unwrap_or_default();
                                    if adjusted != old_raw {
                                        changes.push((dest, old_raw, adjusted.clone()));
                                        self.write_cell_raw(dest, &adjusted);
                                    }
                                }
                            }
                        }
                    }
                    if !changes.is_empty() {
                        self.undo_stack.push(UndoEntry::MultiCellEdit { changes });
                        self.dirty = true;
                    }
                    self.commit_batch();
                }
                if is_after {
                    self.last_change = Some(Action::Paste(pos));
                } else {
                    self.last_change = Some(Action::PasteBefore(pos));
                }
            }
            Action::NextNonEmpty(count) => {
                let count = count.max(1);
                let (row, col) = self.cursor;
                let mut last = col;
                let mut hops = 0;
                let mut c = col + 1;
                while c < self.sheet.col_count && hops < count {
                    if self.sheet.get_cell((row, c)).is_some() {
                        last = c;
                        hops += 1;
                    }
                    c += 1;
                }
                if hops > 0 {
                    self.cursor = (row, last);
                    self.viewport
                        .ensure_visible(self.cursor, &self.sheet.col_widths);
                }
            }
            Action::PrevNonEmpty(count) => {
                let count = count.max(1);
                let (row, col) = self.cursor;
                if col == 0 {
                    return;
                }
                let mut last = col;
                let mut hops = 0;
                for c in (0..col).rev() {
                    if self.sheet.get_cell((row, c)).is_some() {
                        last = c;
                        hops += 1;
                        if hops >= count {
                            break;
                        }
                    }
                }
                if hops > 0 {
                    self.cursor = (row, last);
                    self.viewport
                        .ensure_visible(self.cursor, &self.sheet.col_widths);
                }
            }
            Action::ShowHelp(topic) => match topic {
                Some(ref tag) => {
                    if self.help_registry.find(tag).is_some() {
                        self.help_topic = topic;
                        self.help_scroll = 0;
                        self.mode = Mode::Help;
                    } else {
                        self.status.set(format!("No help for '{}'", tag));
                    }
                }
                None => {
                    self.help_topic = None;
                    self.help_scroll = 0;
                    self.mode = Mode::Help;
                }
            },
            Action::ScrollCursorTop => {
                self.viewport.top_on(self.cursor.0);
            }
            Action::ScrollCursorCenter => {
                self.viewport.center_on(self.cursor.0);
            }
            Action::ScrollCursorBottom => {
                self.viewport.bottom_on(self.cursor.0);
            }
            Action::CursorToViewportTop => {
                self.cursor = (self.viewport.row_offset, self.cursor.1);
                self.viewport
                    .ensure_visible(self.cursor, &self.sheet.col_widths);
            }
            Action::CursorToViewportMiddle => {
                let mid = self
                    .viewport
                    .row_offset
                    .saturating_add(self.viewport.visible_rows / 2);
                let last_row = self.viewport.row_offset + self.viewport.visible_rows;
                let target = mid.min(last_row.saturating_sub(1));
                self.cursor = (target, self.cursor.1);
                self.viewport
                    .ensure_visible(self.cursor, &self.sheet.col_widths);
            }
            Action::CursorToViewportBottom => {
                let bottom =
                    (self.viewport.row_offset + self.viewport.visible_rows).saturating_sub(1);
                self.cursor = (bottom, self.cursor.1);
                self.viewport
                    .ensure_visible(self.cursor, &self.sheet.col_widths);
            }
            Action::ScrollLineDown => {
                self.viewport.row_offset = self.viewport.row_offset.saturating_add(1);
            }
            Action::ScrollLineUp => {
                self.viewport.row_offset = self.viewport.row_offset.saturating_sub(1);
            }
            Action::SetMark(name) => {
                if name.is_ascii_lowercase() {
                    self.marks.insert(name, self.cursor);
                }
            }
            Action::JumpToMark { name, line_wise } => match self.marks.get(&name).copied() {
                Some(pos) => {
                    self.record_jump();
                    self.cursor = if line_wise { (pos.0, 0) } else { pos };
                    self.viewport
                        .ensure_visible(self.cursor, &self.sheet.col_widths);
                }
                None => {
                    self.status.set(format!("E20: Mark not set: {}", name));
                }
            },
            Action::JumpBack => {
                if self.jump_idx == self.jump_list.len() && !self.jump_list.is_empty() {
                    let cur = self.cursor;
                    self.jump_list.push(cur);
                }
                if self.jump_idx > 0 {
                    self.jump_idx -= 1;
                    self.cursor = self.jump_list[self.jump_idx];
                    self.viewport
                        .ensure_visible(self.cursor, &self.sheet.col_widths);
                }
            }
            Action::JumpForward => {
                if self.jump_idx + 1 < self.jump_list.len() {
                    self.jump_idx += 1;
                    self.cursor = self.jump_list[self.jump_idx];
                    self.viewport
                        .ensure_visible(self.cursor, &self.sheet.col_widths);
                }
            }
            Action::BlockJumpDown => {
                if let Some(row) = self.block_jump_down() {
                    self.cursor = (row, self.cursor.1);
                    self.viewport
                        .ensure_visible(self.cursor, &self.sheet.col_widths);
                }
            }
            Action::BlockJumpUp => {
                if let Some(row) = self.block_jump_up() {
                    self.cursor = (row, self.cursor.1);
                    self.viewport
                        .ensure_visible(self.cursor, &self.sheet.col_widths);
                }
            }
            Action::ReselectLastVisual => {
                // Re-entry into visual mode is orchestrated in main.rs because
                // it owns the live `VisualState`. App only stores the snapshot.
            }
            Action::SetDelimiter(d) => {
                self.delimiter = d;
                self.status.set(format!("Delimiter set to '{}'", d as char));
            }
            Action::SetMouse(b) => {
                self.mouse_enabled = b;
            }
            Action::ToggleMouse => {
                self.mouse_enabled = !self.mouse_enabled;
            }
            Action::MouseClickCell(pos) => {
                self.cursor = pos;
                self.viewport
                    .ensure_visible(self.cursor, &self.sheet.col_widths);
            }
            Action::MouseDragTo(pos) => {
                self.cursor = pos;
                self.viewport
                    .ensure_visible(self.cursor, &self.sheet.col_widths);
            }
            Action::MouseSelectColumn(col) => {
                // Cursor stays at the top of the clicked column so the
                // highlighted cell is where the user pointed; the visual
                // anchor at (last_row, _) makes the selection rectangle
                // cover the full column.
                self.cursor = (0, col);
                self.viewport
                    .ensure_visible(self.cursor, &self.sheet.col_widths);
            }
            Action::MouseSelectRow(row) => {
                // Cursor stays at the leftmost cell of the clicked row;
                // the visual anchor at (_, last_col) makes the selection
                // rectangle cover the full row.
                self.cursor = (row, 0);
                self.viewport
                    .ensure_visible(self.cursor, &self.sheet.col_widths);
            }
            Action::MouseScroll { dx, dy } => {
                if dy > 0 {
                    self.viewport.row_offset = self.viewport.row_offset.saturating_add(dy as usize);
                } else if dy < 0 {
                    self.viewport.row_offset =
                        self.viewport.row_offset.saturating_sub((-dy) as usize);
                }
                if dx > 0 {
                    self.viewport.col_offset = self.viewport.col_offset.saturating_add(dx as usize);
                } else if dx < 0 {
                    self.viewport.col_offset =
                        self.viewport.col_offset.saturating_sub((-dx) as usize);
                }
            }
            Action::SetStatus(msg) => {
                self.status.set(msg);
            }
            Action::RepeatLastChange => {
                if let Some(change) = self.last_change.take() {
                    let saved = change.clone();
                    let rebound = self.rebind_change_to_cursor(change);
                    self.process_action(rebound);
                    self.last_change = Some(saved);
                }
            }
            Action::CaseOpCell { pos, op } => {
                let raw = self
                    .sheet
                    .get_cell(pos)
                    .map(|c| c.raw.clone())
                    .unwrap_or_default();
                if raw.is_empty() {
                    if op == CaseOp::ToggleFirst {
                        self.process_action(Action::MoveCursor(Direction::Right, 1));
                    }
                    return;
                }
                if raw.starts_with('=') {
                    self.status.set("Cannot change case of a formula cell");
                    return;
                }
                let new_raw = apply_case_op(&raw, op);
                if new_raw != raw {
                    self.undo_stack.push(UndoEntry::CellEdit {
                        pos,
                        old_raw: raw,
                        new_raw: new_raw.clone(),
                    });
                    self.set_cell_raw(pos, &new_raw);
                    self.recalculate();
                    self.dirty = true;
                }
                self.last_change = Some(Action::CaseOpCell { pos, op });
                if op == CaseOp::ToggleFirst {
                    self.process_action(Action::MoveCursor(Direction::Right, 1));
                }
            }
            Action::CaseOpRange { start, end, op } => {
                let max_col = end.1.min(self.sheet.col_count.saturating_sub(1));
                let mut changes: Vec<(CellPos, String, String)> = Vec::new();
                for row in start.0..=end.0 {
                    for col in start.1..=max_col {
                        let raw = self
                            .sheet
                            .get_cell((row, col))
                            .map(|c| c.raw.clone())
                            .unwrap_or_default();
                        if raw.is_empty() || raw.starts_with('=') {
                            continue;
                        }
                        let new_raw = apply_case_op(&raw, op);
                        if new_raw != raw {
                            changes.push(((row, col), raw, new_raw));
                        }
                    }
                }
                if !changes.is_empty() {
                    for (pos, _, new_raw) in &changes {
                        self.set_cell_raw(*pos, new_raw);
                    }
                    self.recalculate();
                    self.undo_stack.push(UndoEntry::MultiCellEdit { changes });
                    self.dirty = true;
                }
                self.last_change = Some(Action::CaseOpRange { start, end, op });
            }
            Action::AdjustNumber { pos, delta } => {
                if let Some(cell) = self.sheet.get_cell(pos) {
                    let raw = cell.raw.clone();
                    if raw.starts_with('=') {
                        self.status.set("E: Cannot increment a formula");
                    } else if let Ok(n) = raw.parse::<f64>() {
                        let new_raw = (n + delta as f64).to_string();
                        self.undo_stack.push(UndoEntry::CellEdit {
                            pos,
                            old_raw: raw,
                            new_raw: new_raw.clone(),
                        });
                        self.set_cell_raw(pos, &new_raw);
                        self.recalculate();
                        self.dirty = true;
                    }
                    // text or empty string: no-op
                }
                // empty cell (not in sheet): no-op
                self.last_change = Some(Action::AdjustNumber { pos, delta });
            }
            Action::SetColumnWidth { col, width } => {
                let col = col.unwrap_or(self.cursor.1);
                if (MIN_COL_WIDTH..=MAX_COL_WIDTH).contains(&width) {
                    self.resize_column(col, width);
                } else {
                    self.status.set(invalid_width_message());
                }
            }
            Action::AutoFitColumnWidth { col } => {
                let col = col.unwrap_or(self.cursor.1);
                self.resize_column(col, self.auto_column_width(col));
            }
            Action::AdjustColumnWidth { col, delta } => {
                let target = (self.sheet.col_width(col) as i64 + delta as i64)
                    .clamp(MIN_COL_WIDTH as i64, MAX_COL_WIDTH as i64);
                self.resize_column(col, target as u16);
                self.last_change = Some(Action::AdjustColumnWidth { col, delta });
            }
            Action::ResizeColumnDrag { col, width } => self.drag_column_width(col, width),
            Action::ResizeColumnEnd => self.finish_column_resize(),
            Action::Open(_) | Action::Resize => {}
        }
    }
}

#[cfg(test)]
mod fill_tests {
    use super::*;
    use crate::mode::command::{parse_command, submit};
    use crate::mode::visual::{VisualKind, VisualState};
    use cell_sheet_core::model::CellValue;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    #[test]
    fn visual_colon_fill_uses_anchor_not_cursor() {
        for kind in [VisualKind::Character, VisualKind::Block, VisualKind::Line] {
            let mut app = App::new();
            app.sheet.set_cell((2, 2), "=$A3+C$1");
            app.cursor = (0, 0);
            let mut visual = VisualState::new((2, 2), kind);
            let action =
                visual.handle_key(KeyEvent::new(KeyCode::Char(':'), KeyModifiers::NONE), &app);
            app.process_action(action);
            assert_eq!(app.mode, Mode::Command);
            assert_eq!(app.command.kind, CommandKind::Colon);
            assert!(app.command.line.is_empty());

            app.command.line = "fill".into();
            let action = submit(app.command.kind, &app.command.line);
            app.command.clear_line();
            app.mode = Mode::Normal;
            app.process_action(action);

            assert_eq!(app.sheet.get_cell((0, 0)).unwrap().raw, "=$A1+A$1");
            assert_eq!(app.sheet.get_cell((2, 2)).unwrap().raw, "=$A3+C$1");
            assert!(app.command.selection.is_none());
            app.process_action(Action::Undo);
            assert!(app.sheet.get_cell((0, 0)).is_none());
        }
    }

    #[test]
    fn normal_fill_command_uses_current_cell_and_explicit_range() {
        let mut app = App::new();
        app.cursor = (1, 1);
        app.sheet.set_cell(app.cursor, "=$A2+B$1");
        app.process_action(Action::ChangeMode(Mode::Command));
        app.process_action(parse_command("fill D4:C3"));

        assert_eq!(app.sheet.get_cell((2, 2)).unwrap().raw, "=$A3+C$1");
        assert_eq!(app.sheet.get_cell((3, 3)).unwrap().raw, "=$A4+D$1");
        assert!(app.sheet.get_cell((1, 2)).is_none());
        assert_eq!(app.sheet.get_cell((1, 1)).unwrap().raw, "=$A2+B$1");
    }

    #[test]
    fn explicit_range_overrides_visual_selection_but_keeps_anchor() {
        let mut app = App::new();
        app.sheet.set_cell((1, 1), "=$A2+B$1");
        app.cursor = (2, 2);
        app.process_action(Action::EnterVisualCommand {
            source: (1, 1),
            start: (1, 1),
            end: (2, 2),
        });
        app.process_action(parse_command("fill D4"));

        assert_eq!(app.sheet.get_cell((3, 3)).unwrap().raw, "=$A4+D$1");
        assert!(app.sheet.get_cell((2, 2)).is_none());
    }

    #[test]
    fn cancelling_visual_command_does_not_fill_or_reuse_selection() {
        let mut app = App::new();
        app.sheet.set_cell((1, 1), "42");
        app.process_action(Action::EnterVisualCommand {
            source: (1, 1),
            start: (0, 0),
            end: (1, 1),
        });
        app.process_action(Action::ChangeMode(Mode::Normal));
        assert!(app.command.selection.is_none());
        assert!(!app.dirty);
        app.process_action(Action::ChangeMode(Mode::Command));
        app.process_action(parse_command("fill"));
        assert!(!app.dirty);
        assert!(app.sheet.get_cell((0, 0)).is_none());
        assert!(app.status.as_deref().unwrap().starts_with("Usage: :fill"));
    }

    #[test]
    fn fill_is_one_undo_step_and_preserves_register() {
        let mut app = App::new();
        app.process_action(Action::EditCell((0, 0), "10".into()));
        app.process_action(Action::EditCell((0, 1), "=A1+1".into()));
        app.process_action(Action::EditCell((1, 1), "old".into()));
        app.register = Some(Register::Cell((5, 5), "clipboard".into()));
        app.dirty = false;

        app.process_action(Action::FillRange {
            source: (0, 1),
            start: (0, 1),
            end: (2, 1),
        });

        assert!(app.dirty);
        assert_eq!(app.sheet.get_cell((1, 1)).unwrap().raw, "=A2+1");
        assert_eq!(app.sheet.get_cell((2, 1)).unwrap().raw, "=A3+1");
        assert_eq!(
            app.sheet.get_cell((2, 1)).unwrap().value,
            CellValue::Number(1.0)
        );
        assert!(matches!(
            &app.register,
            Some(Register::Cell((5, 5), raw)) if raw == "clipboard"
        ));

        app.process_action(Action::Undo);
        assert_eq!(app.sheet.get_cell((1, 1)).unwrap().raw, "old");
        assert!(app.sheet.get_cell((2, 1)).is_none());
        assert_eq!(app.sheet.get_cell((0, 1)).unwrap().raw, "=A1+1");
        app.process_action(Action::Redo);
        assert_eq!(app.sheet.get_cell((1, 1)).unwrap().raw, "=A2+1");
        assert_eq!(app.sheet.get_cell((2, 1)).unwrap().raw, "=A3+1");
        app.process_action(Action::EditCell((2, 0), "20".into()));
        assert_eq!(
            app.sheet.get_cell((2, 1)).unwrap().value,
            CellValue::Number(21.0)
        );
    }

    #[test]
    fn unchanged_fill_does_not_dirty_or_add_undo_step() {
        let mut app = App::new();
        app.process_action(Action::EditCell((0, 0), "42".into()));
        app.dirty = false;
        app.process_action(Action::FillRange {
            source: (0, 0),
            start: (0, 0),
            end: (0, 0),
        });
        assert!(!app.dirty);
        app.process_action(Action::Undo);
        assert!(app.sheet.get_cell((0, 0)).is_none());
    }

    #[test]
    fn empty_fill_can_be_undone_and_redone() {
        let mut app = App::new();
        app.process_action(Action::EditCell((0, 1), "=10+2".into()));
        app.process_action(Action::FillRange {
            source: (0, 0),
            start: (0, 0),
            end: (0, 1),
        });
        assert!(app.sheet.get_cell((0, 1)).is_none());
        app.process_action(Action::Undo);
        assert_eq!(
            app.sheet.get_cell((0, 1)).unwrap().value,
            CellValue::Number(12.0)
        );
        app.process_action(Action::Redo);
        assert!(app.sheet.get_cell((0, 1)).is_none());
    }

    #[test]
    fn fill_defers_recalculation_until_outer_batch_commits() {
        let mut app = App::new();
        app.process_action(Action::EditCell((0, 0), "10".into()));
        app.process_action(Action::EditCell((0, 1), "=$A$1+1".into()));
        app.process_action(Action::EditCell((0, 2), "=B2+1".into()));
        app.begin_batch();
        app.process_action(Action::FillRange {
            source: (0, 1),
            start: (0, 1),
            end: (1, 1),
        });
        assert_eq!(
            app.sheet.get_cell((0, 2)).unwrap().value,
            CellValue::Number(1.0)
        );
        app.commit_batch();
        assert_eq!(
            app.sheet.get_cell((0, 2)).unwrap().value,
            CellValue::Number(12.0)
        );
    }
}
