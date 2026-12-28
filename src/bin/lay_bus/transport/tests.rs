use super::open;
use crate::isolated_bus::PrivateBus;
use std::time::Duration;
use zbus::{connection::Builder, Connection};

const PROBE: &str = "org.example.LayDeadline";

async fn bus_id(connection: &Connection) -> zbus::Result<String> {
    connection
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "GetId",
            &(),
        )
        .await?
        .body()
        .deserialize()
}

struct Probe {
    address: String,
    retained: Connection,
}

#[zbus::interface(name = "org.example.LayDeadline", spawn = false)]
impl Probe {
    async fn inspect(&self, #[zbus(connection)] dispatch: &Connection) -> Vec<String> {
        let before = bus_id(dispatch).await.unwrap();
        // Reproduce synchronous desktop observation from the incoming call.
        // The socket reader and the method must make progress independently.
        let nested = async_io::block_on(futures_lite::future::or(
            async {
                let fresh = open(Builder::address(self.address.as_str())).await.unwrap();
                vec![
                    bus_id(&self.retained).await.unwrap(),
                    bus_id(&fresh).await.unwrap(),
                ]
            },
            async {
                async_io::Timer::after(Duration::from_millis(250)).await;
                Vec::new()
            },
        ));
        let after = bus_id(dispatch).await.unwrap();
        [vec![before], nested, vec![after]].concat()
    }
}

#[test]
fn synchronous_callback_receives_both_retained_and_cold_bus_replies() {
    let bus = PrivateBus::start();
    let address = bus.address.as_str();
    zbus::block_on(async {
        let retained = open(Builder::address(address)).await.unwrap();
        let probe = Probe {
            address: address.to_owned(),
            retained,
        };
        let server = Builder::address(address)
            .serve_at("/probe", probe)
            .build()
            .await
            .unwrap();
        let client = Builder::address(address)
            .method_timeout(Duration::from_secs(3))
            .build()
            .await
            .unwrap();
        let id = bus_id(&client).await.unwrap();
        assert!(!id.is_empty());
        let reply = client
            .call_method(
                server.unique_name().map(|n| n.as_str()),
                "/probe",
                Some(PROBE),
                "Inspect",
                &(),
            )
            .await
            .unwrap();
        assert_eq!(
            reply.body().deserialize::<Vec<String>>().unwrap(),
            vec![id; 4]
        );
    });
}
