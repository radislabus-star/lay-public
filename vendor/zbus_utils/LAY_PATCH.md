# IBus daemon identity on its private bus

This is [zbus_utils 6.2.0](https://static.crates.io/crates/zbus_utils/zbus_utils-6.2.0.crate) under the MIT license. The registry archive SHA-256 is `7b180774785a9d3ae6695dbf0d0baac91eb4facef62f7be0007d3e3965d86fc6`.
The normalized manifest, license, source, README and changelog are retained.

The optional Cargo feature `ibus-bus-daemon` permits exactly the reserved name `org.freedesktop.IBus` when validating a unique name. Stock IBus uses it for the Sender header on daemon signals. General bus names keep their upstream well-known or unique classification. Decoding the header is separate from checking the authenticated peer and its role. See the wire and admission tests in Lay. No threads, transports, cache or signal handlers are added.

The original compatibility check was in the standalone zbus_names crate. With zbus 6, the wire parser and the Rust name type use zbus_utils.
