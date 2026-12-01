// File: SonicDeckPro/src/components/PadEditorModal.tsx

import React, { useEffect, useState } from "react";
import {
  FolderOpen,
  Keyboard,
  Play,
  Repeat,
  Scissors,
  Sliders,
  Trash2,
  Volume2,
  X
} from "lucide-react";
import { SoundPad } from "../types/audio";

interface PadEditorModalProps {
  pad: SoundPad | null;
  onClose: () => void;
  onSave: (updated: SoundPad) => void;
  onBrowseAudio: (slot: number) => void;
  onClearPad: (slot: number) => void;
  onTestPad?: (slot: number) => void;
  onLiveGainChange?: (slot: number, gainDb: number) => void;
}

const PAD_COLORS = [
  "#10B981",
  "#06B6D4",
  "#3B82F6",
  "#8B5CF6",
  "#EC4899",
  "#F59E0B",
  "#EF4444"
];

const PAD_ICONS = ["zap", "flame", "bell", "music", "sparkles", "volume"];

function gainDbToPercent(gainDb: number): number {
  if (gainDb <= -59.5) return 0;
  return Math.round(Math.pow(10, gainDb / 20) * 100);
}

function percentToGainDb(percent: number): number {
  if (percent <= 0) return -60.0;
  const db = 20 * Math.log10(percent / 100);
  return Math.max(-60.0, Math.min(12.0, Math.round(db * 10) / 10));
}

export const PadEditorModal: React.FC<PadEditorModalProps> = ({
  pad,
  onClose,
  onSave,
  onBrowseAudio,
  onClearPad,
  onTestPad,
  onLiveGainChange
}) => {
  const [draft, setDraft] = useState<SoundPad | null>(pad);
  const [recordingHotkey, setRecordingHotkey] = useState(false);

  useEffect(() => {
    setDraft(pad);
    setRecordingHotkey(false);
  }, [pad]);

  useEffect(() => {
    if (!recordingHotkey || !draft) return;

    const handleKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return;

      const parts: string[] = [];
      if (e.ctrlKey) parts.push("Ctrl");
      if (e.altKey) parts.push("Alt");
      if (e.shiftKey) parts.push("Shift");

      let keyLabel = e.key;
      if (e.code.startsWith("Numpad")) {
        keyLabel = e.code;
      } else if (e.key === " " || e.code === "Space") {
        keyLabel = "Space";
      } else if (e.key.length === 1) {
        keyLabel = e.key.toUpperCase();
      }
      parts.push(keyLabel);

      setDraft({ ...draft, hotkey: parts.join("+") });
      setRecordingHotkey(false);
    };

    window.addEventListener("keydown", handleKeyDown, true);
    return () => window.removeEventListener("keydown", handleKeyDown, true);
  }, [recordingHotkey, draft]);

  if (!draft) return null;

  return (
    <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="glass-panel w-full max-w-lg rounded-2xl border border-white/10 shadow-2xl overflow-hidden">
        {/* Modal Header */}
        <div className="px-5 py-4 border-b border-white/[0.07] flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Sliders className="w-4 h-4 text-emerald-400" />
            <h3 className="text-sm font-bold text-white">
              Configure Pad #{String(draft.slot + 1).padStart(2, "0")}
            </h3>
          </div>
          <button
            onClick={onClose}
            className="p-1.5 rounded-lg hover:bg-white/10 text-slate-400 hover:text-white"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Modal Body */}
        <div className="p-5 space-y-4">
          {/* Pad Title & Audio File */}
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div>
              <label className="block text-[11px] font-semibold text-slate-400 mb-1">
                Pad Display Name
              </label>
              <input
                type="text"
                value={draft.name}
                onChange={(e) => setDraft({ ...draft, name: e.target.value })}
                className="w-full bg-[#0D0F12] border border-white/10 rounded-lg px-3 py-2 text-xs text-white focus:outline-none focus:border-emerald-500"
              />
            </div>

            <div>
              <label className="block text-[11px] font-semibold text-slate-400 mb-1">
                Audio Sample Source
              </label>
              <button
                type="button"
                onClick={() => onBrowseAudio(draft.slot)}
                className="w-full bg-[#0D0F12] hover:bg-[#1E232B] border border-white/10 rounded-lg px-3 py-2 text-xs text-cyan-300 font-medium inline-flex items-center justify-center gap-2 truncate"
              >
                <FolderOpen className="w-3.5 h-3.5 shrink-0" />
                <span className="truncate">
                  {draft.filePath ? draft.filePath.split(/[\\/]/).pop() : "Select Audio File..."}
                </span>
              </button>
            </div>
          </div>

          {/* Color & Icon Picker */}
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-[11px] font-semibold text-slate-400 mb-1.5">
                Pad Accent Color
              </label>
              <div className="flex items-center gap-2">
                {PAD_COLORS.map((hex) => (
                  <button
                    key={hex}
                    type="button"
                    onClick={() => setDraft({ ...draft, color: hex })}
                    style={{ backgroundColor: hex }}
                    className={`w-6 h-6 rounded-full transition transform ${
                      draft.color === hex ? "scale-125 ring-2 ring-white" : "opacity-70 hover:opacity-100"
                    }`}
                  />
                ))}
              </div>
            </div>

            <div>
              <label className="block text-[11px] font-semibold text-slate-400 mb-1.5">
                Pad Icon
              </label>
              <div className="flex flex-wrap items-center gap-1.5">
                {PAD_ICONS.map((iconKey) => (
                  <button
                    key={iconKey}
                    type="button"
                    onClick={() => setDraft({ ...draft, icon: iconKey })}
                    className={`px-2 py-1 rounded-md text-[10px] font-mono uppercase border transition ${
                      draft.icon === iconKey
                        ? "bg-emerald-500/20 border-emerald-400 text-emerald-300"
                        : "bg-[#0D0F12] border-white/10 text-slate-400 hover:text-white"
                    }`}
                  >
                    {iconKey}
                  </button>
                ))}
              </div>
            </div>
          </div>

          {/* Per-Pad Broadcast Volume & Loop Mode */}
          <div className="grid grid-cols-1 sm:grid-cols-12 gap-3 bg-[#0D0F12] border border-white/[0.06] rounded-xl p-3">
            <div className="sm:col-span-8 space-y-2">
              <div className="flex items-center justify-between text-[11px]">
                <span className="inline-flex items-center gap-1.5 font-semibold text-slate-300">
                  <Volume2 className="w-3.5 h-3.5 text-emerald-400" />
                  Pad Volume (Terdengar Orang)
                </span>
                <div className="flex items-center gap-1.5">
                  <span className="font-mono text-emerald-400 font-semibold">
                    {gainDbToPercent(draft.gainDb)}% (
                    {draft.gainDb <= -59.5
                      ? "Mute"
                      : (draft.gainDb > 0 ? "+" : "") + draft.gainDb.toFixed(1) + " dB"}
                    )
                  </span>
                  {draft.filePath && onTestPad && (
                    <button
                      type="button"
                      onClick={() => onTestPad(draft.slot)}
                      title="Tes bunyi pad dengan volume saat ini"
                      className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-cyan-500/20 hover:bg-cyan-500/30 border border-cyan-500/40 text-[10px] font-semibold text-cyan-300 transition"
                    >
                      <Play className="w-2.5 h-2.5 fill-current" />
                      Test
                    </button>
                  )}
                </div>
              </div>

              <input
                type="range"
                min={0}
                max={250}
                step={5}
                value={Math.min(250, gainDbToPercent(draft.gainDb))}
                onChange={(e) => {
                  const nextDb = percentToGainDb(parseInt(e.target.value, 10));
                  setDraft({ ...draft, gainDb: nextDb });
                  onLiveGainChange?.(draft.slot, nextDb);
                }}
                className="studio-slider w-full"
              />

              <div className="flex items-center gap-1.5 pt-0.5">
                {[25, 50, 100, 150, 200].map((pct) => {
                  const active = Math.abs(gainDbToPercent(draft.gainDb) - pct) <= 2;
                  return (
                    <button
                      key={pct}
                      type="button"
                      onClick={() => {
                        const nextDb = percentToGainDb(pct);
                        setDraft({ ...draft, gainDb: nextDb });
                        onLiveGainChange?.(draft.slot, nextDb);
                      }}
                      className={`flex-1 py-0.5 rounded text-[10px] font-mono border transition ${
                        active
                          ? "bg-emerald-500/20 border-emerald-400/60 text-emerald-300"
                          : "bg-white/[0.03] hover:bg-white/[0.08] border-white/[0.06] text-slate-400"
                      }`}
                    >
                      {pct}%
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="sm:col-span-4 flex sm:flex-col items-center sm:items-end justify-between sm:justify-center gap-2 sm:pl-3 sm:border-l border-white/[0.06]">
              <div className="sm:text-right">
                <div className="text-xs font-semibold text-slate-200">Loop Playback</div>
                <div className="text-[10px] text-slate-500">Repeat until stopped</div>
              </div>
              <button
                type="button"
                onClick={() => setDraft({ ...draft, loopEnabled: !draft.loopEnabled })}
                className={`px-3 py-1.5 rounded-lg text-xs font-semibold inline-flex items-center gap-1.5 border ${
                  draft.loopEnabled
                    ? "bg-cyan-500/20 border-cyan-400 text-cyan-300"
                    : "bg-white/[0.04] border-white/10 text-slate-400"
                }`}
              >
                <Repeat className="w-3.5 h-3.5" />
                {draft.loopEnabled ? "ON" : "OFF"}
              </button>
            </div>
          </div>

          {/* Trim Start / End Controls */}
          <div className="bg-[#0D0F12] border border-white/[0.06] rounded-xl p-3 space-y-2">
            <div className="flex items-center justify-between text-[11px]">
              <span className="inline-flex items-center gap-1.5 font-semibold text-slate-300">
                <Scissors className="w-3.5 h-3.5 text-cyan-400" />
                Sample Trim Region
              </span>
              <span className="font-mono text-slate-400">
                {(draft.trimStart * draft.durationSec).toFixed(2)}s —{" "}
                {(draft.trimEnd * draft.durationSec).toFixed(2)}s
              </span>
            </div>
            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="text-[10px] text-slate-500">Start Offset</label>
                <input
                  type="range"
                  min={0}
                  max={Math.max(0, draft.trimEnd - 0.05)}
                  step={0.01}
                  value={draft.trimStart}
                  onChange={(e) => setDraft({ ...draft, trimStart: parseFloat(e.target.value) })}
                  className="studio-slider w-full"
                />
              </div>
              <div>
                <label className="text-[10px] text-slate-500">End Cutoff</label>
                <input
                  type="range"
                  min={Math.min(1, draft.trimStart + 0.05)}
                  max={1}
                  step={0.01}
                  value={draft.trimEnd}
                  onChange={(e) => setDraft({ ...draft, trimEnd: parseFloat(e.target.value) })}
                  className="studio-slider w-full"
                />
              </div>
            </div>
          </div>

          {/* Global Hotkey Recorder */}
          <div className="flex items-center justify-between bg-[#0D0F12] border border-white/[0.06] rounded-xl p-3">
            <div>
              <div className="text-xs font-semibold text-slate-200 inline-flex items-center gap-1.5">
                <Keyboard className="w-3.5 h-3.5 text-emerald-400" />
                Global Hotkey Shortcut
              </div>
              <div className="text-[10px] text-slate-500">
                Works in-game & across Windows applications
              </div>
            </div>

            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => setRecordingHotkey(!recordingHotkey)}
                className={`px-3 py-1.5 rounded-lg text-xs font-mono font-semibold border transition ${
                  recordingHotkey
                    ? "bg-amber-500/20 border-amber-400 text-amber-300 animate-pulse"
                    : "bg-white/[0.06] hover:bg-white/10 border-white/15 text-white"
                }`}
              >
                {recordingHotkey ? "Press any key..." : draft.hotkey || "Click to Bind"}
              </button>
              {draft.hotkey && (
                <button
                  type="button"
                  onClick={() => setDraft({ ...draft, hotkey: null })}
                  className="text-[11px] text-slate-400 hover:text-red-400 px-1.5"
                >
                  Clear
                </button>
              )}
            </div>
          </div>
        </div>

        {/* Modal Footer */}
        <div className="px-5 py-3.5 bg-[#0D0F12]/90 border-t border-white/[0.07] flex items-center justify-between">
          <button
            type="button"
            onClick={() => {
              onClearPad(draft.slot);
              onClose();
            }}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold text-red-400 hover:bg-red-500/15 transition"
          >
            <Trash2 className="w-3.5 h-3.5" />
            Clear Pad
          </button>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onClose}
              className="px-4 py-1.5 rounded-lg text-xs font-semibold text-slate-300 hover:bg-white/10 transition"
            >
              Cancel
            </button>
            <button
              type="button"
              onClick={() => {
                onSave(draft);
                onClose();
              }}
              className="px-4 py-1.5 rounded-lg text-xs font-bold bg-gradient-to-r from-emerald-500 to-cyan-500 text-slate-950 shadow-glow-emerald hover:opacity-95 transition"
            >
              Save Pad
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};