//! GTK4 + libadwaita user interface.

mod crop_area;
mod crop_dialog;
mod crop_support;
mod dnd;
mod mini_desktop;
mod new_pair_dialog;
mod pair_card;
mod pair_object;
mod paths;
mod thumbnail;
mod window;

use adw::prelude::*;
use gtk::{gio, glib};

use window::DualityWindow;

pub const APP_ID: &str = "io.github.annarrheim.Duality";
const APP_NAME: &str = "Duality";
const WEBSITE: &str = "https://github.com/annarrheim/duality";
const DEVELOPER: &str = "Anler Hernández Peral";

/// Builds the application and runs it with the real process arguments. Files
/// given on the command line or by the desktop arrive through `open`.
pub fn run() -> glib::ExitCode {
    gio::resources_register_include!("duality.gresource")
        .expect("the GResource bundle is compiled into the binary");

    let app = adw::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();
    app.connect_startup(setup_actions);
    app.connect_activate(|app| {
        let window = app
            .active_window()
            .unwrap_or_else(|| DualityWindow::new(app).upcast());
        window.present();
    });
    app.connect_open(|app, files, _| {
        let window = app
            .active_window()
            .and_downcast::<DualityWindow>()
            .unwrap_or_else(|| DualityWindow::new(app));
        window.present();
        window.open_files(files);
    });
    app.run()
}

fn setup_actions(app: &adw::Application) {
    let quit = gio::ActionEntry::builder("quit")
        .activate(|app: &adw::Application, _, _| {
            // close() emits close-request so pending deletes and window state are saved.
            for window in app.windows() {
                window.close();
            }
            app.quit();
        })
        .build();
    let about = gio::ActionEntry::builder("about")
        .activate(|app: &adw::Application, _, _| show_about(app))
        .build();
    app.add_action_entries([quit, about]);

    app.set_accels_for_action("app.quit", &["<Control>q"]);
    app.set_accels_for_action("win.new-pair", &["<Control>n"]);
    app.set_accels_for_action("win.search", &["<Control>f"]);
    app.set_accels_for_action("window.close", &["<Control>w"]);
}

fn show_about(app: &adw::Application) {
    let dialog = adw::AboutDialog::builder()
        .application_name(APP_NAME)
        .application_icon(APP_ID)
        .version(duality::version())
        .developer_name(DEVELOPER)
        .developers([DEVELOPER])
        .license_type(gtk::License::Gpl30)
        .website(WEBSITE)
        .issue_url(format!("{WEBSITE}/issues"))
        .build();
    dialog.present(app.active_window().as_ref());
}
