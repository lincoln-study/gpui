// A virtual mouse that stays plugged in. Reads "m X Y", "d" (press) and "u" (release) lines.
#include <linux/input-event-codes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <wayland-client.h>
#include "vp.h"

static struct zwlr_virtual_pointer_manager_v1 *manager;

static void global(void *d, struct wl_registry *r, uint32_t name, const char *kind, uint32_t v) {
    if (!strcmp(kind, zwlr_virtual_pointer_manager_v1_interface.name))
        manager = wl_registry_bind(r, name, &zwlr_virtual_pointer_manager_v1_interface, 1);
}
static void gone(void *d, struct wl_registry *r, uint32_t name) {}
static const struct wl_registry_listener listener = {global, gone};

static uint32_t now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec * 1000 + t.tv_nsec / 1000000;
}

int main(int argc, char **argv) {
    unsigned x, y, w = atoi(argv[1]), h = atoi(argv[2]);
    struct wl_display *display = wl_display_connect(NULL);
    struct wl_registry *registry = wl_display_get_registry(display);
    wl_registry_add_listener(registry, &listener, NULL);
    wl_display_roundtrip(display);
    if (!manager) return fprintf(stderr, "no virtual pointer\n"), 1;
    struct zwlr_virtual_pointer_v1 *hand = zwlr_virtual_pointer_manager_v1_create_virtual_pointer(manager, NULL);
    wl_display_roundtrip(display);
    char line[64];
    while (fgets(line, sizeof line, stdin)) {
        if (sscanf(line, "m %u %u", &x, &y) == 2) zwlr_virtual_pointer_v1_motion_absolute(hand, now(), x, y, w, h);
        else zwlr_virtual_pointer_v1_button(hand, now(), BTN_LEFT, line[0] == 'd');
        zwlr_virtual_pointer_v1_frame(hand);
        wl_display_roundtrip(display);
    }
    return 0;
}
