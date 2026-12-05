// A Windows release build is a windowed program: without this, double-clicking it
// opens a console window beside it, and closing that window ends the app. A debug
// build keeps its console. (`loricad-mcp` stays a console program: it talks over
// standard input and output.) Panics are recorded in `crash.log` instead; see
// `crash_log`.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

// The translations in `locales/`, shared by the whole program (see `language`).
// A text with no translation is shown in English, as written in the code.
rust_i18n::i18n!("../../locales");

mod alias_settings;
mod align_cmd;
mod app;
mod arc_cmd;
mod array_cmd;
mod array_edit;
mod array_make;
mod array_path;
mod assistant;
mod attdef_cmd;
mod attr_rows;
mod attribute_dialog_cmd;
mod attribute_edit;
#[cfg(test)]
mod attribute_flow_tests;
mod attribute_form;
mod attribute_memory;
#[cfg(test)]
mod attribute_numbering_tests;
mod attribute_prompt;
mod attribute_rows;
mod attribute_sync_cmd;
#[cfg(test)]
mod attribute_test_util;
#[cfg(test)]
mod attribute_values_tests;
mod automation;
mod autosave;
mod block_cmd;
mod block_commands;
mod block_dialog_cmd;
mod block_editor;
mod block_export;
mod block_name_row;
mod block_rename;
mod blocks_palette;
mod boundary_cmd;
mod break_cmd;
mod build_info;
mod cancel_settle;
mod canvas_style;
mod ccs_cmd;
#[cfg(test)]
mod ccs_orient_tests;
mod circle;
mod circle_arc_commands;
mod clipboard;
mod cmd_aliases;
mod cmdline;
mod colour_row;
mod colour_ui;
mod command_language;
mod command_record;
mod commands;
mod content_library;
mod content_manager;
mod coordinates;
mod corner_memory;
mod corners;
mod crash_log;
mod defaults;
mod detached;
#[cfg(test)]
mod dialog_language_tests;
mod dialogs;
mod dim_override_cmd;
mod dim_style_draft;
mod dim_style_table;
mod dim_vars;
mod dim_vars_extra;
mod dimension_angular_cmd;
mod dimension_centre_cmd;
mod dimension_chain_cmd;
mod dimension_cmd;
mod dimension_commands;
mod dimension_edit_cmd;
mod dimension_jogged_cmd;
mod dimension_ordinate_cmd;
mod dimension_space_cmd;
mod divide_cmd;
mod dock;
mod donut_cmd;
mod draw;
mod draw_order;
mod dynamic_block_cmd;
mod dynamic_block_prompts;
mod dynamic_input;
mod dynamic_lookup_cmd;
mod dynamic_parameter_cmd;
mod dynamic_rows;
mod dynamic_settings;
mod dynamic_visibility_cmd;
mod edges;
mod edges_options;
mod edges_sweep;
mod ellipse_cmd;
mod erase;
mod explode;
mod field_cmd;
mod field_context;
mod field_dialog_cmd;
mod field_picker;
mod field_refresh;
mod field_text_edit;
mod file_io;
mod files;
mod frame_readout;
mod grips;
mod hatch_areas;
mod hatch_cmd;
mod hatch_edit;
mod hatch_gallery;
mod hatch_memory;
mod hatch_tab;
mod hatch_tab_ui;
mod hatch_thumbs;
mod home;
mod home_scan;
mod icon_library;
mod image_adjust_cmd;
mod image_clean_cmd;
mod image_clip_cmd;
mod image_cmd;
mod image_display_cmd;
mod image_trace_cmd;
mod image_transparency_cmd;
mod insert_cmd;
mod interact;
mod io;
mod isolate;
mod join;
mod language;
mod large_file;
mod layer_cells;
mod layer_cmd;
mod layer_column_resize;
mod layer_columns;
mod layer_menu;
mod layer_naming;
mod layer_selection;
mod layer_switch;
mod layers;
mod layers_ui;
mod layout_cmd;
mod layout_tabs;
mod layouts;
mod lcblock_doc;
mod leader_cmd;
mod lengthen;
mod library_add_cmd;
#[cfg(test)]
mod library_cmd_tests;
mod library_insert_cmd;
mod line_modes;
mod linetype_line;
mod linetype_ui;
mod linetype_vars;
mod locations;
mod mark_colours;
mod match_props;
mod measure_cmd;
mod measure_geom_cmd;
mod message_language;
mod mleader_cmd;
mod mleader_style_table;
mod modify;
mod modify_vars;
mod mtext;
mod mtext_editor;
mod nav_gizmo;
mod object_answer;
mod object_styles;
mod offset;
mod once_input;
mod option_language;
mod overkill_cmd;
mod overkill_line;
mod overkill_memory;
mod paper_colour;
mod pedit_cmd;
mod pedit_curve;
mod pedit_join;
mod pedit_memory;
mod pedit_vertex;
mod performance_settings;
mod picker;
mod plot_controls;
mod plot_job;
mod plot_line;
mod plot_line_said;
mod plot_pick;
mod plot_run;
mod plot_state;
mod plot_target;
mod plot_zoom;
mod point_cmd;
mod point_vars;
mod polygon_cmd;
mod polyline_arc;
mod polyline_cmd;
mod power_select;
mod preview_textures;
mod previews;
mod primitive_commands;
mod print_backend;
mod profile;
mod prompt_language;
mod prompt_reply;
mod properties;
mod properties_ui;
mod purge_cmd;
mod purge_delete;
mod purge_line;
mod purge_memory;
mod raster_cache;
mod raster_features;
mod raster_manage;
mod recent;
mod recovery;
mod rect_memory;
mod rect_variants;
mod rectangle;
mod reveal;
mod ribbon_def;
mod ribbon_slots;
mod scale_rotate;
mod schema_move;
mod schema_pick;
mod schema_rows;
mod schema_value_set;
mod selected_objects;
mod selection;
mod session;
mod settings;
mod settings_tracking;
mod settings_ui;
mod single_line_text_cmd;
mod snap_once;
mod snap_vars;
mod spline_cmd;
mod spline_memory;
mod state;
mod state_selection;
mod step_language;
mod stretch;
mod style_rows;
mod system_fonts;
mod sysvar_line;
mod sysvars;
mod template_state;
mod templates;
mod text;
mod text_commands;
mod text_edit_cmd;
mod text_memory;
mod text_style_draft;
mod theme_preview;
mod theme_settings;
mod trim_memory;
mod units_state;
mod units_vars;
mod updates;
mod view_freeze;
mod view_twist_cmd;
mod wblock_cmd;
mod whats_new;
mod why_language;
mod window_memory;
mod xbind_cmd;
mod xclip_cmd;
mod xline_cmd;
mod xref_apply;
mod xref_cmd;
mod xref_defaults;
mod xref_load;
mod xref_source;
mod zoom_cmd;

use eframe::egui;

/// The window and taskbar icon, drawn from the badge SVG.
fn app_icon() -> Option<egui::IconData> {
    const SIDE: u32 = 256;
    let svg = include_bytes!("../../../assets/badge_logo.svg");
    let rgba = loricad_ui::icon_set::rgba(svg, SIDE).ok()?;
    Some(egui::IconData {
        rgba,
        width: SIDE,
        height: SIDE,
    })
}

/// How many samples per pixel the window asks for, best first. Filled glyph
/// meshes have no feathered edge of their own, so 4 smooths them; but some
/// graphics setups offer no such configuration (software rendering on a recent
/// Mesa, a few virtual machines and remote desktops), and without a fallback
/// the program would not open at all. 0 draws the same picture with harder
/// edges.
const MULTISAMPLES: [u16; 2] = [4, 0];

/// Builds the application once the window and its OpenGL context exist.
fn app_creator() -> eframe::AppCreator<'static> {
    Box::new(|cc| {
        let settings = settings::Settings::load(cc.storage);
        language::apply(settings.language.as_deref());
        let defaults = std::sync::Arc::new(defaults::CommandDefaults::load(cc.storage));
        let theme = loricad_ui::Theme::with_palette(settings.palette);
        theme.apply(&cc.egui_ctx);
        cc.egui_ctx.set_zoom_factor(settings.zoom_factor());
        // The interface scale is set in Options, not by egui's own
        // Ctrl+Plus and Ctrl+Minus.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let (dock, places) = dock::load(cc.storage);
        let dock = (dock, places, detached::Detached::load(cc.storage));
        let recent = recent::RecentFiles::load(cc.storage);
        let updates = updates::Updates::new(updates::Updates::load(cc.storage));
        // Drawings named on the command line (or handed over by a file
        // association) open at start.
        let open: Vec<std::path::PathBuf> = std::env::args_os().skip(1).map(Into::into).collect();
        Ok(Box::new(app::LoriCADApp::new(
            theme, settings, defaults, dock, recent, updates, open,
        )))
    })
}

/// Whether `error` is the graphics system having no configuration like the one
/// asked for, which a plainer request may still get.
fn is_no_matching_config(error: &eframe::Error) -> bool {
    matches!(error, eframe::Error::NoGlutinConfigs(..))
}

fn main() -> eframe::Result {
    profile::seed_beta_from_release();
    crash_log::install();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(profile::name())
        .with_app_id(profile::app_id())
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([800.0, 400.0]);
    viewport = window_memory::WindowMemory::load().apply(viewport);
    if let Some(icon) = app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let mut result = Ok(());
    for samples in MULTISAMPLES {
        let options = eframe::NativeOptions {
            viewport: viewport.clone(),
            // window_memory keeps the restore size that eframe loses when maximised.
            persist_window: false,
            multisampling: samples,
            ..Default::default()
        };
        result = eframe::run_native(profile::name(), options, app_creator());
        if !result.as_ref().is_err_and(is_no_matching_config) {
            break;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::MULTISAMPLES;

    #[test]
    fn the_window_asks_for_smooth_edges_first_and_can_settle_for_none() {
        assert_eq!(MULTISAMPLES.first(), Some(&4));
        assert_eq!(
            MULTISAMPLES.last(),
            Some(&0),
            "without a plain last choice the program would not open on a graphics setup that has no multisampled configuration"
        );
    }
}
