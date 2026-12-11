# Embedded fonts

Every file but the two emoji fonts and the two egui default fonts is embedded in the binary by `src/ui/theme.rs` (the only place that names them); the emoji fonts come with egui's `monochrome_emoji_fonts` feature (about 0.74 MB) and only their licences are kept here. Each font has its licence next to it as `*-LICENSE.txt`; the release archives ship every `*LICENSE*.txt`.

| File | Use | Upstream | Licence | SHA-256 of the file in this folder |
|---|---|---|---|---|
| `Inter-Regular.ttf` | UI text | rsms/inter v4.1, `extras/ttf/` of `Inter-4.1.zip` | OFL 1.1 (`Inter-LICENSE.txt`) | `40d692fce188e4471e2b3cba937be967878f631ad3ebbbdcd587687c7ebe0c82` |
| `Inter-Medium.ttf` | UI text, weight 500 | same archive | OFL 1.1 | `97ad806f526e41546d46365bb3a393145f75b7b1568913db74549ad8b8dba872` |
| `Inter-SemiBold.ttf` | UI text, weight 600 | same archive | OFL 1.1 | `78a843fade9d4612a5567302fb595b56976eb5fcebf4fea5a5912d638bafcde3` |
| `iAWriterQuattroS-Regular.ttf` | editor and preview body | iaolo/iA-Fonts @ `c6588670c71e9ac628acc27b72cde4bf12726b7f`, `iA Writer Quattro/Static/` | OFL 1.1 (`iAWriterQuattro-LICENSE.txt`) | `6e367e0e00e057d383680ffae7b64f520d06e1f96abd28bddd67d424fee8e8df` |
| `iAWriterQuattroS-Bold.ttf` | editor and preview bold | same | OFL 1.1 | `40dbb1ffed472cdc96a0133073bc777a40782883678b80dfd31677d5963b72b9` |
| `JetBrainsMono-Regular.ttf` | code, monospace | JetBrains/JetBrainsMono v2.304, `fonts/ttf/` of `JetBrainsMono-2.304.zip` | OFL 1.1 (`JetBrainsMono-LICENSE.txt`) | `a0bf60ef0f83c5ed4d7a75d45838548b1f6873372dfac88f71804491898d138f` |
| `lucide.ttf` | icons (subset, see below) | lucide-icons/lucide 1.89.0, `lucide-font/lucide.ttf` of `lucide-font-1.89.0.zip` | ISC (`Lucide-LICENSE.txt`) | `0e7de745e4e6e6bcb6a0d9d421dd982a83a57f0c8969a64348ea18dad31e2813` |
| `NotoEmoji-Regular.ttf` | emoji fallback (monochrome) in every family | bundled by egui's `monochrome_emoji_fonts` feature (crate `epaint_default_fonts` 0.37.0, not copied here) | OFL 1.1 (`NotoEmoji-LICENSE.txt`) | `415dc6290378574135b64c808dc640c1df7531973290c4970c51fdeb849cb0c5` |
| `emoji-icon-font.ttf` | emoji fallback, more symbols | same crate (jslegers/emoji-icon-font) | MIT (`EmojiIconFont-LICENSE.txt`) | `f426bec371f484646d002717e2c555a95cd5145e635d83a48bbef83f3abf18ca` |
| `Ubuntu-Light.ttf` | egui default font, proportional fallback | crate `epaint_default_fonts` 0.37.0 (not copied here) | Ubuntu Font Licence 1.0 (`Ubuntu-LICENSE.txt`, copied from the crate's `UFL.txt`) | not copied here |
| `Hack-Regular.ttf` | egui default font, monospace fallback | same crate | MIT and Bitstream Vera Licence (`Hack-LICENSE.txt`, copied from the crate's `Hack-Regular.txt`) | not copied here |

Download URLs:

- `https://github.com/rsms/inter/releases/download/v4.1/Inter-4.1.zip` (SHA-256 `9883fdd4a49d4fb66bd8177ba6625ef9a64aa45899767dde3d36aa425756b11e`)
- `https://raw.githubusercontent.com/iaolo/iA-Fonts/c6588670c71e9ac628acc27b72cde4bf12726b7f/iA%20Writer%20Quattro/Static/iAWriterQuattroS-{Regular,Bold}.ttf` and `.../LICENSE.md` (the repository has no releases, so the commit is pinned)
- `https://github.com/JetBrains/JetBrainsMono/releases/download/v2.304/JetBrainsMono-2.304.zip` (SHA-256 `6f6376c6ed2960ea8a963cd7387ec9d76e3f629125bc33d1fdcd7eb7012f7bbf`; licence is `OFL.txt` in the archive)
- `https://github.com/lucide-icons/lucide/releases/download/1.89.0/lucide-font-1.89.0.zip` (SHA-256 `3fdec16592a90b7475e0be544ae525c13c717af0d6b56d49fc2d11ec6eb2617b`; the unpacked `lucide.ttf` is 1 065 624 bytes, SHA-256 `f340014d4734ef96b1b6fc062d9d91143f368093e4b8e467997f51346e47b3e5`; licence from `https://raw.githubusercontent.com/lucide-icons/lucide/1.89.0/LICENSE`)

## Lucide subset

The full font is over 1 MB, so `lucide.ttf` holds only the glyphs named in `theme::glyphs` (codepoints from the release's `codepoints.json`). The upstream GSUB table does not decompile with fontTools, and a font without ligatures is enough, so the layout tables are dropped first. To regenerate, after unpacking the release into `lucide-font/`:

```sh
uvx --from fonttools python3 -c "
from fontTools.ttLib import TTFont
f = TTFont('lucide-font/lucide.ttf', lazy=True)
[f.__delitem__(t) for t in ('GSUB', 'GPOS', 'GDEF') if t in f]
f.save('lucide-nolayout.ttf')"
uvx --from fonttools pyftsubset lucide-nolayout.ttf --no-hinting --output-file=lucide.ttf \
  --unicodes=U+E06C,U+E06D,U+E06F,U+E077,U+E09E,U+E0B6,U+E0BA,U+E0C0,U+E0C9,U+E0CC,U+E0D7,U+E0D9,U+E0F9,U+E102,U+E11D,U+E125,U+E12A,U+E13D,U+E145,U+E151,U+E154,U+E18E,U+E193,U+E1A4,U+E1B2,U+E1DF,U+E1F9,U+E226,U+E247
```

The subset embeds the build time in its `head` table, so a regenerated file has the same glyphs but a different SHA-256.

Adding an icon: add its codepoint to the list, re-run, add the constant to `theme::glyphs` and update the SHA-256 above. The unit test `should_find_every_named_glyph_in_the_icon_font` fails if a constant is missing from the font.
