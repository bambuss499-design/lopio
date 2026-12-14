mod agent;
mod commands;
mod config;
mod control_ui;
mod credentials;
mod honesty;
mod name_filter;
mod pc;
mod overlay;
mod prompt;
mod stt;
mod store;
mod voice;
mod tools;
mod xkiro;

use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_config_dir()?;
            std::fs::create_dir_all(&dir)?;
            let cfg = config::load(&dir);
            let state = store::LopioState::new(dir, cfg, app.handle());
            let loaded = state.load_action_log();
            if !loaded.is_empty() {
                *state.actions.lock().unwrap() = loaded;
            }
            app.manage(state);
            overlay::create(app)?;
            control_ui::start();

            // Esc stops everything instantly: generation, listening, speech
            // and the control UI (glow + AI cursor).
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_millis(120));
                    if crate::pc::esc_pressed() {
                        if crate::agent::is_active() {
                            let st = handle.state::<store::LopioState>();
                            st.request_stop();
                            st.deny_all_confirmations();
                            st.voice.lock().unwrap().halt();
                        }
                        {
                            let st = handle.state::<store::LopioState>();
                            let stt = st.stt.lock().unwrap();
                            if stt.active() {
                                let _ = stt.stop(None);
                            }
                        }
                        control_ui::hide_all();
                        std::thread::sleep(std::time::Duration::from_millis(400));
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_state,
            commands::save_config,
            commands::check_name,
            commands::validate_api_key,
            commands::set_api_key,
            commands::has_api_key,
            commands::get_usage,
            commands::list_models,
            commands::test_model,
            commands::get_voices,
            commands::send_message,
            commands::stop_generation,
            commands::resolve_confirmation,
            commands::get_action_log,
            commands::clear_action_log,
            commands::set_full_access,
            commands::overlay_set_visible,
            commands::overlay_set_hide_from_capture,
            commands::overlay_expand,
            commands::preview_voice,
            commands::kokoro_status,
            commands::kokoro_prepare,
            commands::mic_test_start,
            commands::mic_test_stop,
            commands::get_mic_devices,
            commands::stt_status,
            commands::stt_download,
            commands::start_listening,
            commands::stop_listening,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Lopio");
}
