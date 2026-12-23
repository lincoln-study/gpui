gpui: Load remote images whose URL contains spaces or an international domain
name, such as `https://example.com/my photo.png`. The request was rejected before
it was sent, so only the fallback was shown.
