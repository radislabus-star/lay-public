//! Test-only session bus. No inherited desktop address or activation.
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub(crate) struct PrivateBus {
    process: std::process::Child,
    pub(crate) address: String,
    runtime: PrivateRuntime,
}

impl PrivateBus {
    pub(crate) fn start() -> Self {
        let runtime = PrivateRuntime::new();
        let address = format!("unix:path={}", runtime.0.join("bus").display());
        let output = std::fs::File::create(runtime.0.join("bus.log")).unwrap();
        // A system session policy queries the read-only AppArmor filesystem
        // inside the source test sandbox. Use the existing isolated test bus
        // configuration with an explicit socket inside this test's 0700 dir.
        let process = std::process::Command::new("dbus-daemon")
            .args([
                concat!(
                    "--config-file=",
                    env!("CARGO_MANIFEST_DIR"),
                    "/scripts/proof/ime-client/dbus.conf"
                ),
                "--nofork",
                "--print-address=1",
                "--address",
                &address,
            ])
            .stdout(output)
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let mut bus = Self {
            process,
            address,
            runtime,
        };
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            assert!(
                bus.process.try_wait().unwrap().is_none(),
                "private bus exited"
            );
            let ready = std::fs::read_to_string(bus.runtime.0.join("bus.log")).unwrap();
            if ready.ends_with('\n') {
                let (bound, guid) = ready
                    .strip_suffix('\n')
                    .unwrap()
                    .split_once(",guid=")
                    .unwrap();
                assert_eq!(bound, bus.address, "unexpected private D-Bus endpoint");
                assert!(guid.len() == 32 && guid.bytes().all(|b| b.is_ascii_hexdigit()));
                return bus;
            }
            assert!(Instant::now() < deadline, "private bus startup deadline");
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.process.kill();
        self.process.wait().unwrap();
        for name in ["bus", "bus.log"] {
            let _ = std::fs::remove_file(self.runtime.0.join(name));
        }
    }
}

pub(crate) struct PrivateRuntime(pub(crate) PathBuf);
impl PrivateRuntime {
    pub(crate) fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("lay-bus-{}", zbus::Guid::generate()));
        std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for PrivateRuntime {
    fn drop(&mut self) {
        std::fs::remove_dir(&self.0).unwrap();
    }
}
