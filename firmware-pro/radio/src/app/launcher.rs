use super::{overlay, App, Mode};
use pro_hardware_core::launcher::{items, Item};

/// Every launcher slot is an overlay app now
pub fn total_item_count() -> usize {
    items(false).len()
}

pub fn label_at(app: &mut App, index: usize, w: &mut dyn core::fmt::Write) {
    if let Some((label, _)) = items(app.mode == Mode::ToolsMenu).get(index) { let _ = w.write_str(label); }
}

pub fn is_available_at(app: &mut App, index: usize) -> bool {
    match item(app, index) { Some(Item::Overlay(slot)) => overlay::slot_valid(app, slot), Some(_) => true, None => false }
}
pub fn selected(app: &App) -> usize { if app.mode == Mode::ToolsMenu { app.tools_index } else { app.launcher_index } }
pub fn item(app: &App, index: usize) -> Option<Item> {
    items(app.mode == Mode::ToolsMenu).get(index).map(|x| x.1)
}
