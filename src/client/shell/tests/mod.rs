use super::*;
use crate::api::schema::AgentStatus;
use crate::protocol::{
    ClientShellAgent, ClientShellPane, ClientShellTab, ClientShellWorktree, PaneSurfacePane,
    PaneSurfaceSplit, PaneSurfaceSplitDirection, SurfaceRect,
};
use crossterm::event::MouseEvent;
mod text_editing;

#[test]
fn hurrdurr_right_click_toggles_agent_on_active_endpoint() {
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&Config::default()));
    let mut s = snapshot();
    s.agents.push(ClientShellAgent {
        pane_id: "pane_1".into(), workspace_id: "ws_1".into(), tab_id: "tab_1".into(),
        name: Some("review".into()), display_agent: None, agent: Some("pi".into()),
        title: None, terminal_title: None, terminal_title_stripped: None,
        agent_status: AgentStatus::Idle, state_change_seq: 10,
        state_labels: vec![], tokens: vec![], focused: true,
    });
    state.set_snapshot(Box::new(s));
    state.set_pane_surface(surface());
    for expected in [AgentStatus::Done, AgentStatus::Idle] {
        state.compose(120, 40).unwrap();
        let rect = state.hits.agents[0].0;
        state.handle_raw_events(vec![RawInputEvent::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Right),
            column: rect.x + 1, row: rect.y, modifiers: KeyModifiers::empty(),
        })]);
        assert_eq!(state.snapshot.as_ref().unwrap().agents[0].agent_status, expected);
    }
}

#[test]
fn hurrdurr_right_sidebar_nested_click_and_tab_label() {
    let mut config = Config::default();
    config.ui.sidebar_right = true;
    config.ui.show_tab_numbers = true;
    config.ui.hide_tab_bar_when_single_tab = false;
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&config));
    let mut s = snapshot();
    s.workspaces[0].custom_label = true;
    s.workspaces[0].label = "@/Work/Client/API".into();
    s.tabs[0].custom_label = true;
    s.tabs[0].label = "Build".into();
    state.set_snapshot(Box::new(s));
    state.set_pane_surface(surface());
    let frame = state.compose(120, 40).unwrap();
    assert!(frame_rows(&frame).join(" ").contains("1: Build"));
    assert_eq!(state.hits.folders.len(), 2);
    let rect = state.hits.folders[0].0;
    assert!(rect.x > 60);
    state.handle_raw_events(vec![RawInputEvent::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: rect.x + 1, row: rect.y, modifiers: KeyModifiers::empty(),
    })]);
    state.compose(120, 40).unwrap();
    assert_eq!(state.hits.folders.len(), 1);
    assert!(state.hits.workspaces.is_empty());
}

#[test]
fn hurrdurr_sync_menu_routes_text_and_zoom_disarms_it() {
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&Config::default()));
    let mut s = snapshot();
    let mut other = s.panes[0].clone();
    other.pane_id = "pane_2".into();
    other.focused = false;
    s.panes.push(other);
    state.set_snapshot(Box::new(s.clone()));
    state.set_pane_surface(surface());
    state.open_pane_context_menu("pane_2".into(), 5, 5);
    let Some(ClientShellOverlay::ContextMenu(menu)) = &state.overlay else { panic!("menu missing") };
    let index = menu.items().iter().position(|i| i.action == ClientContextMenuAction::SyncInput).unwrap();
    state.activate_context_menu_item(index, &mut ClientShellInput::default());
    let frame = state.compose(120, 40).unwrap();
    assert!(frame_rows(&frame).join(" ").contains("SYNC 2"));
    let sent = state.handle_raw_events(vec![RawInputEvent::Paste("abc".into())]);
    assert_eq!(sent.requests.iter().filter(|r| matches!(r, ClientMessage::ClientShellPaneInput { .. })).count(), 2);
    s.revision += 1;
    s.tabs[0].zoomed = true;
    state.set_snapshot(Box::new(s));
    assert!(state.sync_panes.is_empty());
}

#[test]
fn hurrdurr_sync_fans_out_and_rejects_stale_targets() {
    let mut snapshot = snapshot();
    let mut second = snapshot.panes[0].clone();
    second.pane_id = "second".into();
    snapshot.panes.push(second);
    let ids = vec!["pane_1".to_string(), "second".to_string()];
    assert!(super::state::valid_sync_group(&snapshot, &ids));
    let mut outcome = ClientShellInput::default();
    push_target_event(ClientInputTarget::Group(ids.clone()),
        ClientPaneInputEvent::Paste("abc".into()), &mut outcome);
    assert_eq!(outcome.requests.len(), 2);
    for (req, expected) in outcome.requests.iter().zip(&ids) {
        assert!(matches!(req, ClientMessage::ClientShellPaneInput { pane_id, events }
            if pane_id == expected && events == &[ClientPaneInputEvent::Paste("abc".into())]));
    }
    snapshot.focused_tab_id = None;
    assert!(!super::state::valid_sync_group(&snapshot, &ids));
}

pub(super) fn snapshot() -> ClientShellSnapshot {
    ClientShellSnapshot {
        boot_id: "boot-1".into(),
        revision: 1,
        config_diagnostic: None,
        product_announcement: None,
        update_available: None,
        update_install_command: "hurrdurr update".into(),
        server_keybindings_toml: None,
        latest_release_notes_available: false,
        integration_updates_available: false,
        worktree_directory: "/tmp/hurrdurr-worktrees".into(),
        release_notes: None,
        focused_workspace_id: Some("ws_1".into()),
        focused_tab_id: Some("tab_1".into()),
        focused_pane_id: Some("pane_1".into()),
        tab_bar_right: Vec::new(),
        tab_bar_right_separator: " ".into(),
        agent_view_label: None,
        agent_order: Vec::new(),
        workspaces: vec![ClientShellWorkspace {
            workspace_id: "ws_1".into(),
            active_tab_id: "tab_1".into(),
            new_workspace_cwd: "/repo".into(),
            number: 1,
            label: "client-shell".into(),
            custom_label: false,
            branch: Some("main".into()),
            git_ahead_behind: None,
            tokens: Vec::new(),
            worktree: None,
            focused: true,
            agent_status: AgentStatus::Idle,
        }],
        tabs: vec![ClientShellTab {
            tab_id: "tab_1".into(),
            workspace_id: "ws_1".into(),
            number: 1,
            label: "1".into(),
            custom_label: false,
            zoomed: false,
            focused: true,
            agent_status: AgentStatus::Idle,
        }],
        panes: vec![ClientShellPane {
            pane_id: "pane_1".into(),
            workspace_id: "ws_1".into(),
            tab_id: "tab_1".into(),
            label: None,
            cwd: Some("/repo".into()),
            foreground_cwd: Some("/repo".into()),
            focused: true,
            right_click_passthrough: false,
        }],
        agents: Vec::new(),
        commands: Vec::new(),
    }
}

fn worktree_list_result(open_workspace_id: Option<&str>) -> crate::api::schema::ResponseResult {
    crate::api::schema::ResponseResult::WorktreeList {
        source: crate::api::schema::WorktreeSourceInfo {
            repo_key: "repo-key".into(),
            repo_name: "repo".into(),
            repo_root: "/repo".into(),
            source_checkout_path: "/repo".into(),
            source_workspace_id: Some("ws_1".into()),
        },
        worktrees: vec![crate::api::schema::WorktreeInfo {
            path: "/repo-feature".into(),
            branch: Some("feature".into()),
            is_bare: false,
            is_detached: false,
            is_prunable: false,
            is_linked_worktree: true,
            open_workspace_id: open_workspace_id.map(str::to_owned),
            label: "repo".into(),
        }],
    }
}

fn surface() -> PaneSurfaceFrame {
    let surface_buffer = Buffer::with_lines(["LIVE", "PANE"]);
    PaneSurfaceFrame {
        boot_id: "boot-1".into(),
        projection_revision: 1,
        surface_revision: 1,
        frame: FrameData::from_ratatui_buffer_with_hyperlinks(
            &surface_buffer,
            Some(crate::protocol::CursorState {
                x: 1,
                y: 1,
                visible: true,
                shape: 2,
            }),
            &[],
        ),
        panes: vec![PaneSurfacePane {
            pane_id: "pane_1".into(),
            content_revision: 0,
            rect: SurfaceRect {
                x: 0,
                y: 0,
                width: 4,
                height: 2,
            },
            inner_rect: SurfaceRect {
                x: 0,
                y: 0,
                width: 4,
                height: 2,
            },
            scrollbar_rect: None,
            scroll: None,
            focused: true,
            mouse_reporting: false,
            sgr_pixel_mouse: false,
            alternate_screen_active: false,
            pixel_width: 0,
            pixel_height: 0,
        }],
        splits: Vec::new(),
        popup: None,
        graphics: crate::protocol::SurfaceGraphicsScene::default(),
    }
}

fn frame_rows(frame: &FrameData) -> Vec<String> {
    frame
        .cells
        .chunks(frame.width as usize)
        .map(|row| row.iter().map(|cell| cell.symbol.as_str()).collect())
        .collect()
}

/// Absolute cell position of `needle` inside `area`, for style assertions.
fn cell_symbol_position(frame: &FrameData, area: Rect, needle: &str) -> (u16, u16) {
    let rows = frame_rows(frame);
    for y in area.y..area.bottom().min(frame.height) {
        let row = &rows[y as usize];
        let slice = row
            .chars()
            .skip(area.x as usize)
            .take(area.width as usize)
            .collect::<String>();
        if let Some(byte) = slice.find(needle) {
            let column = slice[..byte].chars().count() as u16 + area.x;
            return (column, y);
        }
    }
    let visible = (area.y..area.bottom().min(frame.height))
        .map(|y| {
            rows[y as usize]
                .chars()
                .skip(area.x as usize)
                .take(area.width as usize)
                .collect::<String>()
        })
        .collect::<Vec<_>>();
    panic!("symbol {needle:?} not found in {area:?}: {visible:?}");
}

fn pane_scroll_result(
    offset_from_bottom: u64,
    max_offset_from_bottom: u64,
    viewport_rows: u64,
) -> crate::api::schema::ResponseResult {
    crate::api::schema::ResponseResult::PaneInfo {
        pane: crate::api::schema::PaneInfo {
            pane_id: "pane_1".into(),
            terminal_id: "terminal_1".into(),
            workspace_id: "ws_1".into(),
            tab_id: "tab_1".into(),
            focused: true,
            cwd: None,
            foreground_cwd: None,
            restore_error: None,
            label: None,
            agent: None,
            title: None,
            terminal_title: None,
            terminal_title_stripped: None,
            display_agent: None,
            agent_status: crate::api::schema::AgentStatus::Unknown,
            state_labels: HashMap::new(),
            tokens: HashMap::new(),
            agent_session: None,
            scroll: Some(crate::api::schema::PaneScrollInfo {
                offset_from_bottom,
                max_offset_from_bottom,
                viewport_rows,
            }),
            revision: 0,
        },
    }
}

fn copy_search_result(
    matches: Vec<crate::api::schema::PaneTextRange>,
    current: Option<u32>,
) -> crate::api::schema::ResponseResult {
    let total = matches.len() as u64;
    crate::api::schema::ResponseResult::PaneCopySearch {
        pane_id: "pane_1".into(),
        content_revision: 0,
        matches,
        total,
        current,
        current_global: current.map(u64::from),
    }
}

fn surface_with_popup() -> PaneSurfaceFrame {
    let mut surface = surface();
    let popup_buffer = Buffer::with_lines(["popup-live", "", ""]);
    surface.popup = Some(Box::new(crate::protocol::ClientShellPopupSurface {
        terminal_id: "terminal-popup".into(),
        title: "popup title".into(),
        width: Some(crate::protocol::ClientShellPopupSize::Cells(12)),
        height: Some(crate::protocol::ClientShellPopupSize::Cells(5)),
        frame: FrameData::from_ratatui_buffer_with_hyperlinks(
            &popup_buffer,
            Some(crate::protocol::CursorState {
                x: 2,
                y: 1,
                visible: true,
                shape: 1,
            }),
            &[],
        ),
        mouse_reporting: true,
        sgr_pixel_mouse: false,
        pixel_width: 0,
        pixel_height: 0,
    }));
    surface
}

mod agents_worktrees_notifications;
mod chrome_context;
mod close_pane;
mod close_tab;
mod copy;
mod endpoint_requests;
mod endpoints;
mod graphics;
mod input_conformance;
#[path = "input.rs"]
mod input_domain;
mod keybindings_settings;
mod link_hover;
mod mobile;
mod mouse_selection;
mod popup_focus_projection;
mod startup_overlays;
