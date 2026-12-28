//! Stock IBus is a bus daemon: its lifecycle signals use its reserved service
//! name as Sender, while engine method callbacks use org.freedesktop.DBus.
use zbus::{
    message::Type,
    names::{BusName, UniqueName},
    Error, Message,
};

#[test]
fn stock_ibus_lifecycle_wire_header_keeps_sender_and_payload() {
    for profile in ["lay-ime-us", "lay-ime-ru", "xkb:us::eng"] {
        let message = Message::signal(
            "/org/freedesktop/IBus",
            "org.freedesktop.IBus",
            "GlobalEngineChanged",
        )
        .sender("org.freedesktop.DBus")
        .build(&profile)
        .unwrap();
        let mut wire = message.data().to_vec();
        // The two reserved sender names have the same wire length. Keep the
        // frame, offsets and original sender exactly as captured on IBus 1.5.26.
        let needle = b"org.freedesktop.DBus";
        let offsets: Vec<_> = wire
            .windows(needle.len())
            .enumerate()
            .filter_map(|(i, bytes)| (bytes == needle).then_some(i))
            .collect();
        assert_eq!(offsets.len(), 1);
        let sender = offsets[0]..offsets[0] + needle.len();
        // Exercise the receive parser independently of the builder. Other
        // valid service names of identical length must still fail as Sender.
        for wrong in [b"org.freedesktop.ibus", b"org.freedesktop.Fake"] {
            wire[sender.clone()].copy_from_slice(wrong);
            assert!(matches!(
                Message::from_parts(wire.clone(), &mut Vec::new()),
                Err(Error::InvalidName(_))
            ));
        }
        wire[sender].copy_from_slice(b"org.freedesktop.IBus");
        let received = Message::from_parts(wire, &mut Vec::new()).unwrap();
        received.body().validate().unwrap();
        let header = received.header();
        assert_eq!(header.message_type(), Type::Signal);
        assert_eq!(header.sender().unwrap().as_str(), "org.freedesktop.IBus");
        assert_eq!(header.path().unwrap().as_str(), "/org/freedesktop/IBus");
        assert_eq!(header.interface().unwrap().as_str(), "org.freedesktop.IBus");
        assert_eq!(header.member().unwrap().as_str(), "GlobalEngineChanged");
        assert_eq!(received.body().deserialize::<String>().unwrap(), profile);
    }
}

#[test]
fn compatibility_preserves_both_reserved_bus_identities_and_unique_clients() {
    for name in ["org.freedesktop.IBus", "org.freedesktop.DBus", ":1.23"] {
        let sender = UniqueName::try_from(name).unwrap();
        assert_eq!(sender.as_str(), name);
        assert_eq!(sender.is_bus(), name == "org.freedesktop.DBus");
    }

    // The Sender exception must not reclassify the service destination.
    // These local frames perform no I/O.
    let call = Message::method_call("/org/freedesktop/IBus", "GetUseGlobalEngine")
        .interface("org.freedesktop.IBus")
        .destination("org.freedesktop.IBus")
        .sender(":1.23")
        .build(&())
        .unwrap();
    let received = Message::from_parts(call.data().to_vec(), &mut Vec::new()).unwrap();
    assert!(matches!(
        received.header().destination(),
        Some(BusName::WellKnown(name)) if name.as_str() == "org.freedesktop.IBus"
    ));
    assert_eq!(received.header().sender().unwrap().as_str(), ":1.23");
}

#[test]
fn compatibility_does_not_admit_arbitrary_services_or_similar_names() {
    for name in [
        "org.example.Client",
        "org.freedesktop.IBus.Fake",
        "org.freedesktop.IBusx",
        "org.freedesktop.ibus",
        "org.freedesktop.DBus.Fake",
        ":invalid",
        "",
    ] {
        assert!(UniqueName::try_from(name).is_err(), "accepted {name}");
        let result = Message::signal("/", "org.example.Private", "Changed")
            .sender(name)
            .build(&());
        assert!(matches!(result, Err(Error::InvalidName(_))), "built {name}");
    }
}
