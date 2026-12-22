//! One copy of the app at a time. The copy with the window owns the app's name on the
//! session bus; starting the app again asks that copy to show its window and ends.
//! Two copies would both show every notification.
//!
//! Test builds (ui-testing) do neither: a test app must never hand over to the
//! owner's running app, nor keep the owner's app from starting.

use slint::ComponentHandle;

use crate::gui::{APP_ID, AppWindow};

const PATH: &str = "/io/github/vsisl/gcal_client";
const INTERFACE: &str = "io.github.vsisl.gcal_client.Activation";

/// Asks a copy of the app that runs already to show its window. True if there is one.
pub fn activate_running() -> bool {
    if cfg!(feature = "ui-testing") {
        return false;
    }
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return false;
    };
    runtime.block_on(async {
        let Ok(bus) = zbus::Connection::session().await else {
            return false;
        };
        // Without an owner of the name the bus answers at once with an error.
        bus.call_method(Some(APP_ID), PATH, Some(INTERFACE), "Activate", &())
            .await
            .is_ok()
    })
}

/// Whether a copy of the app runs already, without disturbing it.
pub fn is_running() -> bool {
    if cfg!(feature = "ui-testing") {
        return false;
    }
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return false;
    };
    runtime.block_on(async {
        let Ok(bus) = zbus::Connection::session().await else {
            return false;
        };
        let Ok(dbus) = zbus::fdo::DBusProxy::new(&bus).await else {
            return false;
        };
        match APP_ID.try_into() {
            Ok(name) => dbus.name_has_owner(name).await.unwrap_or(false),
            Err(_) => false,
        }
    })
}

struct Activation {
    ui: slint::Weak<AppWindow>,
}

#[zbus::interface(name = "io.github.vsisl.gcal_client.Activation")]
impl Activation {
    /// Shows the window (it may be closed, with the app running in the tray).
    fn activate(&self) {
        let _ = self.ui.upgrade_in_event_loop(|ui| {
            let _ = ui.show();
        });
    }
}

/// Takes the app's name on the session bus and answers `Activate` while the app runs.
/// Runs on the worker's runtime. `claimed` is told whether this copy got the name:
/// it is asked for without letting anyone take it over and without waiting in a
/// queue, so of two copies started at once only one gets it. Without a session bus
/// there is nobody to ask, and the copy runs.
pub async fn serve(ui: slint::Weak<AppWindow>, claimed: std::sync::mpsc::Sender<bool>) {
    use zbus::fdo::{RequestNameFlags, RequestNameReply};
    if cfg!(feature = "ui-testing") {
        let _ = claimed.send(true);
        return;
    }
    let connection = match zbus::connection::Builder::session()
        .serve_at(PATH, Activation { ui })
        .build()
        .await
    {
        Ok(connection) => connection,
        Err(error) => {
            eprintln!("Another start of the app cannot find this one: {error}");
            let _ = claimed.send(true);
            return;
        }
    };
    let reply = connection
        .request_name_with_flags(APP_ID, RequestNameFlags::DO_NOT_QUEUE)
        .await;
    let ours = match reply {
        Ok(RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner) => true,
        Ok(_) | Err(zbus::Error::NameTaken) => false,
        Err(error) => {
            eprintln!("Another start of the app cannot find this one: {error}");
            true
        }
    };
    let _ = claimed.send(ours);
    if ours {
        // The connection answers as long as it exists.
        std::future::pending::<()>().await;
        drop(connection);
    }
}
