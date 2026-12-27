use banana_api::GameCompat;
use banana_game_h2overdrive::GAME;
use banana_input::controls::Bindings;

#[test]
fn desktop_bindings_include_driving_and_save_pin() {
    banana_input::controls::install(vec![GAME.control_layout().unwrap()]);
    banana_settings::install(GAME.settings_profile().into_iter().collect());
    let bindings = Bindings::default();
    bindings.validate().unwrap();
    let keys = bindings.env_value("h2overdrive").unwrap();
    for binding in [
        "1:203", "2:205", "3:200", "4:208", "5:28", "5:57", "6:47", "10:11", "11:2", "19:10",
    ] {
        assert!(
            keys.split(',').any(|value| value == binding),
            "missing {binding}: {keys}"
        );
    }
    assert_eq!(bindings.pad_env_value_p2("h2overdrive").unwrap(), "");
}

#[test]
fn executable_transform_rejects_unrecognized_content() {
    assert!(banana_game_h2overdrive::prepare::transform(vec![0; 4096], (1360, 768)).is_err());
}
