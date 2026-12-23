gpui: `App::observe_new` now borrows the entity handle during delivery, saving a strong reference increment and decrement for each observer.
