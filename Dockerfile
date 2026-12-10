# syntax=docker/dockerfile:1
#
# Maniac Mansion Multiplayer: shared-world server.
#
# The image holds the server and the engine it runs, but NOT the game: mount
# your own copy of the game's data files (00.LFL ... 53.LFL) at /game.
#
#   docker build -t mansion .
#   docker run --rm -p 8080:8080 -v "$PWD/mansiond:/game:ro" \
#     --read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges mansion
#
# It speaks plain HTTP on port 8080; put a TLS-terminating reverse proxy in
# front of it and set TRUST_PROXY=1 there.

# --- The engine and the web server (the browser page is compiled into the server)
FROM rust:1.76-slim-bookworm AS build
WORKDIR /src
COPY engine-rs engine-rs
COPY server-rs server-rs
COPY server/public server/public
RUN cd engine-rs && cargo build --release --locked
RUN cd server-rs && cargo build --release --locked

# --- What actually runs
FROM debian:bookworm-slim
RUN useradd --system --uid 10001 --user-group --no-create-home --shell /usr/sbin/nologin mansion \
 && mkdir -p /game
COPY --from=build /src/engine-rs/target/release/mansion-engine /opt/mansion/mansion-engine
COPY --from=build /src/server-rs/target/release/mansion-server /opt/mansion/mansion-server

ENV HOST=0.0.0.0 \
    PORT=8080 \
    MANSION_ENGINE=/opt/mansion/mansion-engine \
    MANSION_GAME_DIR=/game \
    HOME=/tmp

# Never root: the engine is driven by strangers' clicks.
USER 10001:10001
WORKDIR /opt/mansion
VOLUME ["/game"]
EXPOSE 8080
STOPSIGNAL SIGTERM
ENTRYPOINT ["/opt/mansion/mansion-server"]
