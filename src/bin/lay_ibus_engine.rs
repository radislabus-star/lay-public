use clap::Parser;

#[path = "lay_ibus_engine/args.rs"]
mod args;
#[path = "lay_ibus_engine/atomic.rs"]
mod atomic;
#[path = "lay_ibus_engine/bridge.rs"]
mod bridge;
#[path = "lay_ibus_engine/bridge_policy.rs"]
mod bridge_policy;
#[path = "lay_bus/transport.rs"]
mod bus_transport;
#[path = "lay_ibus_engine/committed_tail.rs"]
mod committed_tail;
#[path = "lay_ibus_engine/composition_commit.rs"]
mod composition_commit;
#[path = "lay_ibus_engine/composition_edit.rs"]
mod composition_edit;
#[path = "lay_ibus_engine/context_admission.rs"]
mod context_admission;
#[path = "lay_ibus_engine/display.rs"]
mod display;
#[path = "lay_ibus_engine/engine.rs"]
mod engine;
#[path = "lay_ibus_engine/factory.rs"]
mod factory;
#[path = "lay_ibus_engine/fragment_layout.rs"]
mod fragment_layout;
#[path = "lay_ibus_engine/gnome/mod.rs"]
mod gnome;
#[path = "lay_ibus_engine/hint_view.rs"]
mod hint_view;
#[path = "lay_ibus_engine/ibus_interface.rs"]
mod ibus_interface;
#[cfg(test)]
#[path = "../../tests/support/isolated_bus.rs"]
mod isolated_bus;
#[path = "lay_ibus_engine/kde/mod.rs"]
mod kde;
#[path = "lay_daemon/kde/focus_observer.rs"]
mod kde_focus;
#[path = "lay_ibus_engine/key_decode.rs"]
mod key_decode;
#[path = "lay_ibus_engine/key_trace.rs"]
mod key_trace;
#[path = "lay_ibus_engine/layout_sync.rs"]
mod layout_sync;
#[path = "lay_ibus_engine/lifecycle.rs"]
mod lifecycle;
#[path = "lay_ibus_engine/managed.rs"]
mod managed;
#[path = "lay_ibus_engine/observed_ibus_engine.rs"]
mod observed_ibus_engine;
#[path = "lay_ibus_engine/output.rs"]
mod output;
#[path = "lay_ibus_engine/precognition_worker.rs"]
mod precognition_worker;
#[path = "lay_ibus_engine/preedit.rs"]
mod preedit;
#[path = "lay_ibus_engine/protocol.rs"]
mod protocol;
#[path = "lay_ibus_engine/server.rs"]
mod server;
#[path = "lay_ibus_engine/shift.rs"]
mod shift;
#[path = "lay_ibus_engine/space_autocorrect_prefetch.rs"]
mod space_autocorrect_prefetch;
#[path = "lay_ibus_engine/state.rs"]
mod state;
#[path = "lay_ibus_engine/tail_memory.rs"]
mod tail_memory;
#[cfg(test)]
#[path = "lay_ibus_engine/td120_bridge_atomic_tests.rs"]
mod td120_bridge_atomic_tests;
#[cfg(test)]
#[path = "lay_ibus_engine/td120_full_frame_tests.rs"]
mod td120_full_frame_tests;
#[cfg(test)]
#[path = "lay_ibus_engine/td120_word_lifecycle_tests.rs"]
mod td120_word_lifecycle_tests;
#[path = "lay_ibus_engine/window_interaction/mod.rs"]
mod window_interaction;

#[cfg(test)]
#[path = "lay_ibus_engine/td125_legacy_preedit_tests.rs"]
mod td125_legacy_preedit_tests;
#[cfg(test)]
#[path = "lay_ibus_engine/td125_terminal_edit_tests.rs"]
mod td125_terminal_edit_tests;
#[path = "lay_ibus_engine/text.rs"]
mod text;
#[path = "lay_ibus_engine/trace.rs"]
mod trace;
#[path = "lay_ibus_engine/transport_task.rs"]
mod transport_task;
#[path = "lay_ibus_engine/xml.rs"]
mod xml;

use args::Args;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    lay::hot_field::constrain_runtime_allocator();
    // The factory starts lexical warmup before the first engine object exists.
    // Publish compact-field authority here so that warmup cannot materialize
    // full reference dictionaries under the process default.
    lay::hot_field::set_process_policy(lay::hot_field::HotFieldPolicy::ime());
    let args = Args::parse();
    if args.xml {
        println!("{}", xml::component_xml(&xml::component_exec_path()));
        return Ok(());
    }
    lifecycle::arm_ibus_parent_death(args.ibus)?;
    zbus::block_on(server::run(&args))?;
    Ok(())
}
#[cfg(test)]
#[path = "lay_ibus_engine/space_boundary_pair_tests.rs"]
mod space_boundary_pair_tests;
