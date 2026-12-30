//! Drawing single panels inside a window another application owns.
//!
//! The host installs the interface runtime, fonts and visuals (with the `medium` and `semibold`
//! families), and calls [`EffectcraftApp::tick`] from its logic pass.

use super::*;
use crate::dock::PanelKind;

/// Whether a shortcut acts on layers, and not on the project, the window or panels the host has none of.
fn acts_on_layers(id: &str) -> bool {
    match id.split_once('.') {
        Some(("timeline" | "prop" | "effect", _)) => true,
        Some(("time", name)) => name != "set",
        Some(("layer", name)) => !matches!(name, "addItem" | "replaceSource" | "openLayer" | "openSource"),
        Some(("edit", name)) => {
            matches!(name, "clear" | "copy" | "copyWithPropertyLinks" | "cut" | "deselectAll" | "duplicate" | "paste" | "pasteReversedKeyframes" | "selectAll" | "splitLayer")
        }
        _ => id == "comp.addMarker",
    }
}

impl EffectcraftApp {
    /// Whether a dialog of the layers is open. It has the keyboard.
    pub fn embed_dialog_open(&self) -> bool {
        self.dialog.is_some()
    }

    /// Take the presses that are shortcuts of the layers out of the window's `events`. The next
    /// [`Self::embed_panel`] runs them. For a host whose own shortcuts would act on them otherwise:
    /// Delete with a layer selected is for the layer.
    pub fn embed_keys(&mut self, ctx: &egui::Context, events: &mut Vec<egui::Event>) {
        if self.dialog.is_some() {
            if events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Escape, pressed: true, .. })) {
                menus::escape_dialog(self, ctx);
                events.retain(|e| !matches!(e, egui::Event::Key { key: egui::Key::Escape, .. }));
            }
            return;
        }
        if ctx.text_edit_focused() {
            return;
        }
        events.retain(|event| {
            let escape = matches!(event, egui::Event::Key { key: egui::Key::Escape, .. });
            self.embedded_escape |= matches!(event, egui::Event::Key { key: egui::Key::Escape, pressed: true, .. });
            !escape
        });
        if crate::widgets::any_menu_open(ctx) {
            return;
        }
        self.ui.focused = PanelKind::Timeline;
        let binds = menus::bindings(&self.session);
        let mut commands = Vec::new();
        let mut typed = false;
        events.retain(|event| {
            let run = match event {
                egui::Event::Copy => Some(("edit.copy".to_owned(), serde_json::json!({}))),
                egui::Event::Cut => Some(("edit.cut".to_owned(), serde_json::json!({}))),
                egui::Event::Paste(_) | egui::Event::PasteImage(_) => Some(("edit.paste".to_owned(), serde_json::json!({}))),
                egui::Event::Key { key: egui::Key::Delete | egui::Key::Backspace, pressed: true, modifiers, repeat, .. } => {
                    if !modifiers.any() && !repeat {
                        commands.push(("edit.clear".to_owned(), serde_json::json!({})));
                    }
                    return false;
                }
                egui::Event::Key { key, physical_key, pressed: true, modifiers, repeat } => {
                    let bound = menus::effective_binding(self, &binds, *key, *modifiers, *physical_key).ok().flatten();
                    let Some(command) = bound.filter(|(id, _)| acts_on_layers(id)) else { return true };
                    typed |= !modifiers.command;
                    if *repeat && !command.0.starts_with("time.") {
                        return false;
                    }
                    Some(command)
                }
                // What the press of a plain letter also types.
                egui::Event::Text(_) if typed => return false,
                _ => None,
            };
            let taken = run.is_some();
            commands.extend(run);
            !taken
        });
        // A paste comes as a press of its keys, as what was pasted, or both.
        commands.dedup_by(|a, b| a.0 == "edit.paste" && a.0 == b.0);
        self.embedded_commands.extend(commands);
    }

    /// [`Self::embed_panels`] with one panel.
    pub fn embed_panel(&mut self, ui: &mut egui::Ui, panel: PanelKind, rect: egui::Rect) {
        self.embed_panels(ui, &[(panel, rect)]);
    }

    /// Draw each panel in its rectangle without EffectCraft's own menu bar, header, dock or
    /// shortcuts. All of a pass's panels go in one call.
    pub fn embed_panels(&mut self, ui: &mut egui::Ui, shown: &[(PanelKind, egui::Rect)]) {
        let ctx = ui.ctx().clone();
        panels::viewer_text::begin_ui(&ctx);
        panels::viewer_text::install_hooks(&ctx);
        let language = crate::i18n::language(self);
        crate::i18n::set_current(language);
        self.styled = true;
        self.styled_language = language;
        self.fonts_ready = true;
        self.embedded = true;
        self.tokens = Tokens::from_prefs(&self.session.prefs, self.ui.theme);
        // A clip has few layers: rows as easy to hit as a track.
        self.tokens.row_h = 28.0;
        self.auto.begin_frame();
        self.ui.timeline.scope_links(self.session.script_ui.project_epoch);
        panels::effect_controls::scope_lock(self);
        // Straight into this draw: the host's window has uses of its own for the key.
        let escape = std::mem::take(&mut self.embedded_escape);
        if escape {
            let press = egui::Event::Key { key: egui::Key::Escape, physical_key: Some(egui::Key::Escape), pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
            ctx.input_mut(|i| i.events.insert(0, press));
        }
        for (id, params) in std::mem::take(&mut self.embedded_commands) {
            if let Err(error) = menus::invoke(self, &ctx, &id, params) {
                self.ui.status = error;
            }
        }
        for &(panel, rect) in shown {
            let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("effectcraft-panel", panel.id())).max_rect(rect));
            child.set_clip_rect(rect);
            child.painter().rect_filled(rect, 0.0, self.tokens.app_bg);
            panels::show(self, &mut child, panel, rect);
        }
        panels::dialogs::show(self, &ctx);
        self.framework_dialogs.run(ui);
        self.input_active = ctx.input(|i| !i.events.is_empty() || i.pointer.any_down() || i.pointer.is_moving());
        self.last_pointer_down = ctx.input(|i| i.pointer.any_down());
        panels::viewer_text::finish_ime(self, ui);
        if escape {
            ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        }
    }
}
