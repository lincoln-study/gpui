gpui_scheduler: Cancel the tasks still queued on a dropped `DedicatedExecutor`
instead of leaking them and leaving them pending forever.
