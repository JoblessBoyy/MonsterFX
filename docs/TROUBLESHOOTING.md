# Troubleshooting

**MonsterFX does not start.** Install or repair the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) and update the graphics driver.

**The preview is black or shows errors.** Open Settings → Playback and performance and switch the graphics system between DirectX 12 and Vulkan, then restart. Turning off hardware video decoding also helps with some drivers.

**Playback is not smooth.** Lower the preview quality, make proxies for 4K footage (right-click the file), and turn off effects marked with a chip icon while cutting. Exports always use full quality and the original files. Run Monster AI → Project check to find the heavy parts.

**No sound.** Choose the output device in Settings → Playback and performance.

**Media is missing.** Use Find them in the Media panel and choose the folder with the files. To move a project between computers, use Collect project and media.

**The tempo is wrong.** In Audio Studio press ½ or 2×, type the BPM, or tap it. Songs without a steady beat are marked "Unsure".

**A hardware encoder is not listed.** MonsterFX tests every encoder at start and lists only those that work. Update the graphics driver, or use Software.

**Export fails.** The message names the cause. Common ones are a full disk or a file open in a player. The unfinished file is removed.

**An AI connection fails.** Press Test connection; the first failed step shows what to fix. For FreeLLMAPI, Ollama and LM Studio, make sure the local server is running and the port matches.

**After a crash.** MonsterFX offers recovery copies at the next start. Each save also keeps the previous versions: Project settings → Earlier versions.

**Reporting a problem.** Settings → Diagnostics → Save diagnostics makes a file without keys, prompts, paths or media names.

## Where files are

| What | Where |
|---|---|
| Settings, presets, recovery copies, cache | `%LOCALAPPDATA%\app.monsterfx.editor` (kept when you uninstall, unless you tick the box to delete it) |
| Program | `%LOCALAPPDATA%\MonsterFX` or the folder chosen in setup |
| API keys | Windows Credential Manager |

`MonsterFX.exe --self-test C:\some\folder` checks rendering, playback, saving and exporting, and writes `result.json` there.
