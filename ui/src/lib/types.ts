export type Ticks = number
export const TPS = 705_600_000
export type Param = number | string
export type Params = Record<string, Param>
export type Key = { t: Ticks; v: number; ease: any }
export type Effect = { id: string; effect: string; enabled: boolean; intensity: number; params: Params; keyframes?: Record<string, Key[]> }
export type Transition = { kind: string; duration: Ticks; params: Params }
export type AudioFx = { id: string; kind: string; enabled: boolean; params: Record<string, number> }
export type Clip = {
  id: string; name: string; start: Ticks; duration: Ticks; source_in: Ticks; speed: number; speed_ramp?: { at: number; speed: number }[]; reverse: boolean; freeze: boolean; group: string | null; parent?: { id: string; bind: number[] } | null
  content: any; transform: any; blend: string; motion_blur?: number; effects: Effect[]; transition_in: Transition | null; transition_out: Transition | null; keyframes?: Record<string, Key[]>
  audio: { volume: number; pan: number; muted: boolean; fade_in: Ticks; fade_out: Ticks; duck: number; keep_pitch: boolean; chain: AudioFx[] }
}
export type Track = { id: string; kind: 'video' | 'overlay' | 'text' | 'adjustment' | 'audio'; name: string; locked: boolean; hidden: boolean; muted: boolean; solo: boolean; volume: number; color?: string; folder?: { id: string; name: string } | null; clips: Clip[] }
/** One keyframe: `t` is clip time, `e` the effect it belongs to. */
export type KeyRef = { clip: string; e?: string; p: string; t: Ticks }
export type Media = { id: string; name: string; path: string; kind: 'video' | 'audio' | 'image'; duration: Ticks; width: number; height: number; fps: Fps | null; has_audio: boolean; codec: string; size: number; channels: number; sample_rate: number }
export type Fps = { num: number; den: number }
export type Marker = { id: string; t: Ticks; kind: string; label: string; color: string }
export type Beat = { t: Ticks; strength: number; downbeat: boolean; strong: boolean }
export type Beats = { bpm: number; confidence: number; alternatives: number[]; manual: boolean; beats: Beat[]; drops: Ticks[]; breakdowns: [Ticks, Ticks][]; silences: [Ticks, Ticks][]; sections: { start: Ticks; end: Ticks; energy: number; label: string }[]; energy: number[] }
export type Project = { id: string; name: string; settings: { width: number; height: number; fps: Fps; sample_rate: number; background: string }; media: Media[]; tracks: Track[]; sequences: { id: string; name: string; tracks: Track[] }[]; markers: Marker[]; beats: Record<string, Beats>; master_volume: number; master_chain: AudioFx[]; export: any; ai_operations: any[]; lyrics?: LyricEdit | null }
export type LyricLine = { text: string; start: Ticks; end: Ticks; words: Ticks[]; section: boolean }
export type LyricEdit = { style: string; lines: LyricLine[]; font_arabic: string; font_latin: string; color: string; size: number; intensity: number; background: string; media_ids: string[]; folder: string }
export type Doc = { rev: number; project: Project; path: string | null; dirty: boolean; undo: string[]; redo: string[]; missing: string[]; made?: string[]; label?: string | null }
export type ParamDef = { id: string; name: string; kind: 'num' | 'color' | 'choice' | 'asset'; min: number; max: number; default: Param; choices?: string[] }
export type FxDef = { id: string; name: string; category: string; cost: 'light' | 'medium' | 'heavy'; tags: string[]; params: ParamDef[]; presets: { name: string; params: Params }[]; media: string[]; blend?: string; asset?: string }
export type Job = { id: string; kind: string; title: string; state: string; progress: number; detail: any; error: string | null; at: number }
export type Cmd = { op: string; [k: string]: any }
export type Kind = 'effect' | 'transition' | 'overlay'
