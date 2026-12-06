use tauri::{
  plugin::{Builder, TauriPlugin},
  Manager, Runtime,
};

pub use models::*;

#[cfg(desktop)]
mod desktop;
#[cfg(mobile)]
mod mobile;

mod commands;
mod error;
mod models;

pub use error::{Error, Result};

#[cfg(desktop)]
use desktop::Cherryim;
#[cfg(mobile)]
use mobile::Cherryim;

/// Extensions to [`tauri::App`], [`tauri::AppHandle`] and [`tauri::Window`] to access the cherryim APIs.
pub trait CherryimExt<R: Runtime> {
  fn cherryim(&self) -> &Cherryim<R>;
}

impl<R: Runtime, T: Manager<R>> crate::CherryimExt<R> for T {
  fn cherryim(&self) -> &Cherryim<R> {
    self.state::<Cherryim<R>>().inner()
  }
}

/// Initializes the plugin.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
  Builder::new("cherryim")
    .invoke_handler(tauri::generate_handler![commands::ping])
    .setup(|app, api| {
      #[cfg(mobile)]
      let cherryim = mobile::init(app, api)?;
      #[cfg(desktop)]
      let cherryim = desktop::init(app, api)?;
      app.manage(cherryim);
      Ok(())
    })
    .build()
}
