# Release notes

## 1.2.0

Lyric videos.

- **Typography, Lyric video**: paste the lyrics, tap Space once per word along with the song, pick a style and build. Single lines can be tapped again, words nudged, spread evenly or pulled onto beats. The result is ordinary layers in one folder and one undo step.
- One style covers the whole video and can be changed for every line at once: Night Carnival, Dark Streaks, Red Flash and Collage Monitor.
- Titles: words can appear at their own time, write themselves on in reading direction, and be scattered by hand-like tilts. Joined Arabic letters stay joined.
- Motion blur for each layer, following keyframes and parents.
- **Stock**: drawn scenes and frames, and a place for your own pictures and clips.
- New effects (Invert, Mirror, Repeat Grid, Twirl, Light Streak, Dither Mosaic, Low Frame Rate, Fine Scan Lines, Focus Hit), transitions (Vertical Smear, Spiral, Negative Flash), overlays (Old Film Gate, Hairline Scratches, Electric Line) and four fonts.
- Monster AI can build and restyle a lyric video, time words, set parents, folders, compound clips and motion blur, and study still frames of an imported reference video when sharing frames is allowed.

Word times are tapped or spread; MonsterFX does not recognise the words of a song by itself. Projects from earlier versions open unchanged. Projects saved with 1.2.0 should be opened with 1.2.0 or later.

## 1.1.0

The timeline is now a layer timeline.

- Layer list with picture, sound, solo and lock switches, label colours, numbers, effect switch, blend mode and parent. The columns can be resized or reduced.
- Layers open to show Transform, Crop, every effect and Sound, with values that can be dragged or typed.
- Keyframes sit on the timeline next to their property: stopwatch, previous/next, box selection, moving, copying, easing and a graph editor.
- Parenting: a layer can follow the position, scale and rotation of another layer.
- Groups: layers can be put in groups that open, close, move, hide and lock together.
- Work area bar, tabs for compound clips, search for layers and properties, and go to time.
- Solo now works for pictures as well as sound.

Projects from 1.0.0 open unchanged. Projects saved with 1.1.0 should be opened with 1.1.0 or later.

## 1.0.0

First release: editor, effects, transitions, overlays, Arabic and English typography, Audio Studio, AI Beat Edit, Monster AI, templates and export. The [README](../README.md) lists what is included.

Known limits:

- The installer is not code-signed, so SmartScreen asks for confirmation the first time.
- Editing works in 8-bit SDR. HDR footage is not tone-mapped and can look flat, and interlaced footage is not deinterlaced. ProRes export is 10-bit from an 8-bit picture.
- Mosh and pixel-sorting style effects are GPU approximations; they do not edit the compressed video stream.
- Noise reduction and pitch shifting work on the whole signal and are meant for moderate settings.
- Plug-ins (VST, OpenFX) are not supported.
- Right-to-left layout covers every panel; the preview and timeline run left to right, as time does in other editors.
