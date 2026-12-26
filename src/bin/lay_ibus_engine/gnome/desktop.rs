use std::future::Future;
use std::task::Poll;
use std::time::Duration;

pub(in crate::window_interaction) fn exact_kitty_window(json: &str) -> bool {
    let Ok(window) = serde_json::from_str::<serde_json::Value>(json) else {
        return false;
    };
    window.get("appId").and_then(|value| value.as_str()) == Some("kitty.desktop")
        && window
            .get("windowId")
            .and_then(|value| value.as_str())
            .is_some_and(|value| !value.is_empty())
        && window
            .get("stableSequence")
            .and_then(|value| value.as_str())
            .is_some_and(|value| !value.is_empty())
}

async fn focused_window_info(deadline: std::time::Instant) -> Option<(String, String)> {
    let mut request = Box::pin(async {
        let connection = zbus::Connection::session().await.ok()?;
        let reply = connection
            .call_method(
                Some("org.gnome.Shell"),
                "/io/github/radislabus_star/LayDaemon",
                Some("io.github.radislabus_star.LayDaemon"),
                "FocusedWindowInfo",
                &(),
            )
            .await
            .ok()?;
        let json = reply.body().deserialize::<String>().ok()?;
        let owner = reply.header().sender()?.as_str().to_owned();
        Some((format!("{}:{owner}", connection.server_guid()), json))
    });
    let mut timeout = Box::pin(async_io::Timer::at(deadline));
    std::future::poll_fn(|cx| {
        if let Poll::Ready(result) = request.as_mut().poll(cx) {
            return Poll::Ready(result);
        }
        if timeout.as_mut().poll(cx).is_ready() {
            return Poll::Ready(None);
        }
        Poll::Pending
    })
    .await
}

pub(super) async fn focused_window_is_native_terminal(
    context: &mut super::super::ClientContextState,
) -> bool {
    let Some((peer, info)) =
        focused_window_info(std::time::Instant::now() + Duration::from_millis(150)).await
    else {
        return false;
    };
    if !exact_kitty_window(&info) {
        return false;
    }
    context.terminal_editor_host = Some(super::terminal_editor::EditorHost::kitty(
        window_identity(&peer, &info),
    ));
    true
}

pub(super) async fn editor_window_until(
    deadline: std::time::Instant,
) -> Result<Option<(super::FocusedWindow, bool)>, ()> {
    editor_observation(focused_window_info(deadline).await)
}

// Only a complete observation of another window may exclude Kitty.
// A quick D-Bus error and an empty FocusedWindowInfo reply have no vote.
fn editor_observation(
    reply: Option<(String, String)>,
) -> Result<Option<(super::FocusedWindow, bool)>, ()> {
    let (peer, info) = reply.ok_or(())?;
    let host = window_identity(&peer, &info).ok_or(())?;
    let metadata: serde_json::Value = serde_json::from_str(&info).map_err(|_| ())?;
    let app = metadata
        .get("appId")
        .and_then(|s| s.as_str())
        .filter(|s| !s.trim().is_empty());
    let class = metadata
        .get("wmClass")
        .and_then(|s| s.as_str())
        .filter(|s| !s.trim().is_empty());
    if app != Some("kitty.desktop") {
        if app.is_none() && class.is_none() || class == Some("kitty") || app == Some("kitty") {
            return Err(());
        }
        return Ok(None);
    }
    let named = super::terminal_editor::line_title(&info).ok_or(())?;
    Ok(Some((host, named)))
}

pub(super) async fn focused_window_until(
    deadline: std::time::Instant,
) -> Option<super::FocusedWindow> {
    let (peer, info) = focused_window_info(deadline).await?;
    window_identity(&peer, &info)
}

fn window_identity(peer: &str, info: &str) -> Option<super::FocusedWindow> {
    let parsed: serde_json::Value = serde_json::from_str(info).ok()?;
    let window = parsed.get("windowId")?.as_str().filter(|v| !v.is_empty())?;
    let sequence = parsed
        .get("stableSequence")?
        .as_str()
        .filter(|v| !v.is_empty())?;
    super::FocusedWindow::from_info(format!("gnome-window:{peer}:{window}:{sequence}"), info)
}

#[cfg(test)]
mod editor_tests {
    use super::*;

    #[test]
    fn editor_recipient_rejects_fast_failures_and_incomplete_senders() {
        let read =
            |v: &serde_json::Value| editor_observation(Some((":1.75".into(), v.to_string())));
        assert!(editor_observation(None).is_err());
        assert!(editor_observation(Some((":1.75".into(), "not-json".into()))).is_err());
        let hello = serde_json::json!({"pid":"91","windowId":"7","stableSequence":"9","appId":"kitty.desktop","wmClass":"kitty","title":"kitten"});
        let (host, named) = read(&hello).unwrap().unwrap();
        assert_eq!(host.pid, 91);
        assert!(named);
        for key in ["pid", "windowId", "stableSequence", "appId", "title"] {
            let mut other = hello.clone();
            other.as_object_mut().unwrap().remove(key);
            assert!(read(&other).is_err(), "{key}");
        }
        let mut ordinary = hello;
        ordinary["appId"] = "org.gnome.Terminal.desktop".into();
        assert!(read(&ordinary).is_err(), "conflicting Kitty class");
        ordinary["wmClass"] = "gnome-terminal".into();
        assert!(matches!(read(&ordinary), Ok(None)));
    }
}
