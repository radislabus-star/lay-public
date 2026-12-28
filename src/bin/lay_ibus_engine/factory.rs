use std::sync::{Arc, OnceLock};
use std::time::Instant;

use lay::config::LayConfig;
use zbus::fdo;
use zbus::ObjectPath;
use zbus::{interface, Connection};

use super::context_admission::{ContextAdmissionAdapter, EnginePath, EngineProfile};
use super::engine::LayIbusEngine;
use super::protocol::{Shared, IBUS_FACTORY_PATH};

pub(crate) struct LayIbusFactory {
    shared: Shared,
    // Not initialized until startup completes. An explicit None preserves
    // the existing fail-closed mode when the observer is unavailable.
    admission: OnceLock<Option<ContextAdmissionAdapter>>,
    managed_input: bool,
}

impl LayIbusFactory {
    /// Start the method receiver before any signal registration can block it.
    /// The public name is still acquired only after enable().
    pub(crate) async fn listen(
        builder: zbus::connection::Builder<'_>,
        shared: Shared,
        managed_input: bool,
    ) -> zbus::Result<Connection> {
        builder
            .serve_at(
                IBUS_FACTORY_PATH,
                Self {
                    shared,
                    admission: OnceLock::new(),
                    managed_input,
                },
            )
            .build()
            .await
    }

    pub(crate) async fn enable(
        bus: &Connection,
        admission: Option<ContextAdmissionAdapter>,
    ) -> zbus::Result<()> {
        let interface = bus
            .object_server()
            .interface::<_, Self>(IBUS_FACTORY_PATH)
            .await?;
        let factory = interface.get().await;
        factory
            .admission
            .set(admission)
            .map_err(|_| zbus::Error::Failure("factory already enabled".to_owned()))
    }
}

#[interface(name = "org.freedesktop.IBus.Factory")]
impl LayIbusFactory {
    #[zbus(name = "CreateEngine")]
    async fn create_engine(
        &mut self,
        #[zbus(connection)] bus: &Connection,
        #[zbus(header)] header: zbus::message::Header<'_>,
        name: String,
    ) -> fdo::Result<ObjectPath<'_>> {
        let admission = self
            .admission
            .get()
            .ok_or_else(|| fdo::Error::Failed("factory not ready".to_owned()))?;
        let callback = match (admission.as_ref(), EngineProfile::new(name.clone())) {
            (Some(admission), Some(profile)) => admission
                .begin_factory_callback(&header, Instant::now(), profile)
                .await
                .ok(),
            _ => None,
        };
        let id = {
            let mut state = self.shared.lock().expect("lay ime state poisoned");
            let id = state.next_engine_id;
            state.next_engine_id = state.next_engine_id.saturating_add(1);
            id
        };
        let path = format!(
            "/io/github/radislabus_star/LayIme/engine/{}/{}",
            safe_engine_name(&name),
            id
        );
        if let Some(callback) = callback.as_ref() {
            let target = EnginePath::new(path.clone())
                .ok_or_else(|| fdo::Error::Failed("invalid engine path".to_string()))?;
            if !admission
                .as_ref()
                .is_some_and(|admission| admission.bind_factory_target(callback, target))
            {
                return Err(fdo::Error::Failed(
                    "context admission rejected factory target".to_string(),
                ));
            }
        }
        bus.object_server()
            .at(
                path.as_str(),
                LayIbusEngine::new_from_component(
                    path.clone(),
                    Arc::clone(&self.shared),
                    admission.clone(),
                    &name,
                    self.managed_input,
                    LayConfig::load(),
                ),
            )
            .await
            .map_err(|e| fdo::Error::Failed(e.to_string()))?;
        ObjectPath::try_from(path).map_err(|e| fdo::Error::Failed(e.to_string()))
    }
}

fn safe_engine_name(name: &str) -> String {
    name.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect()
}
