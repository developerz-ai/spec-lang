# What `bin/setup` looks for, on Debian 13: GCC 14 and CMake 3.31 are its own, Ruby is that of the image. The leg `devcontainer`
# of bin/check builds it and asks bin/setup in it.
FROM oven/bun:1.5.0@sha256:01967713f1169462f5d7a800801b3371a1061262bb44b9425a9049cee5d8eed8 AS bun
FROM ghcr.io/astral-sh/uv:0.14@sha256:63f073253f2826c7776cfd6072c08003422c4ada0ed87c7edc734ad2358f2c7f AS uv

FROM ruby:4.0-trixie@sha256:cac7ef0b451e3e19621bc7991f8dd0dd045f4ee57fe208ffbd2e23a9cfc38d49
RUN apt-get update -qq \
  && apt-get install -y -qq --no-install-recommends ccache chromium clang cmake gh git jq ninja-build rustup shellcheck strace sudo valgrind xvfb \
    libcurl4-openssl-dev libgl-dev libgl1-mesa-dri libxcursor-dev libxi-dev libxinerama-dev libxrandr-dev \
  && rm -rf /var/lib/apt/lists/* \
  && useradd --create-home --shell /bin/bash dev \
  && echo "dev ALL=(ALL) NOPASSWD:ALL" > /etc/sudoers.d/dev \
  && chown -R dev /usr/local/bundle
COPY --from=bun /usr/local/bin/bun /usr/local/bin/bun
COPY --from=uv /uv /uvx /usr/local/bin/
RUN ln -s bun /usr/local/bin/bunx

USER dev
ENV PATH=/home/dev/.local/bin:/home/dev/.cargo/bin:$PATH
# rust-toolchain.toml says which Rust, and rustup gets it when it is first asked for.
RUN mkdir -p ~/.cargo/bin \
  && curl -fsSL https://get.nexte.st/0.9.152/linux | tar -xz -C ~/.cargo/bin \
  && uv tool install --quiet clang-format==22.1.8
