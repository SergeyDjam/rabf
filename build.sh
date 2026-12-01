#!/bin/sh
set -e
docker build -t rabf-builder .
docker run --rm -v "$(pwd):/output" rabf-builder cp /usr/local/bin/rabf /output/rabf
echo "Binary rabf created in current directory"
