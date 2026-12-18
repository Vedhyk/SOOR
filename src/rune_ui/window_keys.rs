use super::*;

/// Shortcut recording takes every key; Command-1 through 9 open the
/// sidebar's panes in order; otherwise Escape closes Shortcut mode,
/// the sound sets sheet, the picker, or the open menu.
pub(super) fn on_key(ui: &mut Ui, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
    #[cfg(hex_live_knobs)]
    if knobs::key(ui, event, tx) {
        return true;
    }
    if settings::on_key(ui, event, tx) {
        return true;
    }
    if ui.find.open {
        // The popover's field and modal scope own this key, not pane shortcuts.
        return false;
    }
    if find_popover::open_key(ui, event, tx) {
        return true;
    }
    // Ctrl+Q quits Hex on Linux, as Quit Hex in the sidebar does (#808).
    // macOS's menu bar owns ⌘Q; Windows quits from its tray.
    #[cfg(target_os = "linux")]
    if event.key == rune::Key::Command('q') && !event.mods.shift && !event.mods.alt {
        ui.quit();
        return true;
    }
    // ⌘F (Ctrl+F off macOS) searches Labs or General.
    if ui.labs_open && ui.find.local_find_allowed(event) {
        labs::focus_search(ui);
        return true;
    }
    if let rune::Key::Command(digit @ '1'..='9') = event.key
        && !event.mods.alt
        && ui.modal.is_none()
        && ui.tour.is_none()
    {
        let index = digit as usize - '1' as usize;
        let pane = labs::order(ui).get(index).copied();
        if let Some(pane) = pane {
            ui.select_pane(pane, tx);
        }
        return pane.is_some();
    }
    if event.key != rune::Key::Escape {
        return false;
    }
    if let Some(s) = ui.first_run.as_mut()
        && s.skip_scene()
    {
        return true;
    }
    if let Some(modal) = ui.modal {
        // A row's open menu or searchable picker inside Calls or Auto-send
        // rules closes before the sheet itself.
        #[cfg(hex_capture)]
        if modal == Modal::RoutingRules && scrawl::routing_rules::close_picker(ui) {
            return true;
        }
        let inner_menu = (modal == Modal::Calls && matches!(ui.open, Some(Menu::Call(_))))
            || (modal == Modal::Picker && ui.open == Some(Menu::Pick("picker-language")));
        if inner_menu {
            ui.open = None;
        } else {
            ui.close_modal();
        }
        true
    } else if ui.open.is_some() {
        ui.open = None;
        true
    } else {
        match ui.pane {
            Pane::General => ui.history.cancel_clear(tx),
            Pane::History => ui.history.cancel_delete(tx),
            Pane::Modes => modes::cancel_delete(ui, tx),
            Pane::Meetings => meetings::cancel_edit(ui),
            _ => false,
        }
    }
}
