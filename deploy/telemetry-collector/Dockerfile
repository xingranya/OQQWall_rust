# Runtime image for telemetry-collector. Build the binary first:
#   cargo build -r -p oqqwall_telemetry_collector
# then copy target/release/telemetry-collector next to this Dockerfile.
# Any Debian-based image with ca-certificates works (needed for HTTPS to OSS/S3).
ARG BASE_IMAGE=python:3.14-slim
FROM ${BASE_IMAGE}
WORKDIR /app
COPY telemetry-collector /usr/local/bin/telemetry-collector
ENV COLLECTOR_HTTP_ADDR=0.0.0.0:10925 \
    COLLECTOR_EXPORT_DIR=/app/data/exports \
    RUST_LOG=info
EXPOSE 10925
ENTRYPOINT ["/usr/local/bin/telemetry-collector"]
