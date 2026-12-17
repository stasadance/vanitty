mod cli;
mod config;
mod history;
mod host;
mod packages;
mod pty;
mod session;
mod shells;
mod ssh;
mod updater;
#[cfg(target_os = "linux")]
mod vblank;
mod window;

use tauri::webview::PageLoadEvent;
use tauri::{Manager, RunEvent, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let launch = cli::start();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(window::state_plugin())
        .manage(pty::PtyManager::default())
        .manage(session::SessionStore::load())
        .manage(updater::Updater::default())
        .manage(cli::Launches::default())
        .invoke_handler(tauri::generate_handler![
            cli::cli_install,
            cli::cli_take,
            pty::pty_spawn,
            pty::pty_write,
            pty::pty_resize,
            pty::pty_kill,
            pty::pty_cwd,
            pty::pty_default_shell,
            config::config_info,
            config::config_read,
            config::config_write,
            config::config_open,
            config::hyper_config_find,
            host::open_url,
            host::open_path,
            host::path_links,
            packages::packages_install,
            packages::packages_sources,
            packages::themes_list,
            packages::themes_local,
            updater::update_check,
            updater::update_install,
            window::window_new,
            window::window_frame,
            session::session_take,
            session::session_save,
            session::session_reopen,
            session::session_quitting,
            session::session_open_window,
            shells::shells_detect,
            ssh::ssh_link,
        ])
        .on_page_load(|webview, payload| {
            if payload.event() == PageLoadEvent::Started {
                webview
                    .state::<pty::PtyManager>()
                    .kill_window(webview.label());
            }
        })
        .on_window_event(|window, event| match event {
            WindowEvent::Focused(true) => {
                cli::Launches::focused(window.app_handle(), window.label())
            }
            WindowEvent::Destroyed => {
                window
                    .state::<pty::PtyManager>()
                    .kill_window(window.label());
                session::SessionStore::window_closed(window.app_handle(), window.label());
                cli::Launches::window_closed(window.app_handle(), window.label());
            }
            _ => {}
        })
        .setup(|app| {
            config::watch(app.handle());
            cli::listen(app.handle());
            window::create_with(app.handle(), launch)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            handle.state::<pty::PtyManager>().kill_all();
            updater::install_on_exit(handle);
        }
    });
}
