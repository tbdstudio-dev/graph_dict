# On the host: CC_x86_64_unknown_linux_musl=musl-gcc cargo build --release --target x86_64-unknown-linux-musl -p dict_server
FROM alpine:3.23
COPY target/x86_64-unknown-linux-musl/release/dict_server /usr/local/bin/dict_server
RUN mkdir -p /data && chown 10001:10001 /data
WORKDIR /data
USER 10001:10001
EXPOSE 8000
ENTRYPOINT ["/usr/local/bin/dict_server"]
