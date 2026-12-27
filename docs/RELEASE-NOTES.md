# Release notes

## 1.0.0

First release: editor, effects, transitions, overlays, Arabic and English typography, Audio Studio, AI Beat Edit, Monster AI, templates and export. The [README](../README.md) lists what is included.

Known limits:

- The installer is not code-signed, so SmartScreen asks for confirmation the first time.
- Editing works in 8-bit SDR. HDR footage is not tone-mapped and can look flat, and interlaced footage is not deinterlaced. ProRes export is 10-bit from an 8-bit picture.
- Mosh and pixel-sorting style effects are GPU approximations; they do not edit the compressed video stream.
- Noise reduction and pitch shifting work on the whole signal and are meant for moderate settings.
- Plug-ins (VST, OpenFX) are not supported.
- Right-to-left layout covers every panel; the preview and timeline run left to right, as time does in other editors.
