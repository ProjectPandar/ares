# Thumbnail dimension normalization

`PrintConfigDef::handle_legacy_composite` formats every parsed thumbnail
dimension with `Slic3r::format` when it rewrites `thumbnails`
(`OrcaSlicer/src/libslic3r/PrintConfig.cpp:10046-10073`). The dimension is a
`Vec2d` element, so the scalar uses the six-significant-digit general format:
`123.456789` becomes `123.457`, `0.000001` becomes `1e-06`, and
`0.00001` becomes `1e-05`.

Ares has two normalization paths. `options::typed_legacy::thumbnails::
format_dimension` already implements that six-significant-digit format, while
`options::legacy::thumbnails::format_dimension` uses Rust's shortest decimal
string and diverges for rounding, trailing precision and scientific notation
(the `; thumbnails = ...` header line differs). The legacy formatter must use
the same shared dimension formatter. Only the reported `thumbnails` value and
the G-code header change; thumbnail parsing and encoding are unchanged.
