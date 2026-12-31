FROM rust:1-alpine3.25@sha256:8d4d01b8a90fa378730b35ca7a07c6dae02c95a3b4ca5e4905807206f26ae997 AS builder

RUN apk --no-cache add musl-dev

WORKDIR /app

COPY . /app
RUN    cargo build --locked --release \
    && strip target/release/btmeister-cli -o btmeister

FROM gcr.io/distroless/static-debian12:nonroot@sha256:afa5c872c891853ca7fcf1f12c3edb23f7eeef36189728842dd51042ff57f7ab
USER nonroot

ARG VERSION=0.8.2

LABEL org.opencontainers.image.authors="Haruaki Tamada <tamada@users.noreply.github.com>" \
    org.opencontainers.image.url="https://github.com/tamada/btmeister" \
    org.opencontainers.image.documentation="Detecting the build tools in use." \
    org.opencontainers.image.source="https://github.com/tamada/btmeister/blob/main/Dockerfile" \
    org.opencontainers.image.version="${VERSION}"

WORKDIR /app

ENV HOME=/app
ENV BTMEISTER_HOME=/opt/btmeister

COPY --from=builder /app/btmeister /opt/btmeister/btmeister

ENTRYPOINT [ "/opt/btmeister/btmeister" ]
