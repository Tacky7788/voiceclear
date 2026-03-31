mod audio;
mod commands;
mod dsp;
mod preset;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(commands::AudioPipelineState::default())
        .invoke_handler(tauri::generate_handler![
            commands::list_input_devices,
            commands::list_output_devices,
            commands::start_processing,
            commands::stop_processing,
            commands::set_preset,
            commands::set_intensity,
            commands::set_ai_mode,
            commands::set_df3_params,
            commands::set_bypass,
            commands::set_output_gain,
            commands::set_comfort_noise,
            commands::set_enhance,
            commands::set_monitor,
            commands::calibrate_voice,
            commands::get_stats,
        ])
        .run(tauri::generate_context!())
        .expect("error while running VoiceClear");
}
