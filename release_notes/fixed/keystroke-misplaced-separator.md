gpui: Return an error for keystrokes that end in a stray `-`. `ctrl-` used to
load as a binding without a key, and `ctrl-a-` as a binding for Ctrl-Minus.
