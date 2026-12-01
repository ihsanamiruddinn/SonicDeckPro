// File: SonicDeckPro/src/components/SoundboardGrid.tsx

import React from "react";
import {
  Bell,
  Disc3,
  Flame,
  FolderPlus,
  Globe,
  Loader2,
  Music,
  Play,
  Sliders,
  Sparkles,
  Square,
  Volume2,
  VolumeX,
  Zap
} from "lucide-react";
import { ActiveVoiceProgress, PlaybackMode, SoundPad } from "../types/audio";

interface SoundboardGridProps {
  pads: SoundPad[];
  playbackMode: PlaybackMode;
  activePads: ActiveVoiceProgress[];
  loadingSlot: number | null;
  hoveredSlot: number | null;
  onHoverSlot: (slot: number | null) => void;
  onTriggerPad: (slot: number) => void;
  onStopPad: (slot: number) => void;
  onEditPad: (pad: SoundPad) => void;
  onLoadAudioFile: (slot: number, providedPath?: string) => void;
  onChangePadGain: (slot: number, gainDb: number) => void;
  onTogglePlaybackMode: (mode: PlaybackMode) => void;
  onOpenMyInstants: () => void;
}

function gainDbToPercent(gainDb: number): number {
  if (gainDb <= -59.5) return 0;
  return Math.round(Math.pow(10, gainDb / 20) * 100);
}

function percentToGainDb(percent: number): number {
  if (percent <= 0) return -60.0;
  const db = 20 * Math.log10(percent / 100);
  return Math.max(-60.0, Math.min(12.0, Math.round(db * 10) / 10));
}

function renderPadIcon(iconKey: string, color: string) {
  const style = { color };
  switch (iconKey) {
    case "zap":
      return <Zap className="w-3.5 h-3.5 shrink-0" style={style} />;
    case "flame":
      return <Flame className="w-3.5 h-3.5 shrink-0" style={style} />;
    case "bell":
      return <Bell className="w-3.5 h-3.5 shrink-0" style={style} />;
    case "music":
      return <Music className="w-3.5 h-3.5 shrink-0" style={style} />;
    case "sparkles":
      return <Sparkles className="w-3.5 h-3.5 shrink-0" style={style} />;
    default:
      return <Volume2 className="w-3.5 h-3.5 shrink-0" style={style} />;
  }
}

export const SoundboardGrid: React.FC<SoundboardGridProps> = ({
  pads,
  playbackMode,
  activePads,
  loadingSlot,
  hoveredSlot,
  onHoverSlot,
  onTriggerPad,
  onStopPad,
  onEditPad,
  onLoadAudioFile,
  onChangePadGain,
  onTogglePlaybackMode,
  onOpenMyInstants
}) => {
  return (
    <section className="glass-panel rounded-2xl p-4 shrink-0 flex flex-col gap-3.5 shadow-studio-card">
      {/* Soundboard Header & Controls */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2.5">
          <div className="w-8 h-8 rounded-xl bg-cyan-500/15 border border-cyan-500/35 flex items-center justify-center text-cyan-400">
            <Disc3 className="w-4 h-4" />
          </div>
          <div>
            <h2 className="text-sm font-bold text-white leading-tight">
              Polyphonic Soundboard Matrix
            </h2>
            <p className="text-[11px] text-slate-400">
              Drag &amp; drop audio file ke pad mana saja atau ambil langsung dari MyInstants Indonesia
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={onOpenMyInstants}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-emerald-500/15 hover:bg-emerald-500/25 border border-emerald-500/40 text-xs font-semibold text-emerald-300 transition"
          >
            <Globe className="w-3.5 h-3.5" />
            Browse MyInstants ID
          </button>

          <div className="inline-flex items-center bg-[#0D0F12] border border-white/[0.08] rounded-xl p-0.5">
            <button
              type="button"
              onClick={() => onTogglePlaybackMode("Overlap")}
              className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold transition ${
                playbackMode === "Overlap"
                  ? "bg-emerald-500/20 text-emerald-300 border border-emerald-500/40"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              Overlap (Poly)
            </button>
            <button
              type="button"
              onClick={() => onTogglePlaybackMode("Single")}
              className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold transition ${
                playbackMode === "Single"
                  ? "bg-cyan-500/20 text-cyan-300 border border-cyan-500/40"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              Single (Cut)
            </button>
          </div>
        </div>
      </div>

      {/* 4x4 Soundboard Pad Matrix */}
      <div className="grid grid-cols-2 sm:grid-cols-4 gap-2.5">
        {pads.map((pad) => {
          const activeVoices = activePads.filter((v) => v.slot === pad.slot);
          const isPlaying = activeVoices.length > 0;
          const latestProgress = isPlaying
            ? activeVoices[activeVoices.length - 1].progress
            : 0;
          const hasAudio = Boolean(pad.filePath);
          const isLoading = loadingSlot === pad.slot;
          const isDragOver = hoveredSlot === pad.slot;
          const volumePct = gainDbToPercent(pad.gainDb);

          return (
            <div
              key={pad.slot}
              data-pad-slot={pad.slot}
              onClick={() => {
                if (hasAudio) {
                  onTriggerPad(pad.slot);
                } else {
                  onLoadAudioFile(pad.slot);
                }
              }}
              onDragEnter={(e) => {
                e.preventDefault();
                onHoverSlot(pad.slot);
              }}
              onDragOver={(e) => {
                e.preventDefault();
                if (hoveredSlot !== pad.slot) onHoverSlot(pad.slot);
              }}
              onDragLeave={() => {
                if (hoveredSlot === pad.slot) onHoverSlot(null);
              }}
              onDrop={(e) => {
                e.preventDefault();
                onHoverSlot(null);
                const files = e.dataTransfer?.files;
                if (files && files.length > 0) {
                  const fileWithPath = files[0] as File & { path?: string };
                  if (fileWithPath.path) {
                    onLoadAudioFile(pad.slot, fileWithPath.path);
                  }
                }
              }}
              style={{
                borderColor: isDragOver
                  ? "#06B6D4"
                  : isPlaying
                  ? pad.color
                  : "rgba(255, 255, 255, 0.08)",
                boxShadow: isDragOver
                  ? "0 0 20px -4px rgba(6, 182, 212, 0.55)"
                  : isPlaying
                  ? "0 0 22px -4px " + pad.color + "88"
                  : undefined
              }}
              className={`group relative rounded-xl border p-2.5 flex flex-col justify-between min-h-[118px] cursor-pointer transition-all overflow-hidden select-none ${
                isDragOver
                  ? "bg-cyan-500/15 scale-[1.02]"
                  : hasAudio
                  ? "bg-[#0D0F12]/90 hover:bg-[#1E232B]/90"
                  : "bg-[#0D0F12]/45 hover:bg-[#161A20]/70 border-dashed"
              }`}
            >
              {/* Playback Progress Background Fill */}
              {isPlaying && (
                <div
                  className="absolute inset-y-0 left-0 pointer-events-none opacity-20 transition-all duration-75"
                  style={{
                    width: `${Math.round(latestProgress * 100)}%`,
                    backgroundColor: pad.color
                  }}
                />
              )}

              {/* Top Row: Slot Number, Hotkey & Edit/Stop Actions */}
              <div className="relative z-10 flex items-center justify-between gap-1">
                <div className="flex items-center gap-1.5">
                  <span
                    className="w-2 h-2 rounded-full shrink-0"
                    style={{ backgroundColor: hasAudio ? pad.color : "#475569" }}
                  />
                  <span className="text-[10px] font-mono text-slate-400">
                    #{String(pad.slot + 1).padStart(2, "0")}
                  </span>
                </div>

                <div className="flex items-center gap-1">
                  {pad.hotkey && (
                    <span className="text-[9px] font-mono px-1.5 py-0.5 rounded bg-white/[0.06] border border-white/10 text-slate-300 truncate max-w-[86px]">
                      {pad.hotkey}
                    </span>
                  )}

                  {isPlaying && (
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        onStopPad(pad.slot);
                      }}
                      title="Hentikan suara pada pad ini"
                      className="p-1 rounded-md bg-red-500/20 hover:bg-red-500/35 text-red-300 transition"
                    >
                      <Square className="w-2.5 h-2.5 fill-current" />
                    </button>
                  )}

                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      onEditPad(pad);
                    }}
                    title="Pengaturan Pad, Trim & Hotkey"
                    className="p-1 rounded-md hover:bg-white/10 text-slate-400 hover:text-white transition"
                  >
                    <Sliders className="w-3 h-3" />
                  </button>
                </div>
              </div>

              {/* Center Waveform Sparkline / Loading / Empty Prompt */}
              <div className="relative z-10 my-1.5 flex items-center justify-center h-6">
                {isLoading ? (
                  <div className="flex items-center gap-1.5 text-xs text-cyan-300">
                    <Loader2 className="w-4 h-4 animate-spin" />
                    <span>Decoding...</span>
                  </div>
                ) : hasAudio ? (
                  <div className="flex items-end gap-[2px] h-6 w-full px-1">
                    {pad.waveformPeaks.map((peak, idx) => (
                      <div
                        key={idx}
                        className="flex-1 rounded-full transition-all"
                        style={{
                          height: Math.max(16, Math.round(peak * 100)) + "%",
                          backgroundColor: isPlaying ? pad.color : "rgba(148,163,184,0.35)"
                        }}
                      />
                    ))}
                  </div>
                ) : (
                  <div className="flex items-center gap-1.5 text-[11px] text-slate-500 group-hover:text-slate-300 transition">
                    <FolderPlus className="w-3.5 h-3.5" />
                    <span>{isDragOver ? "Drop Audio Here" : "Load Audio"}</span>
                  </div>
                )}
              </div>

              {/* Inline Per-Pad Volume Control */}
              {hasAudio && (
                <div
                  onClick={(e) => e.stopPropagation()}
                  onPointerDown={(e) => e.stopPropagation()}
                  onWheel={(e) => {
                    e.stopPropagation();
                    const delta = e.deltaY < 0 ? 5 : -5;
                    const nextPct = Math.max(0, Math.min(250, volumePct + delta));
                    onChangePadGain(pad.slot, percentToGainDb(nextPct));
                  }}
                  title={`Volume Pad #${pad.slot + 1}: ${volumePct}% (${
                    pad.gainDb <= -59.5
                      ? "Mute"
                      : (pad.gainDb > 0 ? "+" : "") + pad.gainDb.toFixed(1) + " dB"
                  }) — Klik ikon untuk Mute/100%`}
                  className="relative z-10 mb-1.5 flex items-center gap-1.5 bg-black/45 border border-white/[0.06] hover:border-white/15 rounded-lg px-2 py-0.5 transition"
                >
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      onChangePadGain(pad.slot, volumePct > 0 ? -60.0 : 0.0);
                    }}
                    className="text-emerald-400 hover:text-white transition shrink-0"
                  >
                    {volumePct === 0 ? (
                      <VolumeX className="w-3 h-3 text-red-400" />
                    ) : (
                      <Volume2 className="w-3 h-3" />
                    )}
                  </button>

                  <input
                    type="range"
                    min={0}
                    max={250}
                    step={5}
                    value={Math.min(250, volumePct)}
                    onChange={(e) =>
                      onChangePadGain(pad.slot, percentToGainDb(parseInt(e.target.value, 10)))
                    }
                    className="studio-slider flex-1 min-w-0"
                  />

                  <span className="text-[9px] font-mono text-slate-300 tabular-nums w-8 text-right shrink-0">
                    {volumePct}%
                  </span>
                </div>
              )}

              {/* Bottom Row: Pad Icon, Name & Duration */}
              <div className="relative z-10 flex items-center justify-between gap-1.5">
                <div className="flex items-center gap-1.5 min-w-0">
                  {renderPadIcon(pad.icon, hasAudio ? pad.color : "#64748B")}
                  <span
                    className={`text-xs font-semibold truncate ${
                      hasAudio ? "text-slate-100" : "text-slate-500"
                    }`}
                  >
                    {pad.name}
                  </span>
                </div>

                {hasAudio ? (
                  <span className="text-[10px] font-mono text-slate-400 shrink-0">
                    {pad.durationSec.toFixed(1)}s
                  </span>
                ) : (
                  <Play className="w-3 h-3 text-slate-600 shrink-0" />
                )}
              </div>
            </div>
          );
        })}
      </div>
    </section>
  );
};