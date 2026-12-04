use indexmap::IndexMap;
use msyt::{
    Msyt,
    botw::{Control, Localisation, PauseKind},
    model::{Content, Entry, MsbtInfo},
};

#[derive(serde::Deserialize, serde::Serialize)]
struct LegacyMsyt(#[serde(with = "serde_yaml::with::singleton_map_recursive")] Msyt);

#[test]
fn ryml_matches_other_yaml_readers_and_writers() {
    let original = sample();
    let ryml =
        serde_yaml::to_string_with(&original, serde_yaml::WriteOptions::serde_yaml()).unwrap();
    assert!(ryml.contains("!text"));

    let legacy_yaml = serde_yaml_legacy::to_string(&original).unwrap();
    let maintained_yaml = yaml_serde::to_string(&original).unwrap();
    for yaml in [ryml, legacy_yaml, maintained_yaml] {
        let from_ryml: Msyt =
            serde_yaml::from_str_with(&yaml, serde_yaml::ReadOptions::serde_yaml()).unwrap();
        assert_eq!(from_ryml, original);
        let from_legacy: Msyt = serde_yaml_legacy::from_str(&yaml).unwrap();
        assert_eq!(from_legacy, original);
        let from_maintained: Msyt = yaml_serde::from_str(&yaml).unwrap();
        assert_eq!(from_maintained, original);
    }
}

#[test]
fn legacy_singleton_map_input_is_supported() {
    let legacy = LegacyMsyt(sample());
    let yaml = serde_yaml_legacy::to_string(&legacy).unwrap();
    let parsed: LegacyMsyt =
        serde_yaml::from_str_with(&yaml, serde_yaml::ReadOptions::serde_yaml()).unwrap();
    assert_eq!(parsed.0, sample());
}

fn sample() -> Msyt {
    let mut entries = IndexMap::new();
    entries.insert(
        "Talk_01".to_string(),
        Entry {
            attributes: Some("NPC_GodVoice".to_string()),
            contents: vec![
                Content::Text("Hello, 世界 😀".to_string()),
                Content::Control(Control::Pause(PauseKind::Frames(30))),
                Content::Control(Control::Localisation {
                    localisation_kind: Localisation::Plural,
                    options: vec!["one".to_string(), "many".to_string()],
                }),
                Content::Control(Control::Bin {
                    bytes: vec![0, 1, 0xFE, 0xFF],
                }),
            ],
        },
    );
    Msyt {
        msbt: MsbtInfo {
            group_count: 3,
            atr1_unknown: Some(4),
            ato1: None,
            tsy1: None,
            nli1: None,
        },
        entries,
    }
}
