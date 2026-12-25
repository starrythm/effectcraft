//! Drawing single panels inside a window another application owns.
//!
//! The host installs the interface runtime, fonts and visuals (with the `medium` and `semibold`
//! families), and calls [`EffectcraftApp::tick`] from its logic pass.

use super::*;
use crate::dock::PanelKind;

impl EffectcraftApp {
    /// Draw `panel` in `rect` without EffectCraft's own menu bar, header, dock or shortcuts.
    pub fn embed_panel(&mut self, ui: &mut egui::Ui, panel: PanelKind, rect: egui::Rect) {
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
        self.auto.begin_frame();
        self.ui.timeline.scope_links(self.session.script_ui.project_epoch);
        panels::effect_controls::scope_lock(self);
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("effectcraft-panel", panel.id())).max_rect(rect));
        child.set_clip_rect(rect);
        child.painter().rect_filled(rect, 0.0, self.tokens.app_bg);
        panels::show(self, &mut child, panel, rect);
        panels::dialogs::show(self, &ctx);
        self.framework_dialogs.run(ui);
        self.input_active = ctx.input(|i| !i.events.is_empty() || i.pointer.any_down() || i.pointer.is_moving());
        self.last_pointer_down = ctx.input(|i| i.pointer.any_down());
        panels::viewer_text::finish_ime(self, ui);
    }
}
