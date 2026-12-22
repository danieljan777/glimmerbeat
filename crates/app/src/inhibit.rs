//! Keeps the screen on in full screen, where the desktop allows it.

use std::sync::mpsc::{Sender, channel};

pub struct Inhibitor {
    requests: Sender<bool>,
}

impl Default for Inhibitor {
    fn default() -> Self {
        let (requests, incoming) = channel::<bool>();
        // D-Bus calls can block, so they never run on the drawing thread.
        std::thread::spawn(move || {
            let mut held: Option<(zbus::blocking::Connection, u32)> = None;
            for active in incoming {
                let result = match (active, held.take()) {
                    (true, None) => inhibit().map(|h| held = Some(h)),
                    (false, Some((connection, cookie))) => call(&connection, "UnInhibit", &(cookie,)).map(drop),
                    (_, unchanged) => {
                        held = unchanged;
                        Ok(())
                    }
                };
                if let Err(error) = result {
                    eprintln!("Glimmerbeat: cannot control screen blanking: {error}");
                }
            }
        });
        Self { requests }
    }
}

fn call<B>(connection: &zbus::blocking::Connection, method: &str, body: &B) -> zbus::Result<zbus::Message>
where
    B: serde::ser::Serialize + zbus::zvariant::DynamicType,
{
    connection.call_method(
        Some("org.freedesktop.ScreenSaver"),
        "/org/freedesktop/ScreenSaver",
        Some("org.freedesktop.ScreenSaver"),
        method,
        body,
    )
}

fn inhibit() -> zbus::Result<(zbus::blocking::Connection, u32)> {
    let connection = zbus::blocking::Connection::session()?;
    let cookie = call(&connection, "Inhibit", &("Glimmerbeat", "Showing effects"))?.body().deserialize()?;
    Ok((connection, cookie))
}

impl Inhibitor {
    pub fn set(&mut self, active: bool) {
        // The worker only ends together with this sender.
        let _ = self.requests.send(active);
    }
}
