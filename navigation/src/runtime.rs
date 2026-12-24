use crate::{BrowserEngine, Destination};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Capability {
    NativeChild,
    MainFrameLocation,
    RendererFailure,
    PrivateContext,
    Suspend,
    DownloadControl,
    RequestFilter,
    DeveloperTools,
    PermissionControl,
    CookieManagement,
    ScriptExecution,
}

pub trait Runtime {
    type Surface;
    fn capabilities(&self) -> &'static [Capability];
    fn run(self, parent: Self::Surface, initial: Destination) -> i32;
}

pub trait BrowserSurface: BrowserEngine {
    fn resize(&self, bounds: [i32; 4]);
    fn can_close(&self) -> bool;
}
