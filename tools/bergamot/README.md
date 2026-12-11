# bergamot-worker

`src-tauri/data/translation-runtime/bergamot-worker.exe` is the offline translation engine used by 译界 (YiJie).
It is a small console program built on [bergamot-translator](https://github.com/browsermt/bergamot-translator)
(MPL-2.0). This folder holds the source changes that went into it, so the binary can be rebuilt.

## Contents

| File | Purpose |
| --- | --- |
| `bergamot-worker.cpp` | The worker. Reads one JSON request per line from stdin, writes one JSON reply per line to stdout. |
| `app-CMakeLists.txt` | Replaces `app/CMakeLists.txt` in bergamot-translator so that `bergamot-worker` is built. |
| `0001` to `0003` | Memory patches. Release the parameter copies and the model buffer after loading, and keep the word embedding in int8. |
| `0005-smaller-allocator-chunk.patch` | Optional. Smaller allocator chunk (lower committed memory). |
| `0006-utf8-paths.patch` | Opens model files through wide-character paths so installs under non-ASCII folders work. |
| `fix_ssplit.py`, `build_win2.bat`, `build_worker.bat` | Windows build helpers (MSVC, CMake). Paths inside are those of the author's machine and need adjusting. |

## Build outline

1. Clone bergamot-translator with submodules.
2. Apply the patches with `patch -p1` from the source root. Copy `bergamot-worker.cpp` into `app/` and replace `app/CMakeLists.txt` with `app-CMakeLists.txt`.
3. Run `fix_ssplit.py` on the source tree (MSVC compatibility for ssplit).
4. Configure with `-DBUILD_ARCH=x86-64 -DUSE_WASM_COMPATIBLE_SOURCE=ON -DSSPLIT_USE_INTERNAL_PCRE2=ON -DCOMPILE_UNIT_TESTS=OFF -DCOMPILE_TESTS=OFF` and `/utf-8` in the C and C++ flags, then build the `bergamot-worker` target in Release.

Keep `BUILD_ARCH=x86-64`. intgemm chooses its kernels at run time (AVX512, AVX2 or SSSE3), so the same binary runs on every CPU that supports SSSE3. Building with `x86-64-v3` makes the whole binary require AVX2.

## Protocol

Request: `{"source":"en","rows":[["First sentence.","Second sentence."]]}`
Reply: `{"translation":"..."}` or `{"error":"..."}`

The only argument is the directory that holds the `en-zh` and `zh-en` model folders. Only one translation direction stays loaded at a time.
