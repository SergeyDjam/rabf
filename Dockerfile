FROM alpine:latest AS builder
RUN apk add --no-cache musl-dev openssl-dev pkgconfig cargo git
WORKDIR /build
COPY . .
RUN cargo build --release --target x86_64-unknown-linux-musl

FROM alpine:latest
RUN apk add --no-cache ca-certificates git openssh-client
COPY --from=builder /build/target/x86_64-unknown-linux-musl/release/rabf /usr/local/bin/rabf
ENTRYPOINT ["rabf"]
