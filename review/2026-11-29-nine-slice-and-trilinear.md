# Nine-sliced textures draw stretched, TRILINEAR is not honoured (2026-11-29)

Found in a unit-frame addon (flavor `camelot`, MCP session and `wowlua test`). Not traced into the
renderer: this note is the symptom and what it costs.

## Issue

- **`TextureBase:SetTextureSliceMargins(l, t, r, b)` is stored but not drawn.** `GetTextureSliceMargins`
  answers the margins back (`methods3.rs`), but the texture renders as one stretched quad. The client
  draws nine pieces: the four corners at their margin size (times the texture's effective scale),
  the edges stretched along one axis only, the centre stretched on both.
- **The same holds for a `MaskTexture`** given slice margins: the mask stretches with the frame.
- **`SetTexture(path, wrapH, wrapV, "TRILINEAR")`** (Blizzard uses it for map tiles): the client
  samples from mipmaps, so a texture drawn far smaller than its file stays antialiased. As far as the
  screenshots show, wowlua samples the full-size image, so a large picture scaled down (here 1/16)
  aliases.

## Consequences

- The addon now rounds every frame with one 256x256 nine-sliced mask and one matching nine-sliced outline
  (selection, threat and dispel borders, contrast line), each `SetScale(1/16)` with margins 96.
  wowlua shows elliptical corners on wide frames and an outline whose corner and line width scale with
  the frame, so screenshots of rounded frames no longer show what the client draws.
- Showcase screenshots of rounded frames need a hand-made composite outside wowlua instead.
- Layout checks still work: sizes, scales and margins read back correctly, and no errors are raised.
- Any addon moving from per-size pictures to `SetTextureSliceMargins` (Blizzard calls it the
  preferred approach in the API doc) hits the same gap.

## Research (2026-11-29)

What the sources say, and what only the client can answer.

### Known

- **Blizzard's documentation** (`SimpleTextureBaseAPIDocumentation.lua`, 1.60.1 (71139)) says only
  "Enables nineslice texture rendering using the specified pixel margins" and, for
  `SetTextureSliceMode`, "Controls whether the center and sides are Stretched or Tiled … Defaults to
  Stretched". warcraft.wiki.gg says nothing more (added in 10.2.0). UI.xsd has
  `<TextureSliceMargins left right top bottom>` (floats) and `<TextureSliceMode mode="Stretched|Tiled">`.
- **Atlases carry their own slicing.** `UiTextureAtlasElementSliceData` gives an atlas its margins and
  mode (`GetAtlasInfo().sliceData`, `UITextureSliceData`). wowlua reads it already
  (`wowlua-casc/src/atlas.rs`, `Atlas::slice`) but draws no atlas sliced either. Blizzard relies on it:
  the 1.60 nameplate's health bar background is `SetAtlas("UI-HUD-CoolDownManager-Bar-BG", true)`, and
  its classic path calls `SetTextureSliceMargins(0, 0, 0, 0)` after a plain `SetTexture`, which suggests a texture
  keeps an atlas's slicing across a texture swap until it is cleared (unverified). The aura tooltip
  (`AuraContainerUtil.SetTooltipTextureSlice`) slices both atlases and files.
- **Corner size, as the addon was tuned in the client:** the margins are in the picture's pixels and
  draw that many units in the texture's own (scaled) coordinate space. 96-pixel margins on a 256-pixel
  picture at `SetScale(1/16)` show a 6-unit corner; another tile's 16-pixel margins on a 256-pixel picture
  without a scale show a 16-unit corner. On screen, a corner is the margin times the texture's effective
  scale, and does not follow the frame's size.
- **Other addons** pair `SetTextureSliceMargins` with `SetTextureSliceMode(Enum.UITextureSliceMode.Tiled)`
  for panel backdrops, so tiled edges and centre are used as well.

### To probe in the client

The web turned up nothing past the one-line documentation; these need a guided in-game probe
(screenshots, since Lua cannot read pixels). `/stdtest engine slices` runs them all (tests/ingame/PROBES.md,
"Nine-sliced textures and TRILINEAR"):

1. Margins and picture size: are margins in the file's pixels (a 512-pixel picture with margins 96 takes
   96/512 of it) and always drawn as that many units?
2. Margins wider than the drawn region (left + right > width): are the corners shrunk in proportion,
   clipped, or do they overlap?
3. `SetTexCoord` with margins: do the margins apply inside the sub-rectangle, as for an atlas?
4. An atlas's slice data: in the atlas's pixels or the file's, and do `SetTextureSliceMargins` and
   `ClearTextureSlice` override it?
5. Tiled mode: do the edges and centre tile from the corner outward or from the region's top left, and is
   the last tile cut off or squeezed?
6. A sliced `MaskTexture`: same rules as a texture?
7. `TRILINEAR` without slicing: a large picture drawn small, compared against `LINEAR`.

### Probed (1.60.1 (71139), 2026-11-29)

From `/stdtest engine slices` (tests/ingame/PROBES.md has the details and measurements):

1. Margins count the picture's pixels and draw at one scale for both axes,
   `k = min(1, width / pictureWidth, height / pictureHeight)` in the texture's own coordinates. The
   addon's tuning fits it (its regions were bigger than the picture, so k = 1), but a corner does follow
   the frame's size once the frame is smaller than the picture.
2. A region smaller than the picture both ways draws as the plain stretched picture, whatever the
   margins (three cases, one with margins that fit). Smaller one way only, the single scale k holds.
3. `SetTexCoord`: the margins apply inside the sub-rectangle, whose size is the picture size above.
4. An atlas's slice data applies on `SetAtlas` (it set mode Tiled), and margins 0 after it change the
   drawing. wowlua's `GetAtlasInfo` returns no `sliceData` for these atlases. The client gives
   `sliceData` for all three atlases probed (one at mode 0), with margins larger than the atlas's size
   in units: the file's pixels (S11's screenshot: the 2x bar background's left corner ends 121
   units in, margin 242, not 242 units in; `QuestLog-frame` drawn whole, no overlap). `SetAtlas` sets the getters to them, a later
   `SetTexture` keeps margins and mode (so the nameplate's `SetTextureSliceMargins(0, 0, 0, 0)` is
   needed), margins 0 keep the mode, and after `ClearTextureSlice` both getters return no values.
5. Tiled: whole tiles from the top left corner, a tile being the picture's edge at scale k; the last one
   is cut off at the right (bottom) end.
6. A sliced mask follows the same rule.
7. `TRILINEAR` mipmaps; the default and `LINEAR` do not.

### Done (2026-11-30, decision T671)

wowlua draws and answers slicing as probed: the renderer slices files and atlases by the rule
above (an atlas's margins in its units: the tables count the smallest member's pixels, and
`GetAtlasInfo().sliceData` the API member's, e.g. `QuestLog-frame` 53 in the table, 106 answered),
masks by the same pieces, and mipmaps `TRILINEAR` textures. The getters, setters, their checks and
`SetAtlas`'s slice data follow the method probe and S10 (spec/toolchain/debugger.md, **Slicing**).
Without a WoW installation the engine's atlas snapshot has no slice data, so atlases draw unsliced.

### S15 (2026-11-30)

`/stdtest engine slices atlas`: 1x members of several sizes answer the table's margins
(`GO-Border-Mainplayer` 16, not the 32 wowlua answered), so `sliceData` is the table's times the
member's canvas scale; `SetAtlas` with an atlas without slice data clears the slicing. Both
followed (decision T671).
