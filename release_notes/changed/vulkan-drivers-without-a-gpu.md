gpui_platform_linux: On machines without a GPU, the Vulkan loader no longer
loads Mesa's drivers for GPUs, which saves about 19 MB of memory. This needs
loader 1.3.234 or newer. Programs that the app launches inherit it through
`VK_LOADER_DRIVERS_DISABLE`. Nothing changes when the environment already
chooses drivers, for example with `VK_DRIVER_FILES`.
