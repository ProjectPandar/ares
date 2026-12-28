use ares_core::nlohmann_json::parse_stream;

#[test]
fn stream_parser_accepts_bom_trailing_nul_and_last_duplicate() {
    for input in [
        b"{\"a\":1}\n trailing text".as_slice(),
        b"{\"a\":1}\n{\"b\":2}".as_slice(),
        b"{\"a\":1}\x00\x00".as_slice(),
        b"\xef\xbb\xbf{\"a\":1}".as_slice(),
        b"{\"a\":1,\"a\":2}".as_slice(),
    ] {
        parse_stream(input).unwrap();
    }
    let duplicate = parse_stream(b"{\"a\":1,\"a\":2}").unwrap();
    assert_eq!(duplicate.get("a").and_then(|value| value.as_i64()), Some(2));
    assert!(parse_stream(b"\xef\xbb\xbf\xef\xbb\xbf{\"a\":1}").is_err());
}

#[test]
fn stream_parser_handles_deep_closed_and_open_arrays_without_recursion() {
    let mut closed = b"{\"zzz_deep\":".to_vec();
    closed.extend(std::iter::repeat_n(b'[', 100_000));
    closed.extend(std::iter::repeat_n(b']', 100_000));
    closed.push(b'}');
    parse_stream(&closed).unwrap();

    let open = vec![b'['; 100_000];
    let error = parse_stream(&open).unwrap_err();
    assert!(error.to_string().contains("parse_error.101"), "{error}");
}

#[test]
fn stream_parser_keeps_multi_member_containers() {
    let value = parse_stream(b"{\"a\":[1,2,{\"b\":3}],\"c\":{\"d\":4,\"e\":5}}").unwrap();
    let array = value.get("a").and_then(|value| value.as_array()).unwrap();
    assert_eq!(array.len(), 3);
    assert_eq!(array[1].as_i64(), Some(2));
    assert_eq!(array[2].get("b").and_then(|value| value.as_i64()), Some(3));
    let object = value.get("c").and_then(|value| value.as_object()).unwrap();
    assert_eq!(object.get("d").and_then(|value| value.as_i64()), Some(4));
    assert_eq!(object.get("e").and_then(|value| value.as_i64()), Some(5));
}
