gpui: Report the task polls that blocked a thread the longest in `take_all_stats`.
Short polls of tasks spawned long ago could keep longer ones out of the list.
