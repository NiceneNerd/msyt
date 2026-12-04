use std::collections::BTreeMap;

use indexmap::IndexMap;
use msbt::{Endianness, Msbt};
use msyt::{
    Msyt,
    model::{Content, Entry, MsbtInfo, Nli1},
};

#[test]
fn zero_sized_attribute_container_with_no_messages_is_preserved() {
    let mut original = sample(Endianness::Little);
    original.entries.clear();
    original.msbt.atr1_unknown = Some(0);
    let binary = original
        .clone()
        .try_into_msbt(Endianness::Little)
        .unwrap()
        .to_vec()
        .unwrap();
    let parsed = Msbt::from_slice(&binary).unwrap();
    assert_eq!(parsed.atr1().unwrap().entry_count(), 0);
    assert_eq!(parsed.atr1().unwrap().attribute_size(), 0);
    assert_eq!(Msyt::try_from(parsed).unwrap(), original);
}

#[test]
fn model_binary_and_yaml_roundtrip() {
    for endianness in [Endianness::Little, Endianness::Big] {
        let original = sample(endianness);
        let yaml = serde_yaml::to_string(&original).unwrap();
        let from_yaml: Msyt = serde_yaml::from_str(&yaml).unwrap();
        assert_eq!(from_yaml, original);

        let binary = from_yaml
            .try_into_msbt(endianness)
            .unwrap()
            .to_vec()
            .unwrap();
        let parsed_binary = Msbt::from_slice(&binary).unwrap();
        assert_eq!(parsed_binary.to_vec().unwrap(), binary);
        let roundtripped = Msyt::try_from(parsed_binary).unwrap();

        assert_eq!(roundtripped.msbt.group_count, 3);
        assert_eq!(roundtripped.msbt.atr1_unknown, Some(4));
        assert_eq!(roundtripped.msbt.ato1, original.msbt.ato1);
        assert_eq!(roundtripped.msbt.tsy1, original.msbt.tsy1);
        assert_eq!(roundtripped.msbt.nli1, original.msbt.nli1);
        assert_eq!(roundtripped.entries.len(), 2);
        assert_eq!(
            roundtripped.entries["Talk_01"].attributes.as_deref(),
            Some("NPC_GodVoice")
        );
        assert_eq!(
            roundtripped.entries["Talk_02"].attributes.as_deref(),
            Some("NPC_神")
        );
        assert_eq!(
            roundtripped.entries["Talk_01"].contents,
            original.entries["Talk_01"].contents
        );
        assert_eq!(
            roundtripped.entries["Talk_02"].contents,
            original.entries["Talk_02"].contents
        );
    }
}

#[test]
fn empty_attribute_container_is_preserved() {
    let mut original = sample(Endianness::Little);
    original.msbt.atr1_unknown = Some(0);
    for entry in original.entries.values_mut() {
        entry.attributes = None;
    }
    let binary = original
        .try_into_msbt(Endianness::Little)
        .unwrap()
        .to_vec()
        .unwrap();
    let parsed = Msbt::from_slice(&binary).unwrap();
    assert_eq!(parsed.atr1().unwrap().attribute_size(), 0);
    assert!(parsed.atr1().unwrap().raw_data().is_empty());
    let roundtripped = Msyt::try_from(parsed).unwrap();
    assert!(
        roundtripped
            .entries
            .values()
            .all(|entry| entry.attributes.is_none())
    );
}

fn sample(endianness: Endianness) -> Msyt {
    let mut entries = IndexMap::new();
    entries.insert(
        "Talk_01".to_string(),
        Entry {
            attributes: Some("NPC_GodVoice".to_string()),
            contents: vec![Content::Text("Hello, 世界 😀".to_string())],
        },
    );
    entries.insert(
        "Talk_02".to_string(),
        Entry {
            attributes: Some("NPC_神".to_string()),
            contents: vec![Content::Text("Second message".to_string())],
        },
    );

    let values = [0, -1, 12];
    let styles = [2, 7];
    Msyt {
        msbt: MsbtInfo {
            group_count: 3,
            atr1_unknown: Some(4),
            ato1: Some(
                values
                    .into_iter()
                    .flat_map(|value| endianness.i32_to_bytes(value))
                    .collect(),
            ),
            tsy1: Some(
                styles
                    .into_iter()
                    .flat_map(|value| endianness.u32_to_bytes(value))
                    .collect(),
            ),
            nli1: Some(Nli1 {
                id_count: 2,
                global_ids: BTreeMap::from([(10, 0), (50, 1)]),
            }),
        },
        entries,
    }
}
