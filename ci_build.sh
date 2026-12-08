#!/bin/bash
set -e

apt-get update && apt-get install -y cmake device-tree-compiler libfdt-dev

# Install every supported Python version with uv instead of relying on the ones baked into the CI image,
# so new Python releases get wheels as soon as uv knows about them.
pip3 install --break-system-packages --upgrade uv
export UV_PYTHON_BIN_DIR=/usr/local/uv-python/bin
export PATH="${UV_PYTHON_BIN_DIR}:${PATH}"
uv python install 3.9 3.10 3.11 3.12 3.13 3.14 3.15
curl -L "https://gitlab.rylanswebsite.com/rylan-meilutis/rppal/-/archive/main/rppal-main.tar.gz" | tar xz
sed -i 's#rppal = { git = "https://gitlab.rylanswebsite.com/rylan-meilutis/rppal.git", branch = "main" }#rppal = { path = "rppal-main" }#' Cargo.toml
tox
TWINE_PASSWORD=${CI_JOB_TOKEN} TWINE_USERNAME=gitlab-ci-token twine upload --skip-existing --repository-url "${CI_API_V4_URL}"/projects/"${CI_PROJECT_ID}"/packages/pypi target/wheels/*
api_token=$PYPI_TOKEN
twine upload --skip-existing -u __token__ -p "${api_token}" target/wheels/*

