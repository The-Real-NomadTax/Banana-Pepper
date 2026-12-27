//! H2Overdrive's Windows cabinet build.
pub mod controls;
mod plan;
pub mod prepare;
pub mod settings;
use banana_api::{BackendKind, Controls, GameCompat, KnownBuild, Status, SupportLevel};
pub struct H2Overdrive;
pub static GAME: H2Overdrive = H2Overdrive;
impl GameCompat for H2Overdrive {
    fn id(&self) -> &'static str {
        "h2overdrive"
    }
    fn config_key(&self) -> &'static str {
        "h2overdrive"
    }
    fn title(&self) -> &'static str {
        "H2Overdrive"
    }
    fn controls(&self) -> Controls {
        Controls::Driving
    }
    fn default_executable(&self) -> &'static str {
        "H2Overdrive/sdaemon.exe"
    }
    fn source_roots(&self) -> &'static [&'static str] {
        &["H2Overdrive", "windows based/H2Overdrive", ""]
    }
    fn known_builds(&self) -> &'static [KnownBuild] {
        &[KnownBuild {
            name: "April 2010 cabinet build",
            sha256: prepare::SHA256,
        }]
    }
    fn status(&self) -> Status {
        Status {
            level: SupportLevel::Experimental,
            label: "Linux/Wine racing verified; other hosts unverified",
        }
    }
    fn backends(&self) -> &'static [BackendKind] {
        &[BackendKind::Wine]
    }
    fn control_layout(&self) -> Option<&'static banana_api::ControlLayout> {
        Some(&controls::CONTROLS)
    }
    fn settings_profile(&self) -> Option<&'static banana_api::SettingsProfile> {
        Some(&settings::SETTINGS)
    }
    fn plan(
        &self,
        b: &banana_api::IdentifiedBuild,
        c: &banana_api::PlanContext,
        a: &banana_api::ActionRequest,
    ) -> Result<banana_api::LaunchPlan, String> {
        plan::make(b, c, a)
    }
}
