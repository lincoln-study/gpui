use crate::{Bounds, DisplayId, Pixels, PlatformDisplay, Point, px};
use anyhow::{Ok, Result};
use std::time::Duration;

#[derive(Debug, Clone)]
pub(crate) struct TestDisplay {
    id: DisplayId,
    uuid: uuid::Uuid,
    bounds: Bounds<Pixels>,
    /// The area not covered by a taskbar or dock, where it differs from `bounds`.
    pub(crate) visible_bounds: Option<Bounds<Pixels>>,
    pub(crate) refresh_interval: Option<Duration>,
}

impl TestDisplay {
    pub(super) fn new() -> Self {
        Self::with_id(DisplayId(1))
    }

    pub(super) fn with_id(id: DisplayId) -> Self {
        TestDisplay {
            id,
            // Derive a stable UUID from `id` so removing and re-adding the same
            // simulated display preserves its identity across tests.
            uuid: uuid::Uuid::from_u64_pair(0x6770_7569_6469_7370, id.0),
            bounds: Bounds::from_corners(Point::default(), Point::new(px(1920.), px(1080.))),
            visible_bounds: None,
            refresh_interval: Some(Duration::from_secs(1) / 60),
        }
    }
}

impl PlatformDisplay for TestDisplay {
    fn id(&self) -> crate::DisplayId {
        self.id
    }

    fn uuid(&self) -> Result<uuid::Uuid> {
        Ok(self.uuid)
    }

    fn bounds(&self) -> crate::Bounds<crate::Pixels> {
        self.bounds
    }

    fn visible_bounds(&self) -> crate::Bounds<crate::Pixels> {
        self.visible_bounds.unwrap_or(self.bounds)
    }

    fn refresh_interval(&self) -> Option<Duration> {
        self.refresh_interval
    }
}
