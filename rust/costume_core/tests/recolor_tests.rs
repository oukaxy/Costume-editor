use costume_core::project::{
    CostumeProject, RecolorMode, RecolorPresetKind, RecolorRule, ScreenSide,
};

#[test]
fn legacy_project_json_without_recolor_rules_deserializes_empty() {
    let raw = r#"{
        "id": "p1",
        "name": "Legacy",
        "baseModelDir": "/tmp/model"
    }"#;
    let project: CostumeProject = serde_json::from_str(raw).unwrap();
    assert!(project.recolor_rules.is_empty());
}

#[test]
fn recolor_rule_roundtrips_camel_case_and_preset_defaults_match_spec() {
    let hair = RecolorRule::preset_defaults(RecolorPresetKind::Hair);
    assert_eq!(hair.mode, RecolorMode::Shift);
    assert_eq!(hair.min_saturation, 0.05);
    assert_eq!(hair.min_lightness, 0.08);
    assert_eq!(hair.max_lightness, 0.94);

    let brows = RecolorRule::preset_defaults(RecolorPresetKind::Brows);
    assert_eq!(brows.mode, RecolorMode::Colorize);
    assert_eq!(brows.min_saturation, 0.0);
    assert_eq!(brows.max_lightness, 0.95);

    let mut eye_l = RecolorRule::preset_defaults(RecolorPresetKind::EyeLeftScreen);
    eye_l.side_filter = Some(ScreenSide::LeftScreen);
    eye_l.linked_to_rule_id = Some("hair_1".to_string());
    assert_eq!(eye_l.min_saturation, 0.14);
    assert_eq!(eye_l.max_lightness, 0.92);

    let skin = RecolorRule::preset_defaults(RecolorPresetKind::Skin);
    assert_eq!(skin.min_saturation, 0.04);
    assert_eq!(skin.min_lightness, 0.12);
    assert_eq!(skin.max_lightness, 0.97);

    let json = serde_json::to_string(&eye_l).unwrap();
    assert!(json.contains("\"presetKind\":\"EYE_LEFT_SCREEN\""));
    assert!(json.contains("\"sideFilter\":\"LEFT_SCREEN\""));
    assert!(json.contains("\"linkedToRuleId\":\"hair_1\""));
    let back: RecolorRule = serde_json::from_str(&json).unwrap();
    assert_eq!(back, eye_l);
}
