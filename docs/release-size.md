# Windows release size baseline

Measured on 2026-12-29 using the published v0.4.4 Windows x64 ZIP.
SHA-256: `cd49e1db4a3702664ad41f0fa339d39ce141ababba95746c6e259980be8ea618`.

| Component | Compressed bytes | Expanded bytes |
| --- | ---: | ---: |
| WaveRust.exe | 4,387,375 | 10,308,096 |
| deno.exe | 43,107,670 | 101,156,128 |
| yt-dlp.exe | 23,436,808 | 23,676,803 |

The archive is 70,945,742 bytes (67.66 MiB). Download tools account for
63.47 MiB of ZIP payload. Demucs and its model are not bundled in this package.
Removing debug symbols or changing Rust optimization cannot remove the tool payload.

Reproduce without extraction:

```sh
python3 packaging/report-size.py path/to/WaveRust-windows-x64.zip
```

The 4.18 MiB compressed executable is a baseline, not a measured slim product.
Before shipping a slim archive, Direct Download needs a complete managed tool
installation path: explicit user choice, pinned upstream versions and checksums,
bounded downloads, cancellation, temporary staging and atomic activation. Tool
versions should stay usable offline after installation. Keep tools separate from
user projects and settings, and retain the prior working version on failed updates.
The current full bundle remains usable while that workflow is pending.
