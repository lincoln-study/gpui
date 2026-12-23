use crate::asset_cache::CachedLoad;
use crate::{
    AnyEntity, App, AppContext, Asset, AssetLogger, ElementId, Entity, ImageAssetLoader,
    ImageCacheError, RenderImage, Resource, Window, hash,
};
use gpui_util::collections::FxHashMap;
use std::{fmt, sync::Arc};

/// A dynamically typed image cache, which can be used to store any image cache
#[derive(Clone)]
pub struct AnyImageCache {
    image_cache: AnyEntity,
    load_fn: fn(
        image_cache: &AnyEntity,
        resource: &Resource,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Result<Arc<RenderImage>, ImageCacheError>>,
}

impl<I: ImageCache> From<Entity<I>> for AnyImageCache {
    fn from(image_cache: Entity<I>) -> Self {
        Self {
            image_cache: image_cache.into_any(),
            load_fn: any_image_cache::load::<I>,
        }
    }
}

impl AnyImageCache {
    pub(crate) fn entity_id(&self) -> crate::EntityId {
        self.image_cache.entity_id()
    }

    /// Load an image given a resource
    /// returns the result of loading the image if it has finished loading, or None if it is still loading
    pub fn load(
        &self,
        resource: &Resource,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        (self.load_fn)(&self.image_cache, resource, window, cx)
    }
}

mod any_image_cache {
    use crate::{AnyEntity, App, ImageCache, ImageCacheError, RenderImage, Resource, Window};
    use std::sync::Arc;

    pub(super) fn load<I: 'static + ImageCache>(
        image_cache: &AnyEntity,
        resource: &Resource,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        let image_cache = image_cache.clone().downcast::<I>().unwrap();
        image_cache.update(cx, |image_cache, cx| image_cache.load(resource, window, cx))
    }
}

/// Owns an image load and its cached result.
///
/// Dropping the entry cancels a pending load. Image caches must remove loaded
/// images from windows before discarding the entry.
pub struct ImageCacheItem(CachedLoad<Result<Arc<RenderImage>, ImageCacheError>>);

impl std::fmt::Debug for ImageCacheItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImageCacheItem")
            .field("result", &self.get())
            .finish()
    }
}

impl ImageCacheItem {
    /// Starts loading an image into a new cache entry.
    pub fn new(source: &Resource, cx: &mut App) -> Self {
        let future = AssetLogger::<ImageAssetLoader>::load(source.clone(), cx);
        Self(CachedLoad::new(future, cx))
    }

    /// Returns the cached result without subscribing to completion notifications.
    pub fn get(&self) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        self.0.get()
    }

    /// Returns the cached result or subscribes the current view to completion.
    pub fn use_image(&self, window: &Window) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        self.0.use_by(window.current_view())
    }

    fn discard(self, window: &mut Window, cx: &mut App) {
        if let Some(Ok(image)) = self.get() {
            cx.drop_image(image, Some(window));
        }
        self.0.notify_waiting_views(cx);
    }
}

/// An object that can handle the caching and unloading of images.
/// Implementations of this trait should ensure that images are removed from all windows when they are no longer needed.
pub trait ImageCache: 'static {
    /// Load an image given a resource
    /// returns the result of loading the image if it has finished loading, or None if it is still loading
    fn load(
        &mut self,
        resource: &Resource,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Result<Arc<RenderImage>, ImageCacheError>>;
}

/// An object that can create an ImageCache during the render phase.
/// See the ImageCache trait for more information.
pub trait ImageCacheProvider: 'static {
    /// Called during the request_layout phase to create an ImageCache.
    fn provide(&mut self, _window: &mut Window, _cx: &mut App) -> AnyImageCache;
}

impl<T: ImageCache> ImageCacheProvider for Entity<T> {
    fn provide(&mut self, _window: &mut Window, _cx: &mut App) -> AnyImageCache {
        self.clone().into()
    }
}

/// An implementation of ImageCache, that uses an LRU caching strategy to unload images when the cache is full
pub struct RetainAllImageCache(FxHashMap<u64, ImageCacheItem>);

impl fmt::Debug for RetainAllImageCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HashMapImageCache")
            .field("num_images", &self.0.len())
            .finish()
    }
}

impl RetainAllImageCache {
    /// Create a new image cache.
    #[inline]
    pub fn new(cx: &mut App) -> Entity<Self> {
        let e = cx.new(|_cx| RetainAllImageCache(FxHashMap::default()));
        cx.observe_release(&e, |image_cache, cx| {
            for (_, item) in std::mem::take(&mut image_cache.0) {
                if let Some(Ok(image)) = item.get() {
                    cx.drop_image(image, None);
                }
            }
        })
        .detach();
        e
    }

    /// Load an image from the given source.
    ///
    /// Returns `None` if the image is loading.
    pub fn load(
        &mut self,
        source: &Resource,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        let hash = hash(source);

        self.0
            .entry(hash)
            .or_insert_with(|| ImageCacheItem::new(source, cx))
            .use_image(window)
    }

    /// Clear the image cache.
    pub fn clear(&mut self, window: &mut Window, cx: &mut App) {
        for (_, item) in std::mem::take(&mut self.0) {
            item.discard(window, cx);
        }
    }

    /// Remove the image from the cache by the given source.
    pub fn remove(&mut self, source: &Resource, window: &mut Window, cx: &mut App) {
        let hash = hash(source);
        if let Some(item) = self.0.remove(&hash) {
            item.discard(window, cx);
        }
    }

    /// Returns the number of images in the cache.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Returns true if the cache is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl ImageCache for RetainAllImageCache {
    fn load(
        &mut self,
        resource: &Resource,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        RetainAllImageCache::load(self, resource, window, cx)
    }
}

/// Constructs a retain-all image cache that uses the element state associated with the given ID.
pub fn retain_all(id: impl Into<ElementId>) -> RetainAllImageCacheProvider {
    RetainAllImageCacheProvider { id: id.into() }
}

/// A provider struct for creating a retain-all image cache inline
pub struct RetainAllImageCacheProvider {
    id: ElementId,
}

impl ImageCacheProvider for RetainAllImageCacheProvider {
    fn provide(&mut self, window: &mut Window, cx: &mut App) -> AnyImageCache {
        window
            .with_global_id(self.id.clone(), |global_id, window| {
                window.with_element_state_mut(global_id, |cache, _window| {
                    cache
                        .get_or_insert_with(|| RetainAllImageCache::new(cx))
                        .clone()
                })
            })
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Context, IntoElement, Render, TestAppContext, img};
    use http_client::FakeHttpClient;
    use std::{cell::Cell, rc::Rc};

    const IMAGE_URI: &str = "https://example.com/image.png";

    struct ImageView {
        cache: Entity<RetainAllImageCache>,
        renders: Rc<Cell<usize>>,
    }

    impl Render for ImageView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            img(IMAGE_URI).image_cache(&self.cache)
        }
    }

    #[gpui::test]
    fn cached_child_switches_to_the_new_inherited_image_cache(cx: &mut TestAppContext) {
        use crate::{ParentElement, StyleRefinement, Styled, div, px};

        struct Child(usize);

        impl Render for Child {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.0 += 1;
                img(IMAGE_URI).size_full()
            }
        }

        struct Parent {
            cache: Entity<RetainAllImageCache>,
            child: Entity<Child>,
        }

        impl Render for Parent {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().image_cache(self.cache.clone()).child(
                    self.child
                        .clone()
                        .cached(StyleRefinement::default().size(px(40.))),
                )
            }
        }

        cx.update(|cx| cx.set_http_client(FakeHttpClient::create(|_| std::future::pending())));
        let first = cx.update(RetainAllImageCache::new);
        let second = cx.update(RetainAllImageCache::new);
        let child = cx.new(|_| Child(0));
        let (parent, cx) = cx.add_window_view(|_, _| Parent {
            cache: first.clone(),
            child: child.clone(),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        first.read_with(cx, |cache, _| assert_eq!(cache.len(), 1));
        let renders = child.read_with(cx, |child, _| child.0);
        parent.update(cx, |_, cx| cx.notify());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        child.read_with(cx, |child, _| assert_eq!(child.0, renders));

        parent.update(cx, |parent, cx| {
            parent.cache = second.clone();
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        second.read_with(cx, |cache, _| assert_eq!(cache.len(), 1));
        child.read_with(cx, |child, _| assert_eq!(child.0, renders + 1));
    }

    #[gpui::test]
    fn dropping_a_pending_image_rerenders_the_views_waiting_for_it(cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.set_http_client(FakeHttpClient::create(|_| std::future::pending()));
        });
        let cache = cx.update(RetainAllImageCache::new);
        let renders = Rc::new(Cell::new(0));
        let (_, cx) = cx.add_window_view({
            let cache = cache.clone();
            let renders = renders.clone();
            move |_, _| ImageView { cache, renders }
        });

        for clear in [false, true] {
            let renders_before = renders.get();
            cache.update_in(cx, |cache, window, cx| {
                if clear {
                    cache.clear(window, cx);
                } else {
                    cache.remove(&Resource::Uri(IMAGE_URI.into()), window, cx);
                }
                assert!(cache.is_empty());
            });
            cx.run_until_parked();

            assert_eq!(renders.get(), renders_before + 1, "clear: {clear}");
            cache.read_with(cx, |cache, _| assert_eq!(cache.len(), 1, "clear: {clear}"));
        }
    }
}
