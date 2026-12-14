//! Platform shells.

use std::time::Duration;

#[cfg(target_os = "linux")]
mod gtk;
#[cfg(target_os = "linux")]
pub(crate) use gtk::run;

#[cfg(not(target_os = "linux"))]
mod winit;
#[cfg(not(target_os = "linux"))]
pub(crate) use winit::run;

/// Polls the renderer and reports the first non-empty frame through the IPC
/// channel. Initialization scripts run before the page, so the probe retries
/// until `window.taracea` exists.
pub(crate) fn smoke_probe(deadline: Duration) -> String {
    let budget = deadline.as_millis().max(1);
    format!(
        "(function () {{
  var until = Date.now() + {budget};
  function poll() {{
    var frame = window.taracea && window.taracea.frame;
    var nodes = frame && frame.nodes;
    if (nodes && nodes.length > 0) {{
      if (window.ipc) window.ipc.postMessage('taracea-ready:' + nodes.length);
      return;
    }}
    if (Date.now() > until) {{
      if (window.ipc) window.ipc.postMessage('taracea-timeout');
      return;
    }}
    setTimeout(poll, 50);
  }}
  setTimeout(poll, 0);
}})();"
    )
}
