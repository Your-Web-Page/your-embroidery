# syntax=docker/dockerfile:1
# Your Embroidery for the web in a container: nginx serving the wasm build on http://localhost:8080/.
#
# A plain build compiles the site inside the image, so a fresh clone needs no other step:
#   docker build -f packaging/web/Dockerfile -t your-embroidery-web .
#   docker run --rm -p 8080:8080 your-embroidery-web
#
# CI already has the site (its web job builds it), so it builds the `prebuilt` target instead:
#   docker build -f packaging/web/Dockerfile --target prebuilt -t your-embroidery-web .

# ---------------------------------------------------------------- the site
FROM rust:bookworm AS site

# Prebuilt trunk: compiling it takes minutes. Same version as Trunk.toml expects.
ARG TRUNK_VERSION=0.21.14
RUN curl -fsSL "https://github.com/trunk-rs/trunk/releases/download/v${TRUNK_VERSION}/trunk-x86_64-unknown-linux-gnu.tar.gz" \
      | tar -xz -C /usr/local/bin trunk \
 && rustup target add wasm32-unknown-unknown

WORKDIR /src
COPY . .

# The same `trunk build --release` as packaging/web/package.sh. Without CRAFT_FONTS_DIR the site
# has no fonts/ folder, so Arabic text shows as boxes in this image.
RUN cd apps/vectorcraft-web && trunk build --release

# -------------------------------------------------------------- container
# Serve a site that is already in the build context (dist/web): no Rust build. CI uses this.
FROM nginxinc/nginx-unprivileged:stable-alpine AS prebuilt

# The site's nginx rules: wasm MIME type, compression and caching (packaging/web/README.md).
COPY packaging/web/nginx.conf /etc/nginx/conf.d/default.conf

# trunk's output (Trunk.toml: dist/web). Static files only, no server-side code.
COPY dist/web/ /usr/share/nginx/html/

EXPOSE 8080

# The default target: build the site, then serve it. Last, so a plain `docker build` uses it.
FROM nginxinc/nginx-unprivileged:stable-alpine AS runtime

COPY packaging/web/nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=site /src/dist/web/ /usr/share/nginx/html/

# The unprivileged image runs as a normal user and listens on 8080.
EXPOSE 8080
