use banana_api::*;
pub fn make(b: &IdentifiedBuild, c: &PlanContext, a: &ActionRequest) -> Result<LaunchPlan, String> {
    let mut p = LaunchPlan::new(&crate::GAME, b, a)?;
    p.env.insert(
        "WINEDLLOVERRIDES".into(),
        "cbw32=n;mscoree,mshtml=;d3dx9_37=n,b;ewfapi=n,b".into(),
    );
    p.generated.insert(
        b.executable.clone(),
        crate::prepare::transform(b.bytes.to_vec(), c.settings.resolution)?.into(),
    );
    p.adapters.push(Adapter {
        artifact: "arcade_h2overdrive".into(),
        destination: "cbw32.dll".into(),
        preload: false,
    });
    p.env.insert(
        "ARCADE_H2OVERDRIVE_KEYS".into(),
        c.controls.env_value("h2overdrive")?,
    );
    p.guest_root = "C:/H2Overdrive".into();
    p.guest_mounts.push(GuestMount {
        source: "".into(),
        target: "D:".into(),
        readonly: false,
    });
    p.env
        .insert("WINEDEBUG".into(), "-all,err+all,warn+seh".into());
    if a.id == "probe" {
        p.env.insert("LIBGL_ALWAYS_SOFTWARE".into(), "1".into());
        p.timeout_ms = Some(300000);
    }
    Ok(p)
}
