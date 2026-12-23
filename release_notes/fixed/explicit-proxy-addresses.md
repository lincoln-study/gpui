http_client: Treat proxy addresses without a scheme, such as `proxy.example:3128`,
as HTTP proxies in `HttpClientWithProxy::new` and `HttpClientWithUrl::new`.
