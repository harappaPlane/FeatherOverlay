# Third-Party Notices

This project (`vr-overlay`) is licensed under the Apache License, Version 2.0.
It dynamically loads or depends on the following third-party software components:

---

## OpenVR SDK (`openvr_api.dll` / `openvr_capi.h`)

- **Source**: https://github.com/ValveSoftware/openvr
- **License**: 3-Clause BSD License

```text
Copyright (c) 2015, Valve Corporation
All rights reserved.

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
this list of conditions and the following disclaimer in the documentation
and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its contributors
may be used to endorse or promote products derived from the distribution
without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

---

## Direct Rust Crate Dependencies

| Crate | License | Repository |
| :--- | :--- | :--- |
| `arc-swap` | Apache-2.0 OR MIT | https://github.com/vorner/arc-swap |
| `arrayvec` | MIT OR Apache-2.0 | https://github.com/bluss/arrayvec |
| `fontdue` | MIT OR Apache-2.0 OR Zlib | https://github.com/mooman219/fontdue |
| `glam` | MIT OR Apache-2.0 | https://github.com/bitshifter/glam-rs |
| `libloading` | ISC | https://github.com/nagisa/rust_libloading |
| `serde` | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| `serde_json` | MIT OR Apache-2.0 | https://github.com/serde-rs/json |
| `tiny-skia` | BSD-3-Clause | https://github.com/linebender/tiny-skia |
| `toml` | MIT OR Apache-2.0 | https://github.com/toml-rs/toml |
| `windows` | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |

### Development / Benchmark Dependencies

| Crate | License | Repository |
| :--- | :--- | :--- |
| `criterion` | Apache-2.0 OR MIT | https://github.com/bheisler/criterion.rs |
| `dhat` | MIT OR Apache-2.0 | https://github.com/nnethercote/dhat-rs |

---

## Bundled Fonts & Icon Geometry

### Sora (`assets/fonts/Sora-Light.ttf`, `0-9:` subset; no Reserved Font Name)

- **Source**: https://github.com/google/fonts/tree/main/ofl/sora
- **Copyright**: Copyright 2019 The Sora Project Authors (https://github.com/sora-xor/sora-font)
- **License**: SIL Open Font License, Version 1.1 (full text in `assets/fonts/OFL-Sora.txt`)

### IBM Plex Sans JP (`assets/fonts/IBMPlexSansJP-Regular.ttf`, `IBMPlexSansJP-Medium.ttf`, unmodified full font)

- **Source**: https://github.com/google/fonts/tree/main/ofl/ibmplexsansjp
- **Copyright**: Copyright © 2017 IBM Corp. with Reserved Font Name "Plex"
- **License**: SIL Open Font License, Version 1.1 (full text in `assets/fonts/OFL-IBMPlexSansJP.txt`)

### Tabler Icons (Static Vector Path Geometry in `crates/ui-renderer/src/icons.rs`)

- **Source**: https://github.com/tabler/tabler-icons
- **License**: MIT License

```text
MIT License

Copyright (c) 2020-2024 Paweł Kuna

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
