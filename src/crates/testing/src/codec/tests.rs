//! Values written as JSON and read back.

use super::{decode, encode};
use spec_lang_engine::Interp;
use spec_lang_ir::load_sources;
use spec_lang_types::Checked;
use spec_lang_wire::Json;

const PROGRAM: &str = r#"
type Sale(price: Money[USD], at: Time);

const values = (
  (true, 7, -7, "a\"b"),
  (90s, 1.50, 19.90USD, 0.1[m], 9.81[m/s^2]),
  (200u8, -5i64, b"", b"a\x00\xff", Token("t\"1")),
  ([b"b", b"a"], Set(1u16, 2u16), Map(b"k" -> 1)),
  (Sale(price: 0.99USD, at: 1ms), 1..=5),
);
"#;

#[test]
fn a_value_reads_back_as_itself() {
    let loaded = load_sources(vec![("m".into(), "m.slg".into(), PROGRAM.into())]);
    let program = Checked::typed(loaded.unwrap_or_else(|f| panic!("{}", f.render()))).unwrap();
    let prog = &program.prog;
    let values = prog.consts.iter().find(|c| c.info.name == "values").unwrap();
    let value = Interp::new(&program).unwrap().eval_closed(&values.value).unwrap();
    let json = encode(prog, &value).unwrap();
    assert!(json.to_string().contains(r#"{"bytes":"6100ff"}"#), "{json}");
    assert_eq!(decode(prog, &json), Some(value));
}

#[test]
fn what_is_no_bytes_is_refused() {
    let prog = &load_sources(vec![("m".into(), "m.slg".into(), "const one = 1;".into())]).unwrap();
    let read = |text: &str| decode(prog, &Json::parse(text).unwrap());
    assert!(read(r#"{"bytes": ""}"#).is_some());
    for wrong in [r#"{"bytes": "6"}"#, r#"{"bytes": "6G"}"#, r#"{"bytes": "FF"}"#, r#"{"bytes": 6}"#] {
        assert_eq!(read(wrong), None, "{wrong}");
    }
}
