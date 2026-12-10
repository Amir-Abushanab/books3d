#!/bin/sh
# Builds both web packages and prints their download sizes:
#   packages/core/wasm/pkg        WebGPU (the default)
#   packages/core/wasm/pkg-webgl  WebGL 2 fallback, for browsers without WebGPU
# Each package is a main module plus lazily loaded chunks, one per `#[wasm_split(name)]` split point
# (crates/books3d-engine/src/parts.rs: split_<name>.wasm; chunk_<n>.wasm holds code that several of
# them share, named in __wasm_split.js by the parts that load it). A page downloads a chunk the first
# time a book needs it (`load_part`), or earlier: the package's `preload(names)` starts the named
# parts' downloads (split-preload.mjs), which the page does with the main module's for the book or
# shelf it shows.
# Needs: rustup target add wasm32-unknown-unknown; cargo install wasm-bindgen-cli --version 0.2.130;
# cargo install wasm_split_cli_support --version 0.2.5 --features build-binary --locked; wasm-opt
# (binaryen); Node. The wasm link keeps relocations for the splitter (.cargo/config.toml).
# Every file but the entry, <pkg>/books3d_web.js, carries a content hash in its name (fingerprint).
# Size budgets (gzip -9 bytes) fail the build when exceeded: one for each build's main module and one
# for each of its chunks (a shared chunk's by the parts that load it, BUDGET_chunk_<part>_<part>…, or
# BUDGET_chunk). Raise them on purpose.
set -e
cd "$(dirname "$0")"
WASM=../../target/wasm32-unknown-unknown/web/books3d_web.wasm
OUT=../../packages/core/wasm
BUDGET_pkg=${BUDGET_pkg:-127500}
BUDGET_pkg_webgl=${BUDGET_pkg_webgl:-766500}
# Each chunk's budget, the same in both builds (a shared chunk_<n> takes BUDGET_chunk).
BUDGET_split_shelf=${BUDGET_split_shelf:-6800}
BUDGET_split_stack=${BUDGET_split_stack:-8300}
BUDGET_split_bin=${BUDGET_split_bin:-5800}
BUDGET_split_spiral=${BUDGET_split_spiral:-6200}
BUDGET_split_babel=${BUDGET_split_babel:-5500}
BUDGET_split_spin=${BUDGET_split_spin:-2600}
BUDGET_split_read=${BUDGET_split_read:-3650}
BUDGET_split_binding=${BUDGET_split_binding:-9950}
BUDGET_split_details=${BUDGET_split_details:-4800}
BUDGET_split_thumbs=${BUDGET_split_thumbs:-6900}
BUDGET_split_metal=${BUDGET_split_metal:-3550}
BUDGET_split_scroll=${BUDGET_split_scroll:-2200}
BUDGET_split_strip=${BUDGET_split_strip:-6600}
# The rounded blocks, which the `binding` and `thumbs` parts share; any other shared chunk.
BUDGET_chunk_binding_thumbs=${BUDGET_chunk_binding_thumbs:-4100}
# The scenes' scenery (boxes, shades and mists, their shader and pipelines) and the scenes' shared code.
BUDGET_chunk_babel_bin_spiral_stack=${BUDGET_chunk_babel_bin_spiral_stack:-8600}
BUDGET_chunk=${BUDGET_chunk:-1000}
# Panic messages carry the source paths of the crates they come from: drop the machine-specific
# prefixes, which shortens them and makes the build the same on every machine.
remap=""
for d in "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/ "$(rustc --print sysroot)/lib/rustlib/src/rust/"; do
  remap="$remap\"--remap-path-prefix=$d=\", "
done
build() { # out-dir cargo-feature-args...
  out=$1; shift
  cargo build --profile web --target wasm32-unknown-unknown -p books3d-web --config "target.wasm32-unknown-unknown.rustflags=[${remap%, }]" "$@"
  split=$(mktemp -d)
  # Every split point stays a lazy part of its own (the cost model never merges those). Code that
  # several parts share is a chunk of its own; crumbs of it (a small std function, a constant two
  # parts happen to share) would each cost a request and its loader for a few bytes, so the cost
  # model folds a shared chunk under about 400 to 900 bytes into the main module (a request costing
  # 4,000 bytes, a part loaded one time in twenty) and keeps the rounded blocks' chunk.
  wasm-split-cli "$WASM" "$split" --target web --out-name books3d_web --cost-model binary --request-cost 4000 --load-probability 0.05
  rm -rf "$OUT/$out"
  # The chunks import the main module's function table: keep the linker's exports.
  wasm-bindgen --target web --keep-lld-exports --out-dir "$OUT/$out" "$split/books3d_web.wasm"
  rm "$split/books3d_web.wasm" "$OUT/$out/books3d_web_bg.wasm.d.ts"
  cp "$split"/* "$OUT/$out/"
  rm -rf "$split"
  # --low-memory-unused: Rust puts the stack first, so the low 1 KB of memory is only touched by a
  # nearly overflowing stack; wasm-opt may then fold constant offsets into loads and stores.
  for f in "$OUT/$out"/*.wasm; do
    wasm-opt -Oz --low-memory-unused --converge --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals \
      --enable-reference-types --enable-multivalue "$f" -o "$f"
  done
  fingerprint "$OUT/$out"
}

hash() { { command -v sha256sum >/dev/null && sha256sum "$1" || shasum -a 256 "$1"; } | cut -c1-12; }
# rename DIR FILE REFERRER: FILE becomes name.<content hash>.ext, and REFERRER's `"./FILE"` with it.
rename() {
  base=$2
  new="${base%.*}.$(hash "$1/$base").${base##*.}"
  mv "$1/$base" "$1/$new"
  grep -q "\"./$base\"" "$1/$3" || { echo "error: $3 doesn't load $base" >&2; exit 1; }
  sed -i.bak "s#\"\./$base\"#\"./$new\"#g" "$1/$3" && rm "$1/$3.bak"
}
# Every file but the entry (books3d_web.js) gets its content hash in its name, children first, so a
# page only ever fetches the parts of its own build: after a deploy, an open page asks for names that
# are gone (a clean Books3dLoadError) instead of loading parts built for another main module.
fingerprint() {
  # The chunks are small (a few KB), so compile them from their bytes rather than streaming: that works
  # whatever MIME type the server sends for .wasm (instantiateStreaming needs application/wasm, and
  # wasm-split's loader has no fallback), and a missing file (HTTP 404) rejects as a download failure.
  perl -0pi -e 's/return async \(imports\) => \(WebAssembly\.instantiateStreaming\(src, imports\)\);/return async (imports) => {\n        const r = await src;\n        if (!r.ok) throw new Error(`HTTP \${r.status}: \${r.url}`);\n        return WebAssembly.instantiate(await r.arrayBuffer(), imports);\n    };/g' "$1/__wasm_split.js"
  if grep -q instantiateStreaming "$1/__wasm_split.js"; then
    echo "error: __wasm_split.js still streams (wasm-split's loader changed?)" >&2
    exit 1
  fi
  # `preload(names)`: the page starts downloading the parts a book needs with the main module.
  node split-preload.mjs "$1"
  for f in "$1"/split_*.wasm "$1"/chunk_*.wasm; do
    [ -e "$f" ] && rename "$1" "${f##*/}" __wasm_split.js
  done
  # Only the ES imports name the file; the wasm's import-object keys keep the module name.
  base=__wasm_split.js
  new="__wasm_split.$(hash "$1/$base").js"
  mv "$1/$base" "$1/$new"
  sed -i.bak -e "s#^import \* as \(import[0-9]*\) from \"\./__wasm_split\.js\"#import * as \1 from \"./$new\"#" \
    -e "s#^export { preload } from \"\./__wasm_split\.js\"#export { preload } from \"./$new\"#" "$1/books3d_web.js" && rm "$1/books3d_web.js.bak"
  main="books3d_web_bg.$(hash "$1/books3d_web_bg.wasm").wasm"
  mv "$1/books3d_web_bg.wasm" "$1/$main"
  sed -i.bak "s#new URL('books3d_web_bg\.wasm', import\.meta\.url)#new URL('$main', import.meta.url)#" "$1/books3d_web.js" && rm "$1/books3d_web.js.bak"
  if grep -q "from \"./__wasm_split.js\"\|'books3d_web_bg.wasm'" "$1/books3d_web.js"; then
    echo "error: books3d_web.js still loads an unhashed file" >&2
    exit 1
  fi
}
size() { printf "%-44s raw %8d  gzip %7d  brotli %7d\n" "${1#$OUT/}" "$(wc -c <"$1")" "$(gzip -9c "$1" | wc -c)" "$(brotli -c "$1" | wc -c)"; }
over() { # file budget what
  n=$(gzip -9c "$1" | wc -c)
  if [ "$n" -gt "$2" ]; then
    echo "error: $3 is $n bytes gzipped, over its budget of $2" >&2
    status=1
  fi
}
build pkg
build pkg-webgl --no-default-features --features webgl
status=0
for out in pkg pkg-webgl; do
  for f in "$OUT/$out"/books3d_web_bg.*.wasm "$OUT/$out/books3d_web.js" "$OUT/$out"/__wasm_split.*.js; do size "$f"; done
  for f in "$OUT/$out"/split_*.wasm "$OUT/$out"/chunk_*.wasm; do [ -e "$f" ] && size "$f"; done
  over "$OUT/$out"/books3d_web_bg.*.wasm "$(eval echo "\$BUDGET_$(echo $out | tr - _)")" "$out main module"
  for f in "$OUT/$out"/split_*.wasm "$OUT/$out"/chunk_*.wasm; do
    [ -e "$f" ] || continue
    name=${f##*/}
    name=${name%%.*}
    case $name in
      split_*) budget=$(eval echo "\${BUDGET_$name:-}") ;;
      *)
        # The loader names a shared chunk's parts in a comment above it: /* binding, thumbs */.
        set -- $(grep -B1 "^const __${name} = " "$OUT/$out"/__wasm_split.*.js | head -1 | tr -d '/*,')
        shared=$(echo "$@" | tr ' ' _)
        budget=$(eval echo "\${BUDGET_chunk_$shared:-$BUDGET_chunk}")
        ;;
    esac
    if [ -z "$budget" ]; then
      echo "error: $out/$name has no budget (BUDGET_$name in build-web.sh)" >&2
      status=1
    else
      over "$f" "$budget" "$out/$name"
    fi
  done
done
exit $status
