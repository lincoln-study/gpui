gpui: Time out `block_with_timeout` even when the future keeps waking itself,
so such a future returned from `on_app_quit` no longer keeps the app from
quitting.
