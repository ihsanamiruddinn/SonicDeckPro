// File: SonicDeckPro/src/components/VoiceFxPanel.tsx

import React from "react";
import {
  Bot,
  Flame,
  Mic,
  Mountain,
  Power,
  Radio,
  RotateCcw,
  Sliders,
  Sparkles,
  Volume2,
  Waves
} from "lucide-react";
import { VoiceFxConfig, VoicePresetId } from "../types/audio";

interface VoiceFxPanelProps {
  fx: VoiceFxConfig;
  onUpdateFx: (patch: Partial<VoiceFxConfig>) => void;
}

interface PresetOption {
  id: VoicePresetId;
  label: string;
  tagline: string;
  icon: React.ReactNode;
  defaults: {
    pitchSemitones: number;
    formantShift: number;
    mixWet: number;
    effectIntensity: number;
  };
}

const VOICE_PRESETS: PresetOption[] = [
  {
    id: "Clean",
    label: "Studio Clean",
    tagline: "0.0st Pitch • Natural Mic",
    icon: <Mic className="w-4 h-4" />,
    defaults: { pitchSemitones: 0, formantShift: 0, mixWet: 0, effectIntensity: 0.2 }
  },
  {
    id: "Female",
    label: "Female Voice",
    tagline: "+6.0st Pitch • +3.2st Formant",
    icon: <Sparkles className="w-4 h-4" />,
    defaults: { pitchSemitones: 6.0, formantShift: 3.2, mixWet: 1.0, effectIntensity: 0.45 }
  },
  {
    id: "DeepBass",
    label: "Deep Bass",
    tagline: "-5.5st Pitch • -2.8st Formant",
    icon: <Flame className="w-4 h-4" />,
    defaults: { pitchSemitones: -5.5, formantShift: -2.8, mixWet: 1.0, effectIntensity: 0.65 }
  },
  {
    id: "Chipmunk",
    label: "Chipmunk",
    tagline: "+8.5st Pitch • +5.5st Formant",
    icon: <Waves className="w-4 h-4" />,
    defaults: { pitchSemitones: 8.5, formantShift: 5.5, mixWet: 1.0, effectIntensity: 0.55 }
  },
  {
    id: "WalkieTalkie",
    label: "Walkie-Talkie",
    tagline: "Bandpass • Radio Drive",
    icon: <Radio className="w-4 h-4" />,
    defaults: { pitchSemitones: 0.5, formantShift: 0.5, mixWet: 1.0, effectIntensity: 0.7 }
  },
  {
    id: "CaveEcho",
    label: "Cave Echo",
    tagline: "Stereo Delay • Hall Tail",
    icon: <Mountain className="w-4 h-4" />,
    defaults: { pitchSemitones: -1.0, formantShift: -0.5, mixWet: 0.65, effectIntensity: 0.6 }
  },
  {
    id: "Robot",
    label: "Cyber Robot",
    tagline: "Ring Mod • Comb Resonator",
    icon: <Bot className="w-4 h-4" />,
    defaults: { pitchSemitones: -2.0, formantShift: -1.5, mixWet: 0.9, effectIntensity: 0.65 }
  }
];

export const VoiceFxPanel: React.FC<VoiceFxPanelProps> = ({ fx, onUpdateFx }) => {
  const handleSelectPreset = (preset: PresetOption) => {
    onUpdateFx({
      preset: preset.id,
      fxEnabled: true,
      ...preset.defaults
    });
  };

  const handleResetActivePreset = () => {
    const current = VOICE_PRESETS.find((p) => p.id === fx.preset) ?? VOICE_PRESETS[0];
    onUpdateFx({
      fxEnabled: true,
      ...current.defaults
    });
  };

  return (
    <section className="glass-panel rounded-2xl p-4 shrink-0 flex flex-col gap-3.5 shadow-studio-card">
      {/* Header Bar */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2.5">
          <div className="w-8 h-8 rounded-xl bg-emerald-500/15 border border-emerald-500/35 flex items-center justify-center text-emerald-400">
            <Sliders className="w-4 h-4" />
          </div>
          <div>
            <h2 className="text-sm font-bold text-white leading-tight">
              Real-Time Voice Changer DSP
            </h2>
            <p className="text-[11px] text-slate-400">
              WSOLA Pitch Shifter • Cepstral Formant Sculptor • Noise Gate
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={handleResetActivePreset}
            title="Reset parameter ke nilai default preset aktif"
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-white/[0.04] hover:bg-white/[0.09] border border-white/[0.08] text-xs font-semibold text-slate-300 transition"
          >
            <RotateCcw className="w-3.5 h-3.5" />
            Reset
          </button>

          <button
            type="button"
            onClick={() => onUpdateFx({ fxEnabled: !fx.fxEnabled })}
            className={`inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl text-xs font-bold border transition ${
              fx.fxEnabled
                ? "bg-emerald-500/20 border-emerald-400/60 text-emerald-300 shadow-glow-emerald"
                : "bg-white/[0.04] border-white/10 text-slate-400 hover:text-white"
            }`}
          >
            <Power className="w-3.5 h-3.5" />
            {fx.fxEnabled ? "VOICE FX ON" : "BYPASSED"}
          </button>
        </div>
      </div>

      {/* 7 Voice Preset Selector Cards */}
      <div className="grid grid-cols-2 sm:grid-cols-4 lg:grid-cols-7 gap-2">
        {VOICE_PRESETS.map((preset) => {
          const isSelected = fx.preset === preset.id && fx.fxEnabled;
          return (
            <button
              key={preset.id}
              type="button"
              onClick={() => handleSelectPreset(preset)}
              className={`text-left rounded-xl p-2.5 border transition flex flex-col justify-between gap-1.5 ${
                isSelected
                  ? "bg-gradient-to-br from-emerald-500/20 to-cyan-500/15 border-emerald-400/70 shadow-glow-emerald"
                  : "bg-[#0D0F12]/80 hover:bg-[#1E232B]/90 border-white/[0.07] hover:border-white/15"
              }`}
            >
              <div className="flex items-center justify-between">
                <span
                  className={`p-1.5 rounded-lg ${
                    isSelected
                      ? "bg-emerald-500/25 text-emerald-300"
                      : "bg-white/[0.05] text-slate-400"
                  }`}
                >
                  {preset.icon}
                </span>
                {isSelected && (
                  <span className="w-2 h-2 rounded-full bg-emerald-400 animate-pulse" />
                )}
              </div>
              <div>
                <div
                  className={`text-xs font-bold truncate ${
                    isSelected ? "text-white" : "text-slate-200"
                  }`}
                >
                  {preset.label}
                </div>
                <div className="text-[10px] font-mono text-slate-400 truncate">
                  {preset.tagline}
                </div>
              </div>
            </button>
          );
        })}
      </div>

      {/* Fine-Tuning DSP Parameter Sliders */}
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-5 gap-2.5">
        {/* 1. Pitch Shift (F0) */}
        <div className="bg-[#0D0F12]/85 border border-white/[0.06] rounded-xl p-2.5 space-y-1.5">
          <div className="flex items-center justify-between text-[11px]">
            <span className="font-semibold text-slate-300">Pitch (F0)</span>
            <span className="font-mono text-emerald-400 font-semibold">
              {fx.pitchSemitones > 0
                ? `+${fx.pitchSemitones.toFixed(1)} st`
                : `${fx.pitchSemitones.toFixed(1)} st`}
            </span>
          </div>
          <input
            type="range"
            min={-12}
            max={12}
            step={0.1}
            value={fx.pitchSemitones}
            onChange={(e) => onUpdateFx({ pitchSemitones: parseFloat(e.target.value) })}
            className="studio-slider w-full"
          />
        </div>

        {/* 2. Vocal Tract Formant Shift */}
        <div className="bg-[#0D0F12]/85 border border-white/[0.06] rounded-xl p-2.5 space-y-1.5">
          <div className="flex items-center justify-between text-[11px]">
            <span className="font-semibold text-slate-300">Formant (Vokal)</span>
            <span className="font-mono text-cyan-400 font-semibold">
              {fx.formantShift > 0
                ? `+${fx.formantShift.toFixed(1)} st`
                : `${fx.formantShift.toFixed(1)} st`}
            </span>
          </div>
          <input
            type="range"
            min={-8}
            max={8}
            step={0.1}
            value={fx.formantShift}
            onChange={(e) => onUpdateFx({ formantShift: parseFloat(e.target.value) })}
            className="studio-slider w-full"
          />
        </div>

        {/* 3. Noise Gate Threshold */}
        <div className="bg-[#0D0F12]/85 border border-white/[0.06] rounded-xl p-2.5 space-y-1.5">
          <div className="flex items-center justify-between text-[11px]">
            <span className="font-semibold text-slate-300">Noise Gate</span>
            <span className="font-mono text-slate-200">
              {fx.gateThresholdDb.toFixed(0)} dB
            </span>
          </div>
          <input
            type="range"
            min={-60}
            max={-15}
            step={1}
            value={fx.gateThresholdDb}
            onChange={(e) => onUpdateFx({ gateThresholdDb: parseFloat(e.target.value) })}
            className="studio-slider w-full"
          />
        </div>

        {/* 4. Dry / Wet Mix */}
        <div className="bg-[#0D0F12]/85 border border-white/[0.06] rounded-xl p-2.5 space-y-1.5">
          <div className="flex items-center justify-between text-[11px]">
            <span className="font-semibold text-slate-300">Dry / Wet Mix</span>
            <span className="font-mono text-emerald-400">
              {Math.round(fx.mixWet * 100)}%
            </span>
          </div>
          <input
            type="range"
            min={0}
            max={1}
            step={0.01}
            value={fx.mixWet}
            onChange={(e) => onUpdateFx({ mixWet: parseFloat(e.target.value) })}
            className="studio-slider w-full"
          />
        </div>

        {/* 5. Acoustic Character / Breath Intensity */}
        <div className="bg-[#0D0F12]/85 border border-white/[0.06] rounded-xl p-2.5 space-y-1.5">
          <div className="flex items-center justify-between text-[11px]">
            <span className="font-semibold text-slate-300 inline-flex items-center gap-1">
              <Volume2 className="w-3 h-3 text-cyan-400" />
              Character
            </span>
            <span className="font-mono text-cyan-400">
              {Math.round(fx.effectIntensity * 100)}%
            </span>
          </div>
          <input
            type="range"
            min={0}
            max={1}
            step={0.01}
            value={fx.effectIntensity}
            onChange={(e) => onUpdateFx({ effectIntensity: parseFloat(e.target.value) })}
            className="studio-slider w-full"
          />
        </div>
      </div>
    </section>
  );
};