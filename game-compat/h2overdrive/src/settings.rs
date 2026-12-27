use banana_settings::{Profile, Renderer, WindowsAudio};
pub static SETTINGS: Profile = Profile {
    id: "h2overdrive",
    title: "H2Overdrive",
    default_resolution: (1360, 768),
    default_renderer: Renderer::Gpu,
    resolution_note: "Desktop window size.",
    crosshair: None,
    max_players: 1,
    input_methods: banana_settings::RACING_INPUTS,
    backends: &[],
    windows_audio: WindowsAudio::Always,
};
