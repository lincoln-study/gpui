gpui_platform_windows: Keep a folder that the user removed from the jump list
out of it when `App::set_dock_menu` runs before `App::update_jump_list`, and
return it from that update.
