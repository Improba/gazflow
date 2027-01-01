# Image de production : moteur et interface servis par un seul processus.
# Contexte de construction : racine du dépôt.
FROM node:20-bookworm-slim AS interface
WORKDIR /app
COPY front/package.json front/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY front/ ./
RUN npx quasar build

FROM rust:1.88-bookworm AS moteur
RUN apt-get update && apt-get install -y --no-install-recommends \
    coinor-libipopt-dev libblas-dev liblapack-dev \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app/back
COPY back/ ./
# The versioned nomination examples are included in the server crate.
COPY docs/ /app/docs/
ARG GAZFLOW_BUILD_REVISION=""
ENV GAZFLOW_BUILD_REVISION=$GAZFLOW_BUILD_REVISION
ARG CARGO_BUILD_JOBS=1
RUN cargo build --jobs "$CARGO_BUILD_JOBS" --release --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends coinor-libipopt1v5 curl liblzma5 python3-pyproj \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home gazflow \
    && install -d -o gazflow /data
COPY --from=moteur /app/back/target/release/gazflow-back /usr/local/bin/
COPY --from=interface /app/dist/spa-build /usr/share/gazflow
COPY LICENSE /usr/share/doc/gazflow/
ENV GAZFLOW_STATIC_DIR=/usr/share/gazflow GAZFLOW_DATA_DIR=/data RUST_LOG=info
USER gazflow
VOLUME /data
EXPOSE 3001
HEALTHCHECK CMD curl -fsS http://127.0.0.1:3001/api/health || exit 1
CMD ["gazflow-back"]
