use crate::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, ImageCacheProvider,
    InspectorElementId, LayoutId, ParentElement, Pixels, Style, StyleRefinement, Styled, Window,
};
use refineable::Refineable;
use smallvec::SmallVec;

/// An image cache element, all its child img elements will use the cache specified by this element.
/// Note that this could as simple as passing an `Entity<T: ImageCache>`
pub fn image_cache(image_cache_provider: impl ImageCacheProvider) -> ImageCacheElement {
    ImageCacheElement {
        image_cache_provider: Box::new(image_cache_provider),
        style: StyleRefinement::default(),
        children: SmallVec::default(),
    }
}

/// An image cache element.
pub struct ImageCacheElement {
    image_cache_provider: Box<dyn ImageCacheProvider>,
    style: StyleRefinement,
    children: SmallVec<[AnyElement; 2]>,
}

impl ParentElement for ImageCacheElement {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl Styled for ImageCacheElement {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Element for ImageCacheElement {
    type RequestLayoutState = SmallVec<[LayoutId; 4]>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let image_cache = self.image_cache_provider.provide(window, cx);
        window.with_image_cache(Some(image_cache), |window| {
            let child_layout_ids = self
                .children
                .iter_mut()
                .map(|child| child.request_layout(window, cx))
                .collect::<SmallVec<_>>();
            let mut style = Style::default();
            style.refine(&self.style);
            let layout_id = window.request_layout(style, child_layout_ids.iter().copied(), cx);
            (layout_id, child_layout_ids)
        })
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let image_cache = self.image_cache_provider.provide(window, cx);
        window.with_image_cache(Some(image_cache), |window| {
            for child in &mut self.children {
                child.prepaint(window, cx);
            }
        })
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let image_cache = self.image_cache_provider.provide(window, cx);
        window.with_image_cache(Some(image_cache), |window| {
            for child in &mut self.children {
                child.paint(window, cx);
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        Context, Entity, ImageSource, IntoElement, ListAlignment, ListState, Render,
        RetainAllImageCache, TestAppContext, Window, image_cache, img, list, prelude::*, px,
        uniform_list,
    };
    use http_client::FakeHttpClient;

    #[gpui::test]
    fn rows_laid_out_in_prepaint_use_the_image_cache(cx: &mut TestAppContext) {
        const UNIFORM_LIST_IMAGE: &str = "https://example.com/uniform-list.png";
        const LIST_IMAGE: &str = "https://example.com/list.png";

        struct Rows {
            cache: Entity<RetainAllImageCache>,
            list: ListState,
        }

        impl Render for Rows {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                image_cache(self.cache.clone())
                    .size_full()
                    .child(
                        uniform_list("uniform-list", 1, |_, _, _| {
                            vec![img(UNIFORM_LIST_IMAGE).size(px(20.))]
                        })
                        .h(px(20.)),
                    )
                    .child(
                        list(self.list.clone(), |_, _, _| {
                            img(LIST_IMAGE).size(px(20.)).into_any_element()
                        })
                        .h(px(20.)),
                    )
            }
        }

        cx.update(|cx| {
            cx.set_http_client(FakeHttpClient::create(|_| std::future::pending()));
        });
        let cache = cx.update(RetainAllImageCache::new);
        let (_, cx) = cx.add_window_view({
            let cache = cache.clone();
            move |_, _| Rows {
                cache,
                list: ListState::new(1, ListAlignment::Top, px(0.)),
            }
        });
        cx.run_until_parked();

        cache.read_with(cx, |cache, _| assert_eq!(cache.len(), 2));
        cx.update(|_, cx| {
            assert!(!ImageSource::from(UNIFORM_LIST_IMAGE).is_asset_cached(cx));
            assert!(!ImageSource::from(LIST_IMAGE).is_asset_cached(cx));
        });
    }
}
