mod support;

use jiff::civil::{Weekday, time};
use jiff::{SignedDuration, Timestamp};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use tempfile::tempdir;
use zonetimeline_tui::config::{ConfigSource, FileConfig, Store, load_file_config};
use zonetimeline_tui::core::model::{ComparisonModel, SortMode};
use zonetimeline_tui::core::place::Place;
use zonetimeline_tui::tui::state::AppState;
use zonetimeline_tui::tui::view::render_to_buffer;

#[test]
fn timeline_view_renders_grid_overlap_panels_and_cursor_details() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());
    let area = Rect::new(0, 0, 120, 36);
    let mut buffer = Buffer::empty(area);

    render_to_buffer(&mut buffer, area, &state);
    let text = buffer
        .content
        .iter()
        .map(|cell| cell.symbol())
        .collect::<String>();

    assert!(text.contains("Zone Timeline"));
    assert!(
        text.contains("Best Windows"),
        "should render Best Windows panel"
    );
    assert!(
        text.contains("Cursor Position"),
        "should render the cursor inspector panel"
    );
    assert!(text.contains("┌"), "should render box-drawing frame");
}

#[test]
fn tiny_term_shows_resize_guard() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());
    let area = Rect::new(0, 0, 60, 12);
    let mut buffer = Buffer::empty(area);

    render_to_buffer(&mut buffer, area, &state);
    let text = buffer
        .content
        .iter()
        .map(|cell| cell.symbol())
        .collect::<String>();

    assert!(text.contains("Resize terminal"));
    assert!(
        text.contains("80x24"),
        "should target 80x24 as absolute floor"
    );
}

#[test]
fn resize_guard_triggers_at_79_width() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());

    let area = Rect::new(0, 0, 79, 30);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state);
    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();

    assert!(
        text.contains("Resize terminal"),
        "resize guard should trigger at width 79"
    );
}

#[test]
fn normal_mode_renders_at_exact_normal_minimum() {
    let mut seed = support::fixture_session();
    seed.nhours = Some(24);
    seed.places = support::places(&["Europe/London", "America/New_York", "Asia/Tokyo"]);

    let model = ComparisonModel::build(seed, support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());

    let (min_w, min_h) = zonetimeline_tui::tui::view::min_terminal_size(&state);

    // Use at least 80x24 (the absolute floor) so the resize guard doesn't trigger
    let w = min_w.max(80);
    let h = min_h.max(24);
    let area = Rect::new(0, 0, w, h);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state);
    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();

    assert!(!text.contains("Resize terminal"));
    assert!(text.contains("Zone Timeline"));
    assert!(
        text.contains("Core"),
        "should render the legend header in normal mode"
    );
}

#[test]
fn resize_guard_message_shows_80x24_floor() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());

    let area = Rect::new(0, 0, 79, 23);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state);
    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();

    assert!(
        text.contains("80x24"),
        "resize message should show 80x24 floor"
    );
}

#[test]
fn resize_guard_triggers_at_23_height() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());

    let area = Rect::new(0, 0, 80, 23);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state);
    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();

    assert!(
        text.contains("Resize terminal"),
        "resize guard should trigger at height 23"
    );
}

#[test]
fn modal_text_entry_supports_submit_and_cancel() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());

    state.open_add_zone();
    for ch in "Asia/Tokyo".chars() {
        state.push_modal_char(ch);
    }
    state.submit_modal().unwrap();
    assert!(
        state
            .model
            .zones
            .iter()
            .any(|zone| zone.place.zone == "Asia/Tokyo")
    );

    // EditWindow no longer uses text input; test open + cancel only
    state.open_edit_window();
    assert!(state.modal.is_some());
    state.cancel_modal();
    assert!(state.modal.is_none());
}

#[test]
fn edit_window_submit_always_produces_valid_window_from_slots() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    // Select first user zone (unified index 1), not UTC row (0)
    state.selected_zone = 0;

    state.open_edit_window();

    // Submit with default slot selections — should always succeed
    state.submit_modal().unwrap();
    assert!(state.modal.is_none());
}

#[test]
fn duplicate_alias_zone_submit_errors_and_keeps_modal_open() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    let original_session = state.session.clone();

    state.open_add_zone();
    for ch in "Europe/London".chars() {
        state.push_modal_char(ch);
    }

    let error = state.submit_modal().unwrap_err();

    assert!(error.to_string().contains("already on the list"));
    assert_eq!(state.session, original_session);
    assert!(matches!(
        state.modal,
        Some(zonetimeline_tui::tui::forms::Modal::AddZone { .. })
    ));
}

#[test]
fn modal_recovery_paths_clear_stale_status() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());

    state.status = Some("old error".to_string());
    state.open_add_zone();
    assert_eq!(state.status, None);

    state.cancel_modal();
    assert_eq!(state.status, None);

    state.status = Some("old error".to_string());
    state.open_add_zone();
    for ch in "Asia/Tokyo".chars() {
        state.push_modal_char(ch);
    }
    state.submit_modal().unwrap();

    assert_eq!(state.status, None);
    assert!(state.modal.is_none());
}

#[test]
fn opening_a_modal_hides_help_and_keeps_modal_state_active() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());

    state.show_help = true;
    state.open_add_zone();

    assert!(!state.show_help);
    assert!(matches!(
        state.modal,
        Some(zonetimeline_tui::tui::forms::Modal::AddZone { .. })
    ));
}

#[test]
fn picker_opens_with_all_entries_and_empty_filter() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());

    state.open_add_zone();

    match &state.modal {
        Some(zonetimeline_tui::tui::forms::Modal::AddZone {
            input,
            entries,
            filtered,
            selected,
            scroll_offset,
        }) => {
            assert!(input.is_empty());
            assert!(
                entries.len() > 500,
                "should have ~593 entries, got {}",
                entries.len()
            );
            assert_eq!(filtered.len(), entries.len(), "empty filter shows all");
            assert_eq!(*selected, 0);
            assert_eq!(*scroll_offset, 0);
        }
        other => panic!("expected AddZone modal, got {:?}", other),
    }
}

#[test]
fn picker_filter_narrows_results_with_substring_match() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());

    state.open_add_zone();
    for ch in "tokyo".chars() {
        state.push_modal_char(ch);
    }

    match &state.modal {
        Some(zonetimeline_tui::tui::forms::Modal::AddZone {
            entries,
            filtered,
            selected,
            ..
        }) => {
            assert!(
                filtered.len() < entries.len(),
                "filtering should reduce the list"
            );
            assert_eq!(*selected, 0, "selected resets to 0 after typing");
            for &i in filtered {
                assert!(
                    entries[i].search_key.contains("tokyo"),
                    "entry '{}' should contain 'tokyo'",
                    entries[i].name
                );
            }
            assert!(
                filtered.iter().any(|&i| entries[i].name == "Asia/Tokyo"),
                "Asia/Tokyo should be in the filtered results"
            );
        }
        other => panic!("expected AddZone modal, got {:?}", other),
    }
}

#[test]
fn picker_backspace_widens_results() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());

    state.open_add_zone();
    for ch in "asia/tok".chars() {
        state.push_modal_char(ch);
    }

    let narrow_count = match &state.modal {
        Some(zonetimeline_tui::tui::forms::Modal::AddZone { filtered, .. }) => filtered.len(),
        _ => panic!("expected AddZone"),
    };

    state.pop_modal_char();
    state.pop_modal_char();
    state.pop_modal_char();

    let wider_count = match &state.modal {
        Some(zonetimeline_tui::tui::forms::Modal::AddZone { filtered, .. }) => filtered.len(),
        _ => panic!("expected AddZone"),
    };

    assert!(
        wider_count > narrow_count,
        "backspace should widen results: {} > {}",
        wider_count,
        narrow_count
    );
}

#[test]
fn picker_up_down_navigates_selection() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());

    state.open_add_zone();

    state.picker_down();
    match &state.modal {
        Some(zonetimeline_tui::tui::forms::Modal::AddZone { selected, .. }) => {
            assert_eq!(*selected, 1);
        }
        _ => panic!("expected AddZone"),
    }

    state.picker_down();
    match &state.modal {
        Some(zonetimeline_tui::tui::forms::Modal::AddZone { selected, .. }) => {
            assert_eq!(*selected, 2);
        }
        _ => panic!("expected AddZone"),
    }

    state.picker_up();
    match &state.modal {
        Some(zonetimeline_tui::tui::forms::Modal::AddZone { selected, .. }) => {
            assert_eq!(*selected, 1);
        }
        _ => panic!("expected AddZone"),
    }

    state.picker_up();
    state.picker_up();
    match &state.modal {
        Some(zonetimeline_tui::tui::forms::Modal::AddZone { selected, .. }) => {
            assert_eq!(*selected, 0);
        }
        _ => panic!("expected AddZone"),
    }
}

#[test]
fn picker_submit_uses_selected_entry() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());

    state.open_add_zone();
    for ch in "Asia/Tokyo".chars() {
        state.push_modal_char(ch);
    }

    state.submit_modal().unwrap();

    assert!(
        state
            .model
            .zones
            .iter()
            .any(|zone| zone.place.zone == "Asia/Tokyo"),
        "Asia/Tokyo should be added"
    );
    assert!(state.modal.is_none());
}

#[test]
fn picker_submit_fallback_to_raw_text_for_custom_offset() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());

    state.open_add_zone();
    for ch in "UTC+5:30".chars() {
        state.push_modal_char(ch);
    }

    state.submit_modal().unwrap();

    assert!(
        state
            .model
            .zones
            .iter()
            .any(|zone| zone.place.zone == "UTC+5:30"),
        "UTC+5:30 should be added via raw text fallback"
    );
}

#[test]
fn timeline_shows_all_hours_without_dot_placeholders() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());
    let area = Rect::new(0, 0, 120, 36);
    let mut buffer = Buffer::empty(area);

    render_to_buffer(&mut buffer, area, &state);
    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();

    assert!(
        !text.contains(".."),
        "buffer should not contain '..' placeholders, but found them"
    );
}

#[test]
fn picker_renders_without_panic_at_various_sizes() {
    let mut seed = support::fixture_session();
    seed.nhours = Some(24);
    seed.places = support::places(&["Europe/London", "America/New_York", "Asia/Tokyo"]);

    let model = ComparisonModel::build(seed, support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    state.open_add_zone();

    let (min_w, min_h) = zonetimeline_tui::tui::view::min_terminal_size(&state);
    // Use at least 80x24 (the absolute floor) for the normal-minimum test sizes
    let w = min_w.max(80);
    let h = min_h.max(24);
    for (tw, th) in [(120, 36), (w, h), (w, h + 5), (80, 24)] {
        let area = Rect::new(0, 0, tw, th);
        let mut buffer = Buffer::empty(area);
        render_to_buffer(&mut buffer, area, &state);
        let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();
        assert!(
            text.contains("Add Zone"),
            "should render picker at {tw}x{th}"
        );
    }
}

#[test]
fn timeline_now_marker_is_a_caret_not_a_text_row() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());
    let area = Rect::new(0, 0, 120, 36);
    let mut buffer = Buffer::empty(area);

    render_to_buffer(&mut buffer, area, &state);
    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();

    assert!(
        text.contains('▼'),
        "now should render as a ▼ caret on the timeline axis"
    );
    assert!(
        !text.contains("NOW"),
        "there should be no textual NOW row in the timeline"
    );
}

#[test]
fn timeline_marks_cursor_column() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());
    let area = Rect::new(0, 0, 120, 36);
    let mut buffer = Buffer::empty(area);

    render_to_buffer(&mut buffer, area, &state);
    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();

    // The cursor column is marked with a diamond caret on the axis row.
    assert!(
        text.contains('◆'),
        "should mark the cursor column with a caret"
    );
    // The panel border is still drawn.
    assert!(text.contains('│'), "should have vertical edges");
}

#[test]
fn timeline_frame_at_first_slot_does_not_panic() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    // Move cursor to first slot
    for _ in 0..50 {
        state.step(-1);
    }
    let area = Rect::new(0, 0, 120, 36);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state);
    // Just verify no panic occurred
}

#[test]
fn timeline_frame_at_last_slot_does_not_panic() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    // Move cursor to last slot
    for _ in 0..50 {
        state.step(1);
    }
    let area = Rect::new(0, 0, 120, 36);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state);
    // Just verify no panic occurred
}

#[test]
fn display_order_sorts_by_utc_offset_ascending_by_default() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());

    assert_eq!(state.session.sort_mode, SortMode::UtcOffsetAsc);
    // America/New_York (UTC-4) should come before Europe/London (UTC+1)
    let first_zone = &state.model.zones[state.display_order[0]];
    let second_zone = &state.model.zones[state.display_order[1]];
    assert_eq!(first_zone.place.zone, "America/New_York");
    assert_eq!(second_zone.place.zone, "Europe/London");
}

#[test]
fn display_order_sorts_by_utc_offset_descending() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    state.cycle_sort_mode();

    assert_eq!(state.session.sort_mode, SortMode::UtcOffsetDesc);
    let first_zone = &state.model.zones[state.display_order[0]];
    let second_zone = &state.model.zones[state.display_order[1]];
    assert_eq!(first_zone.place.zone, "Europe/London");
    assert_eq!(second_zone.place.zone, "America/New_York");
}

#[test]
fn display_order_sorts_by_label_ascending() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    state.cycle_sort_mode();
    state.cycle_sort_mode();

    assert_eq!(state.session.sort_mode, SortMode::LabelAsc);
    let first_zone = &state.model.zones[state.display_order[0]];
    let second_zone = &state.model.zones[state.display_order[1]];
    assert_eq!(first_zone.place.zone, "Europe/London");
    assert_eq!(second_zone.place.zone, "America/New_York");
}

#[test]
fn display_order_sorts_by_label_descending() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    state.cycle_sort_mode();
    state.cycle_sort_mode();
    state.cycle_sort_mode();

    assert_eq!(state.session.sort_mode, SortMode::LabelDesc);
    let first_zone = &state.model.zones[state.display_order[0]];
    assert_eq!(first_zone.place.zone, "America/New_York");
}

#[test]
fn display_order_uses_ordered_zones_in_manual_mode() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    for _ in 0..4 {
        state.cycle_sort_mode();
    }

    assert_eq!(state.session.sort_mode, SortMode::Manual);
    let first_zone = &state.model.zones[state.display_order[0]];
    assert_eq!(first_zone.place.zone, "Europe/London");
}

#[test]
fn cursor_follows_zone_when_sort_mode_changes() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());

    state.selected_zone = 0;
    let selected_key = state.model.zones[state.display_order[0]]
        .handle
        .identity_key();

    state.cycle_sort_mode();

    let new_display_idx = state.selected_zone;
    let new_key = state.model.zones[state.display_order[new_display_idx]]
        .handle
        .identity_key();
    assert_eq!(selected_key, new_key);
}

#[test]
fn timeline_panel_title_is_zone_timeline() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());
    let area = Rect::new(0, 0, 120, 36);
    let mut buffer = Buffer::empty(area);

    render_to_buffer(&mut buffer, area, &state);
    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();

    assert!(
        text.contains("Zone Timeline"),
        "panel should be titled 'Zone Timeline', got: look for it in rendered text"
    );
}

#[test]
fn sort_indicator_shows_current_sort_mode() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());
    let area = Rect::new(0, 0, 120, 36);
    let mut buffer = Buffer::empty(area);

    render_to_buffer(&mut buffer, area, &state);
    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();

    assert!(
        text.contains("sort:UTC+"),
        "should show the current sort mode in the controls bar"
    );
}

#[test]
fn working_windows_panel_shows_tier_labels() {
    let mut seed = support::fixture_session();
    seed.nhours = Some(24);
    seed.anchor_time = Some(time(12, 0, 0, 0));
    seed.shoulder_hours = 1;

    let model = ComparisonModel::build(seed, support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());
    let area = Rect::new(0, 0, 120, 36);
    let mut buffer = Buffer::empty(area);

    render_to_buffer(&mut buffer, area, &state);
    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();

    assert!(
        text.contains("Best Windows"),
        "panel title should be Best Windows"
    );
    // With default 09:00-17:00 windows, 1hr shoulder, London+NYC, there should be overlap
    assert!(
        text.contains("Ideal") || text.contains("Feasible"),
        "should show at least one tier label in the panel"
    );
}

#[test]
fn working_windows_shows_times_for_selected_zone() {
    let mut seed = support::fixture_session();
    seed.nhours = Some(24);
    seed.anchor_time = Some(time(12, 0, 0, 0));

    let model = ComparisonModel::build(seed, support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());

    // Select first user zone (not UTC)
    state.focus_down();
    assert!(state.selected_zone > 0);

    let area = Rect::new(0, 0, 120, 36);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state);
    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();

    assert!(
        text.contains("Times shown for"),
        "should show timezone reference line"
    );
}

#[test]
fn compute_controls_height_fits_one_line_at_120_width() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());
    let height = zonetimeline_tui::tui::view::compute_controls_height(&state, 120);
    assert_eq!(height, 1);
}

#[test]
fn compute_controls_height_wraps_to_two_at_narrow_width() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());
    // The controls text is roughly 90-100 chars depending on anchor date.
    // At width 80, the inner width (80) should still fit, but test with a smaller hypothetical.
    // We need to find a width where the controls definitely wrap.
    // The controls bar has ~95 chars of content. At width 80, it exceeds 80 -> wraps.
    let height = zonetimeline_tui::tui::view::compute_controls_height(&state, 80);
    // Controls bar has no border, so inner_width == terminal_width.
    // At 80 cols with ~95 chars of content, it wraps to 2 lines.
    assert_eq!(height, 2);
}

#[test]
fn compute_header_height_single_zone_fits_one_line() {
    // With 2 zones at width 120, the summary spans fit in one line.
    // Expected: 1 content line + 2 borders = 3
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());
    // fixture_seed has 2 zones (Europe/London, America/New_York)
    // At width 120, "London 13:30 (UTC+1)  |  New York 08:30 (UTC-4)" easily fits in one line
    let height = zonetimeline_tui::tui::view::compute_header_height(&state, 120);
    assert_eq!(height, 3, "1 content line + 2 borders");
}

#[test]
fn dynamic_layout_header_is_three_rows_with_two_zones() {
    // With 2 zones at width 120, header should be 3 rows (1 content + 2 border)
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());
    let area = Rect::new(0, 0, 120, 36);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state);

    // Row 0: top border of header
    let row0 = (0..area.width)
        .map(|x| buffer.cell((x, 0)).unwrap().symbol())
        .collect::<String>();
    assert!(
        row0.contains("UTC"),
        "Row 0 should be the header border with the clock title"
    );

    // Row 1: content line (zone summaries)
    let row1 = (0..area.width)
        .map(|x| buffer.cell((x, 1)).unwrap().symbol())
        .collect::<String>();
    assert!(
        row1.contains("Core"),
        "Row 1 should contain the availability legend"
    );

    // Row 2: bottom border of header
    let row2 = (0..area.width)
        .map(|x| buffer.cell((x, 2)).unwrap().symbol())
        .collect::<String>();
    // Bottom border contains horizontal line characters
    assert!(row2.contains("─"), "Row 2 should be bottom border");

    // Row 3: should be timeline section (top border of timeline)
    let row3 = (0..area.width)
        .map(|x| buffer.cell((x, 3)).unwrap().symbol())
        .collect::<String>();
    assert!(
        row3.contains("Zone Timeline"),
        "Row 3 should be timeline border"
    );
}

#[test]
fn header_suppresses_empty_status_line() {
    // When state.status is None, the header should NOT render an empty second line
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());
    assert!(
        state.status.is_none(),
        "fixture state should have no status"
    );
    let area = Rect::new(0, 0, 120, 36);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state);

    // Header is 3 rows (1 content + 2 borders). Row 1 has zone info, row 2 is bottom border.
    // If status were rendered as empty line, it would push content or waste space.
    // Verify row 2 is the bottom border (contains ─), not a blank content line.
    let row2 = (0..area.width)
        .map(|x| buffer.cell((x, 2)).unwrap().symbol())
        .collect::<String>();
    assert!(
        row2.contains("─"),
        "Row 2 should be bottom border when no status"
    );
}

#[test]
fn controls_bar_wraps_to_two_lines_at_narrow_width() {
    // Use the default fixture (2 zones, 12 slots) whose normal minimum width
    // is < 80. At 80 wide (with enough height), normal mode renders and controls wrap.
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());

    let (min_w, _min_h) = zonetimeline_tui::tui::view::min_terminal_size(&state);
    assert!(
        min_w <= 80,
        "default fixture min_w ({min_w}) should be <= 80 for this test"
    );

    // Render at 80 wide, 30 tall — above both 80x24 floor and normal minimum
    let area = Rect::new(0, 0, 80, 30);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state);

    // At width 80, controls should wrap to 2 lines.
    // The last 2 rows of the buffer should contain control text.
    let last_row = area.height - 1;
    let second_last_row = area.height - 2;

    let row_last = (0..area.width)
        .map(|x| buffer.cell((x, last_row)).unwrap().symbol())
        .collect::<String>();
    let row_second_last = (0..area.width)
        .map(|x| buffer.cell((x, second_last_row)).unwrap().symbol())
        .collect::<String>();

    // Both rows should contain some control text
    assert!(
        row_second_last.contains("zones"),
        "Second-to-last row should have controls: {row_second_last:?}"
    );
    assert!(
        row_last.contains("help") || row_last.contains("quit") || row_last.contains("save"),
        "Last row should have wrapped controls: {row_last:?}"
    );
}

#[test]
fn inspector_scrolls_to_follow_selected_zone() {
    // Create a state with many zones, select the last one, verify it's visible
    let zones: Vec<String> = vec![
        "Europe/London",
        "America/New_York",
        "Asia/Tokyo",
        "Australia/Sydney",
        "Europe/Berlin",
        "America/Los_Angeles",
        "Asia/Shanghai",
        "Europe/Paris",
        "America/Chicago",
        "Asia/Kolkata",
        "Africa/Cairo",
        "Pacific/Auckland",
    ]
    .into_iter()
    .map(String::from)
    .collect();

    let zones: Vec<&str> = zones.iter().map(String::as_str).collect();
    let mut seed = support::session_with(&zones);
    seed.sort_mode = SortMode::Manual;
    let model = ComparisonModel::build(seed, support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());

    // Select the last of the 12 places
    for _ in 0..12 {
        state.focus_down();
    }
    assert_eq!(state.selected_zone, 11);

    let area = Rect::new(0, 0, 120, 36);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state);

    // Footer is at the bottom. The zones panel is the middle third of the footer.
    // The selected zone (Pacific/Auckland) should be visible somewhere in the zones panel.
    // The footer is a 10-row section. With 13 zones and 8 inner rows, Auckland (zone 13)
    // is off-screen without scroll-follow.
    //
    // The Cursor inspector occupies the right half of the footer. Find its title
    // row, then confirm the selected zone scrolled into view below it.
    let col_start = area.width / 2;
    let col_end = area.width;

    let mut footer_start: u16 = 0;
    for y in 0..area.height {
        let row: String = (col_start..col_end)
            .map(|x| buffer.cell((x, y)).unwrap().symbol())
            .collect();
        if row.contains("Cursor Position") {
            footer_start = y;
            break;
        }
    }
    assert!(
        footer_start > 0,
        "should find the cursor inspector title row"
    );

    let mut found = false;
    for y in (footer_start + 1)..area.height.min(footer_start + 10) {
        let row: String = (col_start..col_end)
            .map(|x| buffer.cell((x, y)).unwrap().symbol())
            .collect();
        if row.contains("Auckland") {
            found = true;
            break;
        }
    }
    assert!(
        found,
        "selected zone 'Auckland' should be visible in the Cursor inspector after scroll-follow"
    );
}

#[test]
fn time_slots_has_48_entries_covering_full_day_in_30_min_intervals() {
    use zonetimeline_tui::tui::forms::TIME_SLOTS;
    assert_eq!(TIME_SLOTS.len(), 48);
    assert_eq!(TIME_SLOTS[0], (0, 0));
    assert_eq!(TIME_SLOTS[1], (0, 30));
    assert_eq!(TIME_SLOTS[47], (23, 30));
    // Verify all entries are valid HH:MM
    for &(h, m) in TIME_SLOTS.iter() {
        assert!(h < 24, "hour {h} out of range");
        assert!(m == 0 || m == 30, "minute {m} not 0 or 30");
    }
}

#[test]
fn time_slot_index_for_time_finds_exact_matches() {
    use zonetimeline_tui::tui::forms::time_slot_index_for_time;
    assert_eq!(time_slot_index_for_time(0, 0), 0);
    assert_eq!(time_slot_index_for_time(9, 0), 18); // 9*2
    assert_eq!(time_slot_index_for_time(17, 0), 34); // 17*2
    assert_eq!(time_slot_index_for_time(23, 30), 47);
}

#[test]
fn time_slot_index_for_time_snaps_non_30min_boundaries() {
    use zonetimeline_tui::tui::forms::time_slot_index_for_time;
    // 9:15 -> snaps to 9:00 (index 18)
    assert_eq!(time_slot_index_for_time(9, 15), 18);
    // 9:45 -> snaps to 9:30 (index 19)
    assert_eq!(time_slot_index_for_time(9, 45), 19);
    // 17:29 -> snaps to 17:00 (index 34)
    assert_eq!(time_slot_index_for_time(17, 29), 34);
}

#[test]
fn open_edit_window_parses_existing_window_into_slot_indices() {
    use zonetimeline_tui::tui::forms::{Modal, Pane};
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    state.selected_zone = 0;

    state.open_edit_window();

    match &state.modal {
        Some(Modal::EditWindow {
            active_pane,
            start_selected,
            end_selected,
            ..
        }) => {
            assert_eq!(*active_pane, Pane::Start);
            // Default window is 09:00-17:00 -> indices 18 and 34
            assert_eq!(*start_selected, 18);
            assert_eq!(*end_selected, 34);
        }
        other => panic!("expected EditWindow, got {:?}", other),
    }
}

#[test]
fn open_edit_window_with_custom_work_hours_uses_those_values() {
    use zonetimeline_tui::tui::forms::Modal;
    let mut seed = support::fixture_session();
    support::set_hours(&mut seed, "Europe/London", "08:30-16:30");
    let model = ComparisonModel::build(seed, support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());

    // Find Europe/London in display order
    let london_unified = state
        .display_order
        .iter()
        .enumerate()
        .find(|&(_, &mi)| state.model.zones[mi].place.zone == "Europe/London")
        .map(|(di, _)| di)
        .unwrap();
    state.selected_zone = london_unified;

    state.open_edit_window();

    match &state.modal {
        Some(Modal::EditWindow {
            start_selected,
            end_selected,
            ..
        }) => {
            // 08:30 -> index 17, 16:30 -> index 33
            assert_eq!(*start_selected, 17);
            assert_eq!(*end_selected, 33);
        }
        other => panic!("expected EditWindow, got {:?}", other),
    }
}

#[test]
fn submit_edit_window_formats_selected_slots_and_updates_model() {
    use zonetimeline_tui::tui::forms::Modal;
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    state.selected_zone = 0;

    state.open_edit_window();

    // Change start to 08:00 (index 16) and end to 18:00 (index 36)
    if let Some(Modal::EditWindow {
        start_selected,
        end_selected,
        ..
    }) = &mut state.modal
    {
        *start_selected = 16;
        *end_selected = 36;
    }

    state.submit_modal().unwrap();
    assert!(state.modal.is_none());

    // Verify the model was updated
    let display_idx = state.selected_zone;
    let model_idx = state.display_order[display_idx];
    let zone = &state.model.zones[model_idx];
    assert_eq!(zone.schedule.window.start_minute, 8 * 60);
    assert_eq!(zone.schedule.window.end_minute, 18 * 60);
}

#[test]
fn edit_window_down_increments_selected_in_active_pane() {
    use zonetimeline_tui::tui::forms::Modal;
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    state.selected_zone = 0;
    state.open_edit_window();

    let initial_start = match &state.modal {
        Some(Modal::EditWindow { start_selected, .. }) => *start_selected,
        _ => panic!("expected EditWindow"),
    };

    state.edit_window_down();

    match &state.modal {
        Some(Modal::EditWindow { start_selected, .. }) => {
            assert_eq!(*start_selected, initial_start + 1);
        }
        _ => panic!("expected EditWindow"),
    }
}

#[test]
fn edit_window_up_decrements_selected_in_active_pane() {
    use zonetimeline_tui::tui::forms::Modal;
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    state.selected_zone = 0;
    state.open_edit_window();

    let initial_start = match &state.modal {
        Some(Modal::EditWindow { start_selected, .. }) => *start_selected,
        _ => panic!("expected EditWindow"),
    };

    state.edit_window_up();

    match &state.modal {
        Some(Modal::EditWindow { start_selected, .. }) => {
            assert_eq!(*start_selected, initial_start - 1);
        }
        _ => panic!("expected EditWindow"),
    }
}

#[test]
fn edit_window_down_wraps_from_47_to_0() {
    use zonetimeline_tui::tui::forms::Modal;
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    state.selected_zone = 0;
    state.open_edit_window();

    // Set start_selected to 47
    if let Some(Modal::EditWindow { start_selected, .. }) = &mut state.modal {
        *start_selected = 47;
    }

    state.edit_window_down();

    match &state.modal {
        Some(Modal::EditWindow { start_selected, .. }) => {
            assert_eq!(*start_selected, 0);
        }
        _ => panic!("expected EditWindow"),
    }
}

#[test]
fn edit_window_up_wraps_from_0_to_47() {
    use zonetimeline_tui::tui::forms::Modal;
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    state.selected_zone = 0;
    state.open_edit_window();

    // Set start_selected to 0
    if let Some(Modal::EditWindow { start_selected, .. }) = &mut state.modal {
        *start_selected = 0;
    }

    state.edit_window_up();

    match &state.modal {
        Some(Modal::EditWindow { start_selected, .. }) => {
            assert_eq!(*start_selected, 47);
        }
        _ => panic!("expected EditWindow"),
    }
}

#[test]
fn edit_window_switch_pane_toggles_between_start_and_end() {
    use zonetimeline_tui::tui::forms::{Modal, Pane};
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    state.selected_zone = 0;
    state.open_edit_window();

    // Starts on Start pane
    match &state.modal {
        Some(Modal::EditWindow { active_pane, .. }) => assert_eq!(*active_pane, Pane::Start),
        _ => panic!("expected EditWindow"),
    }

    state.edit_window_switch_pane();

    match &state.modal {
        Some(Modal::EditWindow { active_pane, .. }) => assert_eq!(*active_pane, Pane::End),
        _ => panic!("expected EditWindow"),
    }

    state.edit_window_switch_pane();

    match &state.modal {
        Some(Modal::EditWindow { active_pane, .. }) => assert_eq!(*active_pane, Pane::Start),
        _ => panic!("expected EditWindow"),
    }
}

#[test]
fn edit_window_navigation_affects_correct_pane_after_switch() {
    use zonetimeline_tui::tui::forms::Modal;
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    state.selected_zone = 0;
    state.open_edit_window();

    let initial_end = match &state.modal {
        Some(Modal::EditWindow { end_selected, .. }) => *end_selected,
        _ => panic!("expected EditWindow"),
    };

    // Switch to End pane and navigate
    state.edit_window_switch_pane();
    state.edit_window_down();

    match &state.modal {
        Some(Modal::EditWindow {
            end_selected,
            start_selected,
            ..
        }) => {
            assert_eq!(*end_selected, initial_end + 1, "end should have moved");
            // start should be unchanged (still 18 for 09:00)
            assert_eq!(*start_selected, 18, "start should not have moved");
        }
        _ => panic!("expected EditWindow"),
    }
}

#[test]
fn edit_window_modal_renders_twin_pane_layout() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    state.selected_zone = 0;
    state.open_edit_window();

    let area = Rect::new(0, 0, 120, 40);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state);
    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();

    assert!(
        text.contains("Working hours: New York"),
        "should show dialog title"
    );
    assert!(text.contains("Start"), "should show Start pane label");
    assert!(text.contains("End"), "should show End pane label");
    assert!(text.contains("09:00"), "should show default start time");
    assert!(text.contains("17:00"), "should show default end time");
    assert!(text.contains("Tab"), "should show Tab hint");
    assert!(text.contains("Enter"), "should show Enter hint");
    assert!(text.contains("Esc"), "should show Esc hint");
}

#[test]
fn edit_window_modal_shows_duration_summary() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    state.selected_zone = 0;
    state.open_edit_window();

    let area = Rect::new(0, 0, 120, 40);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state);
    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();

    // Default 09:00-17:00 = 8h 0m
    assert!(
        text.contains("8h 0m"),
        "should show duration for 09:00-17:00"
    );
}

#[test]
fn edit_window_modal_shows_overnight_indicator() {
    use zonetimeline_tui::tui::forms::Modal;
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    state.selected_zone = 0;
    state.open_edit_window();

    // Set start=22:00 (index 44), end=06:00 (index 12)
    if let Some(Modal::EditWindow {
        start_selected,
        end_selected,
        ..
    }) = &mut state.modal
    {
        *start_selected = 44;
        *end_selected = 12;
    }

    let area = Rect::new(0, 0, 120, 40);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state);
    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();

    assert!(
        text.contains("overnight"),
        "should show overnight indicator"
    );
    assert!(
        text.contains("8h 0m"),
        "should show correct overnight duration"
    );
}

#[test]
fn edit_window_full_workflow_open_navigate_switch_submit() {
    use zonetimeline_tui::tui::forms::{Modal, Pane};
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    state.selected_zone = 0;

    // Open the editor
    state.open_edit_window();
    assert!(matches!(state.modal, Some(Modal::EditWindow { .. })));

    // Navigate start down twice (09:00 -> 09:30 -> 10:00)
    state.edit_window_down();
    state.edit_window_down();
    match &state.modal {
        Some(Modal::EditWindow { start_selected, .. }) => assert_eq!(*start_selected, 20), // 10:00
        _ => panic!("expected EditWindow"),
    }

    // Switch to end pane and navigate up once (17:00 -> 16:30)
    state.edit_window_switch_pane();
    state.edit_window_up();
    match &state.modal {
        Some(Modal::EditWindow {
            active_pane,
            end_selected,
            ..
        }) => {
            assert_eq!(*active_pane, Pane::End);
            assert_eq!(*end_selected, 33); // 16:30
        }
        _ => panic!("expected EditWindow"),
    }

    // Submit
    state.submit_modal().unwrap();
    assert!(state.modal.is_none());

    // Verify result: 10:00-16:30
    let display_idx = state.selected_zone;
    let model_idx = state.display_order[display_idx];
    let zone = &state.model.zones[model_idx];
    assert_eq!(zone.schedule.window.start_minute, 10 * 60);
    assert_eq!(zone.schedule.window.end_minute, 16 * 60 + 30);
}

#[test]
fn edit_window_cancel_does_not_change_model() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    state.selected_zone = 0;
    let display_idx = state.selected_zone;
    let model_idx = state.display_order[display_idx];
    let original_window = state.model.zones[model_idx].schedule.window;

    state.open_edit_window();
    state.edit_window_down();
    state.edit_window_down();
    state.edit_window_down();
    state.cancel_modal();

    assert!(state.modal.is_none());
    assert_eq!(
        state.model.zones[model_idx].schedule.window,
        original_window
    );
}

#[test]
fn resize_guard_targets_80x24_as_absolute_floor() {
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());

    let area = Rect::new(0, 0, 79, 24);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state);
    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();
    assert!(
        text.contains("Resize terminal"),
        "should show resize at 79x24"
    );

    let area = Rect::new(0, 0, 80, 23);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state);
    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();
    assert!(
        text.contains("Resize terminal"),
        "should show resize at 80x23"
    );
}

#[test]
fn renders_at_80x24_not_resize_guard() {
    let mut seed = support::fixture_session();
    seed.nhours = Some(24);
    seed.places = support::places(&["Europe/London", "America/New_York", "Asia/Tokyo"]);

    let model = ComparisonModel::build(seed, support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());

    let area = Rect::new(0, 0, 80, 24);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state);
    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();

    assert!(
        !text.contains("Resize terminal"),
        "80x24 should render the timeline, not the resize message"
    );
}

#[test]
fn single_zone_renders_at_80x24_floor() {
    let mut seed = support::fixture_session();
    seed.nhours = Some(24);
    seed.places = support::places(&["Europe/London"]);

    let model = ComparisonModel::build(seed, support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());

    let area = Rect::new(0, 0, 80, 24);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state); // should not panic

    // At 80x24 the compact ribbon fits, so Normal mode renders with the full label.
    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();
    assert!(text.contains("Zone Timeline"));
    assert!(
        text.contains("London"),
        "should show the zone label at the 80x24 floor, got: {text}"
    );
}

#[test]
fn many_zones_render_at_80x24() {
    let zones: Vec<String> = vec![
        "Europe/London",
        "America/New_York",
        "Asia/Tokyo",
        "Australia/Sydney",
        "Europe/Berlin",
        "America/Los_Angeles",
        "Asia/Shanghai",
        "Europe/Paris",
        "America/Chicago",
        "Asia/Kolkata",
        "Africa/Cairo",
        "Pacific/Auckland",
        "America/Denver",
        "Europe/Moscow",
        "Asia/Singapore",
        "America/Sao_Paulo",
        "Europe/Rome",
        "Asia/Dubai",
        "America/Phoenix",
        "Europe/Istanbul",
        "Asia/Bangkok",
    ]
    .into_iter()
    .map(String::from)
    .collect();

    let zones: Vec<&str> = zones.iter().map(String::as_str).collect();
    let mut seed = support::session_with(&zones);
    seed.sort_mode = SortMode::Manual;

    let model = ComparisonModel::build(seed, support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());

    // Select last zone
    for _ in 0..21 {
        state.focus_down();
    }

    let area = Rect::new(0, 0, 80, 24);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state); // should not panic

    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();
    assert!(text.contains("Zone Timeline"));
}

#[test]
fn help_overlay_renders_at_80x24() {
    let mut seed = support::fixture_session();
    seed.nhours = Some(24);
    seed.places = support::places(&["Europe/London", "America/New_York", "Asia/Tokyo"]);

    let model = ComparisonModel::build(seed, support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    state.show_help = true;

    let area = Rect::new(0, 0, 80, 24);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, &state); // should not panic

    let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();
    // The help overlay should be visible on top of the timeline
    assert!(
        text.contains("Keybindings") || text.contains("help") || text.contains("scroll"),
        "help overlay should render on top of the timeline"
    );
}

#[test]
fn picker_matches_city_names_typed_with_spaces() {
    use zonetimeline_tui::tui::forms::{build_picker_entries, refilter};
    let entries = build_picker_entries(support::fixed_now());
    let names = |filter: &str| -> Vec<&str> {
        refilter(&entries, filter)
            .into_iter()
            .filter(|&i| entries[i].name != "local") // depends on the host's zone
            .map(|i| entries[i].name.as_str())
            .collect()
    };
    for filter in ["new york", "New_York", "york new ", "America/New_York"] {
        assert_eq!(names(filter), ["America/New_York"], "filter {filter:?}");
    }
}

#[test]
fn toggle_view_flips_between_timeline_and_map() {
    use zonetimeline_tui::core::model::ViewMode;
    let model = ComparisonModel::build(support::fixture_session(), support::fixed_now()).unwrap();
    let mut state = AppState::new(model, support::fixed_now());
    assert_eq!(state.view, ViewMode::Timeline);
    state.toggle_view();
    assert_eq!(state.view, ViewMode::Map);
    state.toggle_view();
    assert_eq!(state.view, ViewMode::Timeline);
}

#[test]
fn new_state_opens_in_configured_default_view() {
    use zonetimeline_tui::core::model::ViewMode;
    let mut seed = support::fixture_session();
    seed.default_view = ViewMode::Map;
    let model = ComparisonModel::build(seed, support::fixed_now()).unwrap();
    let state = AppState::new(model, support::fixed_now());
    assert_eq!(state.view, ViewMode::Map);
}

fn fixture_state() -> AppState {
    support::state_at(support::fixture_session(), support::fixed_now())
}

fn utc(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn zones(state: &AppState) -> Vec<&str> {
    state
        .session
        .places
        .iter()
        .map(|p| p.zone.as_str())
        .collect()
}

fn rendered(state: &AppState) -> String {
    let area = Rect::new(0, 0, 120, 36);
    let mut buffer = Buffer::empty(area);
    render_to_buffer(&mut buffer, area, state);
    buffer.content.iter().map(|cell| cell.symbol()).collect()
}

#[test]
fn live_clock_is_followed_until_the_user_moves() {
    let now = support::fixed_now();
    let mut state = fixture_state();
    assert_eq!(state.instant(), now);

    let later = now + SignedDuration::from_mins(31);
    state.refresh_now(later).unwrap();
    assert_eq!(state.instant(), later);
    assert_eq!(state.model.instant, later);

    state.step(1);
    let placed = state.instant();
    state
        .refresh_now(later + SignedDuration::from_hours(30))
        .unwrap();
    assert_eq!(state.instant(), placed);

    state.jump_to_now();
    assert_eq!(state.instant(), later + SignedDuration::from_hours(30));
    state
        .refresh_now(later + SignedDuration::from_hours(31))
        .unwrap();
    assert_eq!(state.instant(), later + SignedDuration::from_hours(31));
}

#[test]
fn steps_land_on_whole_quarter_hours() {
    let now = support::fixed_now() + SignedDuration::from_secs(8 * 60 + 20); // 12:38:20
    let mut state = support::state_at(support::fixture_session(), now);
    state.step(1);
    assert_eq!(state.instant(), utc("2026-04-01T12:45:00Z"));
    state.step(1);
    assert_eq!(state.instant(), utc("2026-04-01T13:00:00Z"));
    state.jump_to_now();
    state.step(-1);
    assert_eq!(state.instant(), utc("2026-04-01T12:30:00Z"));
    state.step(-1);
    assert_eq!(state.instant(), utc("2026-04-01T12:15:00Z"));
}

#[test]
fn step_size_is_configurable() {
    let mut session = support::fixture_session();
    session.step_minutes = 30;
    let mut state = support::state_at(session, support::fixed_now());
    state.step(1);
    assert_eq!(state.instant(), utc("2026-04-01T13:00:00Z"));
}

#[test]
fn stepping_past_midnight_turns_to_the_next_day() {
    let mut state = support::state_at(support::fixture_session(), utc("2026-04-01T23:50:00Z"));
    state.step(1);
    assert_eq!(state.instant(), utc("2026-04-02T00:00:00Z"));
    assert_eq!(state.model.start_utc, utc("2026-04-02T00:00:00Z"));
    assert!(rendered(&state).contains("Thu 02 Apr 2026"));
}

#[test]
fn a_day_keeps_the_time_at_home_across_a_clock_change() {
    let mut session = support::fixture_session();
    session.home = Some(Place::new("Europe/London"));
    let mut state = support::state_at(session, utc("2027-03-27T09:00:00Z")); // Sat 09:00 GMT
    state.shift_day(true);
    assert_eq!(state.instant(), utc("2027-03-28T08:00:00Z")); // Sun 09:00 BST
    state.shift_day(false);
    assert_eq!(state.instant(), utc("2027-03-27T09:00:00Z"));
    state.shift_hours(1);
    assert_eq!(state.instant(), utc("2027-03-27T10:00:00Z"));

    // 01:30 does not exist on the 28th; fall back to 24 hours.
    let mut state = support::state_at(state.session.clone(), utc("2027-03-27T01:30:00Z"));
    state.shift_day(true);
    assert_eq!(state.instant(), utc("2027-03-28T01:30:00Z"));
}

#[test]
fn an_explicit_start_time_stays_put() {
    let mut session = support::fixture_session();
    session.anchor_time = Some(time(14, 30, 0, 0));
    let mut state = support::state_at(session, support::fixed_now());
    assert_eq!(state.instant(), utc("2026-04-01T14:30:00Z"));
    state
        .refresh_now(support::fixed_now() + SignedDuration::from_hours(24))
        .unwrap();
    assert_eq!(state.instant(), utc("2026-04-01T14:30:00Z"));
}

#[test]
fn goto_box_moves_reports_errors_and_returns_to_live() {
    use zonetimeline_tui::tui::forms::Modal;
    let mut state = fixture_state();
    let type_in = |state: &mut AppState, text: &str| {
        state.open_goto();
        text.chars().for_each(|ch| state.push_modal_char(ch));
        state.submit_modal().unwrap();
    };

    type_in(&mut state, "2027-07-01 09:00");
    assert!(state.modal.is_none());
    assert_eq!(state.instant(), utc("2027-07-01T09:00:00Z"));
    assert!(rendered(&state).contains("Pinned"));

    type_in(&mut state, "25:00");
    assert!(matches!(
        &state.modal,
        Some(Modal::GoTo { error: Some(_), .. })
    ));
    assert!(rendered(&state).contains("Try 15:30"));
    assert_eq!(state.instant(), utc("2027-07-01T09:00:00Z"));
    state.pop_modal_char();
    assert!(matches!(
        &state.modal,
        Some(Modal::GoTo { error: None, .. })
    ));
    state.cancel_modal();

    type_in(&mut state, "");
    assert_eq!(state.pinned, None);
}

#[test]
fn places_can_be_added_moved_and_removed() {
    let mut state = fixture_state();
    state.session.sort_mode = SortMode::Manual;
    state.cycle_sort_mode();
    while state.session.sort_mode != SortMode::Manual {
        state.cycle_sort_mode();
    }
    state.selected_zone = 0;

    state.add_zone("Asia/Tokyo".to_string()).unwrap();
    assert_eq!(
        zones(&state),
        ["Europe/London", "Asia/Tokyo", "America/New_York"]
    );
    assert_eq!(state.selected_place().unwrap().place.zone, "Asia/Tokyo");

    state.move_up();
    assert_eq!(
        zones(&state),
        ["Asia/Tokyo", "Europe/London", "America/New_York"]
    );
    state.move_up(); // already first
    assert_eq!(state.selected_place().unwrap().place.zone, "Asia/Tokyo");
    state.move_down();
    state.move_down();
    state.move_down(); // already last
    assert_eq!(
        zones(&state),
        ["Europe/London", "America/New_York", "Asia/Tokyo"]
    );

    state.remove_selected().unwrap();
    assert_eq!(
        state.selected_place().unwrap().place.zone,
        "America/New_York"
    );
    state.remove_selected().unwrap();
    assert!(state.remove_selected().is_err(), "the last place stays");
    assert_eq!(zones(&state), ["Europe/London"]);
}

#[test]
fn moving_a_place_outside_manual_sort_explains_why() {
    let mut state = fixture_state();
    let before = state.display_order.clone();
    state.move_down();
    assert!(state.status.unwrap().contains("Manual sort"));
    assert_eq!(state.display_order, before);
}

#[test]
fn utc_is_an_ordinary_place() {
    let mut state = fixture_state();
    state.add_zone("UTC".to_string()).unwrap();
    assert_eq!(state.selected_place().unwrap().label, "UTC");
    assert!(state.add_zone("utc".to_string()).is_err());
    state.remove_selected().unwrap();
    assert!(!zones(&state).contains(&"UTC"));

    state.open_add_zone();
    match &state.modal {
        Some(zonetimeline_tui::tui::forms::Modal::AddZone { entries, .. }) => {
            assert_eq!(entries.iter().filter(|e| e.name == "UTC").count(), 1);
            assert!(!entries.iter().any(|e| e.name == "Etc/UTC"));
        }
        other => panic!("expected AddZone modal, got {other:?}"),
    }
}

#[test]
fn hours_and_days_are_stored_only_when_they_differ_from_the_defaults() {
    use zonetimeline_tui::tui::forms::Modal;
    let mut state = fixture_state();
    state.open_edit_window();
    state.submit_modal().unwrap();
    assert!(
        state
            .session
            .places
            .iter()
            .all(|p| p.hours.is_none() && p.days.is_none())
    );

    state.open_edit_window();
    state.edit_window_down();
    state.edit_window_toggle_day(Weekday::Saturday);
    assert!(rendered(&state).contains("6Sat"));
    state.submit_modal().unwrap();
    let place = &state.selected_place().unwrap().place;
    assert_eq!(place.hours.unwrap().to_string(), "09:30-17:00");
    assert_eq!(place.days.unwrap().to_string(), "Mon-Sat");

    // Reopening shows the saved values.
    state.open_edit_window();
    match state.modal {
        Some(Modal::EditWindow {
            start_selected,
            days,
            ..
        }) => {
            assert_eq!(start_selected, 19);
            assert!(days.contains(Weekday::Saturday));
        }
        ref other => panic!("expected EditWindow, got {other:?}"),
    }
}

#[test]
fn home_sets_the_day_and_axis_and_clears_with_its_place() {
    let mut state = fixture_state();
    state.toggle_home(); // New York is first by offset
    assert_eq!(state.model.home_label, "New York");
    assert_eq!(state.model.start_utc, utc("2026-04-01T04:00:00Z"));
    let text = rendered(&state);
    assert!(text.contains("New York ⌂"));
    assert!(text.contains("Wed 01 Apr 2026 08:30 New York · 12:30 UTC"));

    state.toggle_home();
    assert_eq!(state.session.home, None);
    state.toggle_home();
    state.remove_selected().unwrap();
    assert_eq!(state.session.home, None);
}

/// A state whose edits are saved to `path`.
fn stored_state(path: &std::path::Path, session_only: bool) -> AppState {
    let source = ConfigSource::new(None, path.to_path_buf());
    let mut state = fixture_state();
    state.store = Some(Store::new(source, FileConfig::default(), session_only));
    state
}

fn load(path: &std::path::Path) -> FileConfig {
    load_file_config(&ConfigSource::new(
        Some(path.to_path_buf()),
        path.to_path_buf(),
    ))
    .unwrap()
}

#[test]
fn edits_are_saved_as_they_happen() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("nested").join("custom.toml");
    let mut state = stored_state(&path, false);

    state.step(1);
    state.toggle_view();
    assert!(!path.exists(), "looking around saves nothing");

    state.add_zone("Asia/Tokyo".to_string()).unwrap();
    assert_eq!(load(&path).places, state.session.places);
    state.toggle_home();
    assert_eq!(load(&path).home, state.session.home);
    state.cycle_sort_mode();
    assert_eq!(load(&path).general.sort_mode, Some(state.session.sort_mode));
    state.remove_selected().unwrap();
    assert_eq!(load(&path).places, state.session.places);
    assert_eq!(load(&path).home, None);
    assert_eq!(load(&path).general.default_view, None);
}

#[test]
fn command_line_places_are_saved_only_on_request() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let mut state = stored_state(&path, true);

    state.add_zone("Asia/Tokyo".to_string()).unwrap();
    assert!(!path.exists());
    assert!(state.status.as_ref().unwrap().contains("press s"));

    state.toggle_view();
    state.save().unwrap();
    assert_eq!(load(&path).places.len(), 3);
    assert_eq!(load(&path).general.default_view, Some(state.view));

    state.remove_selected().unwrap();
    assert_eq!(load(&path).places.len(), 2, "saving continues afterwards");
}

#[test]
fn an_unreadable_config_is_never_overwritten() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "[[places]\nzone = ").unwrap();
    let mut state = fixture_state();
    state.store = Some(Store::unreadable(ConfigSource::new(None, path.clone())));

    state.add_zone("Asia/Tokyo".to_string()).unwrap();
    assert!(state.status.as_ref().unwrap().contains("Not saved"));
    assert!(state.save().is_err());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "[[places]\nzone = "
    );
}

#[test]
fn dates_too_far_away_are_refused_without_moving() {
    let mut state = fixture_state();
    let go = |state: &mut AppState, text: &str| {
        state.open_goto();
        text.chars().for_each(|ch| state.push_modal_char(ch));
        state.submit_modal().unwrap();
        state.cancel_modal();
    };
    for far in ["9999-12-30", "-99999999h", "+70000000h", "0000-06-01"] {
        go(&mut state, far);
        assert_eq!(state.instant(), support::fixed_now(), "{far}");
    }
    for near in ["8999-12-31", "0001-01-02"] {
        go(&mut state, near);
        assert_ne!(state.instant(), support::fixed_now(), "{near}");
        state.shift_day(true);
        rendered(&state);
        state.jump_to_now();
    }
}
