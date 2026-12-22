gpui: Redraw the views waiting for an image when `RetainAllImageCache::remove`
or `clear` drops it while it is still loading, instead of leaving them without
it until something else redraws them.
