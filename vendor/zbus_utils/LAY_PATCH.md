# IBus daemon identity on its private bus

This is [zbus_utils 6.2.1](https://static.crates.io/crates/zbus_utils/zbus_utils-6.2.1.crate) under the MIT license. The registry archive SHA-256 is `a7e8e49bed430910cae6500b5908ba2ed2cecdcf7a1a545a28cf0b7b31bc7434`.
The normalized manifest, license, source, README and changelog are retained.

The optional Cargo feature `ibus-bus-daemon` permits exactly the reserved name `org.freedesktop.IBus` when validating a unique name. Stock IBus uses it for the Sender header on daemon signals. General bus names keep their upstream well-known or unique classification. Decoding the header is separate from checking the authenticated peer and its role. See the wire and admission tests in Lay. No threads, transports, cache or signal handlers are added.

The original compatibility check was in the standalone zbus_names crate. With zbus 6, the wire parser and the Rust name type use zbus_utils.
