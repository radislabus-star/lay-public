use super::*;

#[test]
fn parses_gdbus_string_tuple() {
    assert_eq!(parse_gdbus_string("('us',)"), Some("us".to_string()));
}

#[test]
fn parses_current_layout_from_list_layouts_reply() {
    assert_eq!(
        parse_current_layout_from_list("('0:xkb:us,1:xkb:ru*',)"),
        Some("ru".to_string())
    );
}

#[test]
fn parses_gdbus_bool_tuple() {
    assert_eq!(parse_gdbus_bool("(true,)"), Some(true));
    assert_eq!(parse_gdbus_bool("(false,)"), Some(false));
    assert_eq!(parse_gdbus_bool("true"), None);
}

#[test]
fn old_extension_only_when_alt_shift_method_is_missing() {
    let call = zbus::Message::method_call(DBUS_PATH, "AltShiftContext")
        .build(&())
        .unwrap();
    let result = |name: &'static str| {
        let reply = zbus::Message::error(&call.header(), name)
            .build(&"absent")
            .unwrap();
        alt_shift_context_reply(Err(reply.into()))
    };
    assert_eq!(
        result("org.freedesktop.DBus.Error.UnknownMethod").unwrap(),
        None
    );
    assert!(result("org.freedesktop.DBus.Error.Timeout").is_err());
    assert!(result("org.freedesktop.DBus.Error.UnknownObject").is_err());
    let reply = zbus::Message::method_return(&call.header())
        .build(&("ru", true))
        .unwrap();
    assert_eq!(
        alt_shift_context_reply(Ok(reply)).unwrap(),
        Some(("ru".into(), true))
    );
}
