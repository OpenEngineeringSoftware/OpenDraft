//! Frame updates and profile persistence.

use eframe::egui;

use super::LoriCADApp;
use crate::dock;

impl eframe::App for LoriCADApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        self.capture_dynamic_keys(ctx, input);
    }

    fn ui(&mut self, root: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = &root.ctx().clone();
        self.apply_layout_request(ctx);
        if !self.io_waker_set {
            // A finished file job wakes the window to collect it.
            let ctx = ctx.clone();
            self.state.io.set_waker(move || ctx.request_repaint());
            self.io_waker_set = true;
        }
        self.poll_io();
        self.state.report_picker_problem();
        self.tick_updates(ctx);
        self.state.pump_command();
        self.state.feed_hatch_steps();
        self.update_automation(ctx);
        self.state.sync_mtext_editor();
        self.state.sync_xref_load();
        self.handle_files_and_exit(ctx);
        self.file_menu_shortcut(ctx);
        self.route_typing_to_command_line(ctx);
        self.handle_shortcuts(ctx);
        self.ribbon(root);
        self.document_tabs(root);
        self.status_bar(root);
        self.panels(root);
        self.snap_menu(ctx);
        self.context_menu(ctx);
        self.tool_windows(ctx);
        if self.alias_editor_window(ctx) {
            if let Some(storage) = frame.storage_mut() {
                self.state.settings.save(storage);
                storage.flush();
            }
        }
        self.confirm_dialog(ctx);
        self.large_open_dialog(ctx);
        self.block_close_dialog(ctx);
        self.consent_dialog(ctx);
        self.autosave_when_due(ctx);
        self.update_window_title(ctx);
        crate::window_memory::observe(ctx);
        // Cancel appears once file work has taken a while; get a frame then.
        if self.state.io_busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        // A command between prompts is busy for a moment: look again soon.
        // One waiting for the user needs no frames until the user acts.
        if self.state.command_working() {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.state.settings.save(storage);
        self.updates.save(storage);
        self.state.defaults().save(storage);
        dock::save(&self.dock, &self.places, storage);
        self.detached.save(storage);
        self.state.recent.save(storage);
        crate::window_memory::save(storage);
    }
}
