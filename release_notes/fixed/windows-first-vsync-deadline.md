gpui_platform_windows: Count time spent waiting for the compositor toward the
first frame interval at startup and after a refresh rate change. This avoids
a full extra sleep when the wait fails or returns early within the interval.
