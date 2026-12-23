http_client: Ignore empty proxy environment variables in `read_proxy_from_env`,
and read a value without a scheme, such as `proxy.example:3128`, as an HTTP
proxy.
