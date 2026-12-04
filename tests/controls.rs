use msbt::{Encoding, Endianness, Header};
use msyt::{botw::parse_controls, model::Content};

#[test]
fn plain_text_has_one_nul_code_unit() {
    let utf8 = Header::new(Endianness::Little, Encoding::Utf8);
    assert_eq!(
        Content::write_all(&utf8, &[Content::Text("hello".into())]).unwrap(),
        b"hello\0"
    );

    let utf16 = Header::new(Endianness::Little, Encoding::Utf16);
    assert_eq!(
        Content::write_all(&utf16, &[Content::Text("hello".into())]).unwrap(),
        b"h\0e\0l\0l\0o\0\0\0"
    );
}

#[test]
fn every_control_group_roundtrips() {
    for endianness in [Endianness::Little, Endianness::Big] {
        let header = Header::new(endianness, Encoding::Utf16);
        let cases = [
            (0, 4, vec![]),
            (1, 0, delay(&header)),
            (2, 3, vec![]),
            (3, 1, u16s(&header, &[2, 0xCD])),
            (4, 1, u16s(&header, &[2, 0xCD])),
            (5, 0, vec![]),
            (201, 1, vec![]),
        ];
        for (group, kind, parameters) in cases {
            let mut raw = Vec::new();
            push_u16(&mut raw, &header, 0x0E);
            push_u16(&mut raw, &header, group);
            push_u16(&mut raw, &header, kind);
            push_u16(&mut raw, &header, parameters.len() as u16);
            raw.extend_from_slice(&parameters);

            let controls = parse_controls(&header, &raw).unwrap();
            let mut expected = raw.clone();
            expected.extend_from_slice(&[0, 0]);
            assert_eq!(
                Content::write_all(&header, &controls).unwrap(),
                expected,
                "group {group} type {kind}"
            );
        }
    }
}

fn u16s(header: &Header, values: &[u16]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for &value in values {
        push_u16(&mut bytes, header, value);
    }
    bytes
}

fn delay(header: &Header) -> Vec<u8> {
    header.endianness().u32_to_bytes(30).to_vec()
}

fn push_u16(bytes: &mut Vec<u8>, header: &Header, value: u16) {
    bytes.extend_from_slice(&header.endianness().u16_to_bytes(value));
}
