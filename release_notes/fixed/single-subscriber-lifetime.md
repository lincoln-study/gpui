gpui: Closing a window now releases its observer callbacks and their captures
even when a subscription handle outlives the window or another observer holds it.
