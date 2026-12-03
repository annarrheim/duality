//! GTK4 + libadwaita user interface.

mod dnd;
mod mini_desktop;
mod new_pair_dialog;
mod pair_card;
mod pair_object;
mod thumbnail;
mod window;

use adw::prelude::*;
use gtk::{gio, glib};

use window::DualityWindow;

pub const APP_ID: &str = "io.github.annarrheim.Duality";
const APP_NAME: &str = "Duality";
const WEBSITE: &str = "https://github.com/annarrheim/duality";
const DEVELOPER: &str = "Anler Hernández Peral";

/// Builds the application and runs it. GTK never sees the process arguments,
/// because those belong to the CLI (stage 08).
pub fn run() -> glib::ExitCode {
    gio::resources_register_include!("duality.gresource")
        .expect("the GResource bundle is compiled into the binary");

    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_startup(setup_actions);
    app.connect_activate(|app| {
        let window = app
            .active_window()
            .unwrap_or_else(|| DualityWindow::new(app).upcast());
        window.present();
    });
    app.run_with_args::<&str>(&[])
}

fn setup_actions(app: &adw::Application) {
    let quit = gio::ActionEntry::builder("quit")
        .activate(|app: &adw::Application, _, _| app.quit())
        .build();
    let about = gio::ActionEntry::builder("about")
        .activate(|app: &adw::Application, _, _| show_about(app))
        .build();
    app.add_action_entries([quit, about]);

    app.set_accels_for_action("app.quit", &["<Control>q"]);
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
