use crate::codec::{ArgRole, Args, Role};
use crate::device::DeviceHandle;
use crate::error::Result;
use crate::event::Served;
use crate::scenes::{self, Scene};

impl DeviceHandle<'_> {
    /// Play `scene`. Serves [`Role::Scene`], or [`Role::SceneBuiltin`] for a
    /// scene with no parameters. The device answers nothing on `lan`: a scene
    /// that it does not play looks like one that it plays.
    ///
    /// # Errors
    ///
    /// As for [`DeviceHandle::power`], and an error for a scene type outside
    /// the range of the `role: scene_type` argument.
    pub async fn scene(&self, scene: &Scene) -> Result<Served> {
        let code = i64::from(scene.code);
        if scene.param.is_empty() {
            let entry = self.role_entry(Role::SceneBuiltin)?;
            let args = Args::new().int(entry.arg(ArgRole::SceneCode)?, code);
            return entry.send(&args).await;
        }
        let entry = self.role_entry_by(Role::Scene, Some(scene.scene_type))?;
        let args = Args::new()
            .int(entry.arg(ArgRole::SceneCode)?, code)
            .int(entry.arg(ArgRole::SceneType)?, scene.scene_type)
            .bytes(entry.arg(ArgRole::SceneParam)?, scene.param.clone());
        entry.send(&args).await
    }

    /// Play the scene of the cached library that [`scenes::find`] matches.
    /// Sends no request to the cloud.
    ///
    /// # Errors
    ///
    /// [`crate::scenes::Error`], then as for [`DeviceHandle::scene`].
    pub async fn scene_named(&self, query: &str) -> Result<Served> {
        let call = self.resolve()?;
        let sku = call.sku();
        let library = scenes::load(sku)?;
        let scene = scenes::find(sku, &library, query)?;
        self.scene(scene).await
    }
}
