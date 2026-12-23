use crate::linux::Globals;
use crate::linux::{DEFAULT_CURSOR_ICON_NAME, log_cursor_icon_warning};
use anyhow::{Context as _, anyhow};
use gpui_util::ResultExt;
use std::env;

use wayland_client::Connection;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::protocol::{wl_pointer::WlPointer, wl_shm::WlShm};
use wayland_cursor::{CursorImageBuffer, CursorTheme};

pub(crate) struct Cursor {
    loaded_theme: Option<LoadedTheme>,
    size: u32,
    scaled_size: u32,
    surface: WlSurface,
    shm: WlShm,
    connection: Connection,
}

pub(crate) struct LoadedTheme {
    theme: CursorTheme,
    name: Option<String>,
    scaled_size: u32,
}

impl Drop for Cursor {
    fn drop(&mut self) {
        self.loaded_theme.take();
        self.surface.destroy();
    }
}

impl Cursor {
    pub(super) fn new(connection: &Connection, globals: &Globals, size: u32) -> Self {
        let size = env::var("XCURSOR_SIZE")
            .ok()
            .and_then(|size| size.parse().ok())
            .filter(|&size| size > 0)
            .unwrap_or(size);
        let mut this = Self {
            loaded_theme: None,
            size,
            scaled_size: size,
            surface: globals.compositor.create_surface(&globals.qh, ()),
            shm: globals.shm.clone(),
            connection: connection.clone(),
        };
        this.set_theme_internal(None);
        this
    }

    fn set_theme_internal(&mut self, theme_name: Option<String>) {
        if let Some(loaded_theme) = self.loaded_theme.as_ref()
            && loaded_theme.name == theme_name
            && loaded_theme.scaled_size == self.scaled_size
        {
            return;
        }
        // `CursorTheme::load` would replace the scaled size with `XCURSOR_SIZE`.
        let result = CursorTheme::load_from_name(
            &self.connection,
            self.shm.clone(),
            &theme_name
                .clone()
                .or_else(|| env::var("XCURSOR_THEME").ok())
                .unwrap_or_else(|| "default".to_owned()),
            self.scaled_size,
        );
        if let Some(theme) = result
            .context("Wayland: Failed to load cursor theme")
            .log_err()
        {
            self.loaded_theme = Some(LoadedTheme {
                theme,
                name: theme_name,
                scaled_size: self.scaled_size,
            });
        }
    }

    pub(super) fn set_theme(&mut self, theme_name: String) {
        self.set_theme_internal(Some(theme_name));
    }

    fn set_scaled_size(&mut self, scaled_size: u32) {
        self.scaled_size = scaled_size;
        let theme_name = self
            .loaded_theme
            .as_ref()
            .and_then(|loaded_theme| loaded_theme.name.clone());
        self.set_theme_internal(theme_name);
    }

    pub(super) fn set_size(&mut self, size: u32) {
        self.size = size;
        self.set_scaled_size(size);
    }

    pub(super) fn set_icon(
        &mut self,
        wl_pointer: &WlPointer,
        serial_id: u32,
        cursor_icon_names: &[&str],
        scale: i32,
    ) {
        self.set_scaled_size(self.size * scale as u32);

        let Some(loaded_theme) = &mut self.loaded_theme else {
            log::warn!("Wayland: Unable to load cursor themes");
            return;
        };
        let theme = &mut loaded_theme.theme;

        let buffer: &CursorImageBuffer;
        'outer: {
            for cursor_icon_name in cursor_icon_names {
                if let Some(cursor) = theme.get_cursor(cursor_icon_name) {
                    buffer = &cursor[0];
                    break 'outer;
                }
            }

            if let Some(cursor) = theme.get_cursor(DEFAULT_CURSOR_ICON_NAME) {
                buffer = &cursor[0];
                log_cursor_icon_warning(anyhow!(
                    "wayland: Unable to get cursor icon {:?}. \
                    Using default cursor icon: '{}'",
                    cursor_icon_names,
                    DEFAULT_CURSOR_ICON_NAME
                ));
            } else {
                log_cursor_icon_warning(anyhow!(
                    "wayland: Unable to fallback on default cursor icon '{}' for theme '{}'",
                    DEFAULT_CURSOR_ICON_NAME,
                    loaded_theme.name.as_deref().unwrap_or("default")
                ));
                return;
            }
        }

        let (width, height) = buffer.dimensions();
        let (hot_x, hot_y) = buffer.hotspot();

        // The theme may have no image of the requested size, and `wl_surface` raises a fatal
        // `invalid_size` error for a size that the buffer scale doesn't divide.
        let scale = (1..=scale)
            .rev()
            .find(|&scale| {
                width.is_multiple_of(scale as u32) && height.is_multiple_of(scale as u32)
            })
            .unwrap_or(1);

        self.surface.set_buffer_scale(scale);

        wl_pointer.set_cursor(
            serial_id,
            Some(&self.surface),
            hot_x as i32 / scale,
            hot_y as i32 / scale,
        );

        self.surface.attach(Some(buffer), 0, 0);
        self.surface.damage(0, 0, width as i32, height as i32);
        self.surface.commit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{ErrorKind, Read as _};
    use std::os::unix::net::UnixStream;
    use wayland_client::{
        Proxy as _, delegate_noop,
        protocol::{wl_compositor, wl_pointer, wl_registry, wl_seat, wl_surface},
    };

    struct State;
    delegate_noop!(State: ignore wl_registry::WlRegistry);
    delegate_noop!(State: ignore wl_compositor::WlCompositor);
    delegate_noop!(State: ignore WlSurface);
    delegate_noop!(State: ignore wl_seat::WlSeat);
    delegate_noop!(State: ignore WlPointer);
    delegate_noop!(State: ignore WlShm);

    /// An Xcursor file with one square image and its hotspot at (12, 12).
    fn cursor_file(side: u32) -> Vec<u8> {
        let header = [16, 0x1_0000, 1];
        let table_of_contents = [0xfffd_0002, side, 28];
        let image = [36, 0xfffd_0002, side, 1, side, side, 12, 12, 0];
        let pixels = std::iter::repeat_n(0, (side * side) as usize);
        let words = header
            .into_iter()
            .chain(table_of_contents)
            .chain(image)
            .chain(pixels);
        b"Xcur"
            .iter()
            .copied()
            .chain(words.flat_map(u32::to_le_bytes))
            .collect()
    }

    /// The object, opcode and arguments of every request the client has sent.
    fn sent_requests(server: &mut UnixStream) -> Vec<(u32, u16, Vec<u32>)> {
        server.set_nonblocking(true).unwrap();
        let mut bytes = Vec::new();
        let error = server.read_to_end(&mut bytes).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::WouldBlock);

        let mut words = bytes
            .chunks_exact(4)
            .map(|word| u32::from_ne_bytes(word.try_into().unwrap()));
        let mut requests = Vec::new();
        while let Some(object) = words.next() {
            let header = words.next().unwrap();
            let arguments = words.by_ref().take((header >> 16) as usize / 4 - 2);
            requests.push((object, header as u16, arguments.collect()));
        }
        requests
    }

    #[test]
    fn buffer_scale_divides_the_cursor_image() {
        for (side, output_scale, buffer_scale) in [(48, 2, 2), (64, 3, 2), (33, 2, 1)] {
            let (client, mut server) = UnixStream::pair().unwrap();
            let connection = Connection::from_socket(client).unwrap();
            let queue = connection.new_event_queue::<State>();
            let handle = queue.handle();
            let registry = connection.display().get_registry(&handle, ());
            let compositor: wl_compositor::WlCompositor = registry.bind(1, 6, &handle, ());
            let shm: WlShm = registry.bind(2, 1, &handle, ());
            let seat: wl_seat::WlSeat = registry.bind(3, 1, &handle, ());
            let pointer = seat.get_pointer(&handle, ());

            // No installed theme has this cursor, so the theme asks the fallback for it.
            let scaled_size = 24 * output_scale;
            let mut theme =
                CursorTheme::load_from_name(&connection, shm.clone(), "gpui-test", scaled_size)
                    .unwrap();
            theme.set_fallback(move |_, _| Some(cursor_file(side).into()));
            let mut cursor = Cursor {
                loaded_theme: Some(LoadedTheme {
                    theme,
                    name: None,
                    scaled_size,
                }),
                size: 24,
                scaled_size,
                surface: compositor.create_surface(&handle, ()),
                shm,
                connection: connection.clone(),
            };
            cursor.set_icon(&pointer, 1, &["gpui-test"], output_scale as i32);
            connection.flush().unwrap();

            let surface = cursor.surface.id().protocol_id();
            let requests = sent_requests(&mut server);
            for expected in [
                (
                    surface,
                    wl_surface::REQ_SET_BUFFER_SCALE_OPCODE,
                    vec![buffer_scale],
                ),
                (
                    pointer.id().protocol_id(),
                    wl_pointer::REQ_SET_CURSOR_OPCODE,
                    vec![1, surface, 12 / buffer_scale, 12 / buffer_scale],
                ),
            ] {
                assert!(
                    requests.contains(&expected),
                    "{side}px image at scale {output_scale}: {expected:?} not in {requests:?}"
                );
            }
        }
    }
}
