# Slint 1.12.1
The desktop manifest pins a local i-slint-core patch. In software_renderer/fonts,
systemfonts.rs no longer retains fontdue fonts. vectorfont.rs rasterizes outlines
from the shaping face through tiny-skia on cache misses. Cargo.toml selects that
dependency. On upgrades check CJK rendering, fallback, DPI, and private bytes
before and after showing settings. Keep upstream notices and LICENSES.
