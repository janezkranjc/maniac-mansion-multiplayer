# syntax=docker/dockerfile:1
#
# Mansion: shared-world server.
#
# The image holds the server and the engine it runs, but NOT the game: mount
# your own copy of the game's data files (00.LFL ... 53.LFL) at /game.
#
#   docker build -t mansion .
#   docker run --rm -p 8080:8080 -v "$PWD/mansiond:/game:ro" \
#     --read-only --tmpfs /tmp --tmpfs /run/mansion:uid=10001,gid=10001,mode=0700 \
#     --cap-drop ALL --security-opt no-new-privileges mansion
#
# It speaks plain HTTP on port 8080; put a TLS-terminating reverse proxy in
# front of it and set TRUST_PROXY=1 there.

# --- The engine: ScummVM with only what this game needs, no display, no sound device
FROM debian:bookworm-slim AS engine
RUN apt-get update \
 && apt-get install -y --no-install-recommends g++ make ca-certificates \
 && rm -rf /var/lib/apt/lists/*
COPY scummvm /src/scummvm
WORKDIR /src/build
RUN ../scummvm/configure \
      --backend=null --disable-all-engines --enable-engine=scumm --disable-engine=scumm_7_8,he \
      --disable-detection-full --enable-release \
      --disable-mt32emu --disable-lua --disable-nuked-opl --disable-translation --disable-taskbar \
      --disable-cloud --disable-eventrecorder --disable-tts --disable-bink --disable-fluidsynth \
      --disable-fluidlite --disable-libcurl --disable-sdlnet --disable-freetype2 --disable-vorbis \
      --disable-mad --disable-flac --disable-faad --disable-theoradec --disable-jpeg --disable-png \
      --disable-gif --disable-fribidi --disable-hq-scalers --disable-zlib --disable-ogg \
 && make -j"$(nproc)" \
 && strip scummvm

# --- The web server (the browser page is compiled into it)
FROM rust:1.76-slim-bookworm AS server
WORKDIR /src
COPY server-rs server-rs
COPY server/public server/public
RUN cd server-rs && cargo build --release --locked

# --- What actually runs
FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends libstdc++6 \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --user-group --no-create-home --shell /usr/sbin/nologin mansion \
 && mkdir -p /game /run/mansion \
 && chown mansion:mansion /run/mansion && chmod 0700 /run/mansion
COPY --from=engine /src/build/scummvm /opt/mansion/engine/scummvm
COPY --from=server /src/server-rs/target/release/mansion-server /opt/mansion/mansion-server

ENV HOST=0.0.0.0 \
    PORT=8080 \
    MANSION_ENGINE=/opt/mansion/engine/scummvm \
    MANSION_GAME_DIR=/game \
    MANSION_RUN_DIR=/run/mansion \
    HOME=/tmp

# Never root: the engine is a big C++ program driven by strangers' clicks.
USER 10001:10001
WORKDIR /opt/mansion
VOLUME ["/game"]
EXPOSE 8080
STOPSIGNAL SIGTERM
ENTRYPOINT ["/opt/mansion/mansion-server"]
