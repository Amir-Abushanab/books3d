#!/bin/sh
# Builds both web packages and prints their download sizes:
#   packages/core/wasm/pkg        WebGPU (the default)
#   packages/core/wasm/pkg-webgl  WebGL 2 fallback, for browsers without WebGPU
# Needs: rustup target add wasm32-unknown-unknown; cargo install wasm-bindgen-cli --version 0.2.130;
# wasm-opt (binaryen). Size budgets (gzip -9 bytes of the wasm) fail the build when exceeded: raise
# them on purpose. Lazy chunks (card3d's wasm-split) and fingerprinted names come when the engine
# has optional parts worth splitting off.
set -e
cd "$(dirname "$0")"
WASM=../../target/wasm32-unknown-unknown/web/books3d_web.wasm
OUT=../../packages/core/wasm
BUDGET_pkg=${BUDGET_pkg:-104000}
BUDGET_pkg_webgl=${BUDGET_pkg_webgl:-800000}
# Panic messages carry the source paths of the crates they come from: drop the machine-specific
# prefixes, which shortens them and makes the build the same on every machine.
remap=""
for d in "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/ "$(rustc --print sysroot)/lib/rustlib/src/rust/"; do
  remap="$remap\"--remap-path-prefix=$d=\", "
done
build() { # out-dir cargo-feature-args...
  out=$1; shift
  cargo build --profile web --target wasm32-unknown-unknown -p books3d-web --config "target.wasm32-unknown-unknown.rustflags=[${remap%, }]" "$@"
  rm -rf "$OUT/$out"
  wasm-bindgen --target web --out-dir "$OUT/$out" "$WASM"
  wasm-opt -Oz --low-memory-unused --converge --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals \
    --enable-reference-types --enable-multivalue "$OUT/$out/books3d_web_bg.wasm" -o "$OUT/$out/books3d_web_bg.wasm"
}
size() { printf "%-36s raw %8d  gzip %7d  brotli %7d\n" "${1#$OUT/}" "$(wc -c <"$1")" "$(gzip -9c "$1" | wc -c)" "$(brotli -c "$1" | wc -c)"; }
build pkg
build pkg-webgl --no-default-features --features webgl
status=0
for out in pkg pkg-webgl; do
  for f in "$OUT/$out/books3d_web_bg.wasm" "$OUT/$out/books3d_web.js"; do size "$f"; done
  main=$(gzip -9c "$OUT/$out/books3d_web_bg.wasm" | wc -c)
  budget=$(eval echo "\$BUDGET_$(echo $out | tr - _)")
  if [ "$main" -gt "$budget" ]; then
    echo "error: $OUT/$out is $main bytes gzipped, over its budget of $budget" >&2
    status=1
  fi
done
exit $status
