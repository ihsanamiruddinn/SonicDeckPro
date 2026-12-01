// File: SonicDeckPro/src/components/MixerSidebar.tsx

import React, { useEffect, useRef } from "react";
import {
  AppWindow,
  Disc3,
  Ear,
  Headphones,
  Mic,
  MicOff,
  ShieldCheck,
  Volume2,
  VolumeX
} from "lucide-react";
import { TelemetryFeed } from "../hooks/useAudioTelemetry";
import { AudioTelemetry, MixerConfig } from "../types/audio";

interface MixerSidebarProps {
  mixer: MixerConfig;
  telemetryFeed: TelemetryFeed;
  onChangeMixer: (patch: Partial<MixerConfig>) => void;
}

function dbToPercent(db: number): number {
  const clamped = Math.max(-60, Math.min(0, db));
  return ((clamped + 60) / 60) * 100;
}

interface ChannelStripProps {
  title: string;
  subtitle: string;
  icon: React.ReactNode;
  gainDb: number;
  muted: boolean;
  leftBarRef: React.RefObject<HTMLDivElement | null>;
  rightBarRef: React.RefObject<HTMLDivElement | null>;
  accentClass: string;
  onGainChange: (db: number) => void;
  onToggleMute: () => void;
  extraControl?: React.ReactNode;
}

const ChannelStrip: React.FC<ChannelStripProps> = ({
  title,
  subtitle,
  icon,
  gainDb,
  muted,
  leftBarRef,
  rightBarRef,
  accentClass,
  onGainChange,
  onToggleMute,
  extraControl
}) => {
  return (
    <div className="bg-[#0D0F12]/80 border border-white/[0.06] rounded-xl p-3 flex flex-col gap-2.5">
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-2">
          <div className={`p-1.5 rounded-lg bg-white/[0.04] ${accentClass}`}>
            {icon}
          </div>
          <div>
            <div className="text-xs font-semibold text-slate-100 leading-tight">
              {title}
            </div>
            <div className="text-[10px] font-mono text-slate-500">{subtitle}</div>
          </div>
        </div>
        <span className="text-xs font-mono tabular-nums px-1.5 py-0.5 rounded bg-white/[0.04] text-slate-200">
          {gainDb > 0 ? `+${gainDb.toFixed(1)}` : gainDb.toFixed(1)} dB
        </span>
      </div>

      {/* Stereo Real-Time Peak Meter (Direct GPU transform/width without React re-render) */}
      <div className="space-y-1">
        <div className="flex items-center gap-1.5">
          <span className="text-[9px] font-mono text-slate-500 w-2">L</span>
          <div className="flex-1 h-2 bg-black/60 rounded-full overflow-hidden p-[1px] border border-white/[0.04]">
            <div
              ref={leftBarRef}
              className="h-full rounded-full bg-gradient-to-r from-emerald-500 via-cyan-400 to-amber-400"
              style={{ width: "0%" }}
            />
          </div>
        </div>
        <div className="flex items-center gap-1.5">
          <span className="text-[9px] font-mono text-slate-500 w-2">R</span>
          <div className="flex-1 h-2 bg-black/60 rounded-full overflow-hidden p-[1px] border border-white/[0.04]">
            <div
              ref={rightBarRef}
              className="h-full rounded-full bg-gradient-to-r from-emerald-500 via-cyan-400 to-amber-400"
              style={{ width: "0%" }}
            />
          </div>
        </div>
      </div>

      {/* Gain Fader */}
      <div className="flex items-center gap-2">
        <input
          type="range"
          min={-36}
          max={12}
          step={0.5}
          value={gainDb}
          onChange={(e) => onGainChange(parseFloat(e.target.value))}
          className="studio-slider flex-1"
        />
      </div>

      {/* Strip Controls */}
      <div className="flex items-center gap-1.5 pt-0.5">
        <button
          type="button"
          onClick={onToggleMute}
          className={`flex-1 py-1.5 px-2 rounded-lg text-[11px] font-semibold inline-flex items-center justify-center gap-1.5 border transition ${
            muted
              ? "bg-red-500/20 border-red-500/50 text-red-300"
              : "bg-white/[0.04] hover:bg-white/[0.08] border-white/[0.06] text-slate-300"
          }`}
        >
          {muted ? <VolumeX className="w-3.5 h-3.5" /> : <Volume2 className="w-3.5 h-3.5" />}
          {muted ? "MUTED" : "ACTIVE"}
        </button>
        {extraControl}
      </div>
    </div>
  );
};

export const MixerSidebar: React.FC<MixerSidebarProps> = ({
  mixer,
  telemetryFeed,
  onChangeMixer
}) => {
  const micLRef = useRef<HTMLDivElement | null>(null);
  const micRRef = useRef<HTMLDivElement | null>(null);
  const sbLRef = useRef<HTMLDivElement | null>(null);
  const sbRRef = useRef<HTMLDivElement | null>(null);
  const lbLRef = useRef<HTMLDivElement | null>(null);
  const lbRRef = useRef<HTMLDivElement | null>(null);
  const monLRef = useRef<HTMLDivElement | null>(null);
  const monRRef = useRef<HTMLDivElement | null>(null);
  const vbusBarRef = useRef<HTMLDivElement | null>(null);
  const vbusDbTextRef = useRef<HTMLSpanElement | null>(null);
  const gateBadgeRef = useRef<HTMLSpanElement | null>(null);
  const gateDotRef = useRef<HTMLSpanElement | null>(null);
  const limiterBadgeRef = useRef<HTMLSpanElement | null>(null);

  const mixerRef = useRef(mixer);
  mixerRef.current = mixer;

  useEffect(() => {
    const updateMeters = (t: AudioTelemetry) => {
      const m = mixerRef.current;

      if (micLRef.current)
        micLRef.current.style.width = `${m.micMuted ? 0 : dbToPercent(t.mic.peakLeftDb)}%`;
      if (micRRef.current)
        micRRef.current.style.width = `${m.micMuted ? 0 : dbToPercent(t.mic.peakRightDb)}%`;

      if (sbLRef.current)
        sbLRef.current.style.width = `${m.soundboardMuted ? 0 : dbToPercent(t.soundboard.peakLeftDb)}%`;
      if (sbRRef.current)
        sbRRef.current.style.width = `${m.soundboardMuted ? 0 : dbToPercent(t.soundboard.peakRightDb)}%`;

      if (lbLRef.current)
        lbLRef.current.style.width = `${m.loopbackMuted ? 0 : dbToPercent(t.loopback.peakLeftDb)}%`;
      if (lbRRef.current)
        lbRRef.current.style.width = `${m.loopbackMuted ? 0 : dbToPercent(t.loopback.peakRightDb)}%`;

      if (monLRef.current)
        monLRef.current.style.width = `${m.monitorMuted ? 0 : dbToPercent(t.monitorBus.peakLeftDb)}%`;
      if (monRRef.current)
        monRRef.current.style.width = `${m.monitorMuted ? 0 : dbToPercent(t.monitorBus.peakRightDb)}%`;

      if (vbusBarRef.current)
        vbusBarRef.current.style.width = `${dbToPercent(t.virtualBus.peakLeftDb)}%`;
      if (vbusDbTextRef.current)
        vbusDbTextRef.current.textContent = `${t.virtualBus.peakLeftDb.toFixed(1)} dBFS`;

      if (gateBadgeRef.current && gateDotRef.current) {
        gateBadgeRef.current.className = t.gateOpen
          ? "inline-flex items-center gap-1 text-[10px] font-mono px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-300 border border-emerald-500/30"
          : "inline-flex items-center gap-1 text-[10px] font-mono px-1.5 py-0.5 rounded bg-white/[0.04] text-slate-500";
        gateDotRef.current.className = t.gateOpen
          ? "w-1.5 h-1.5 rounded-full bg-emerald-400"
          : "w-1.5 h-1.5 rounded-full bg-slate-600";
      }

      if (limiterBadgeRef.current) {
        limiterBadgeRef.current.textContent = t.limiterActive
          ? "LIMITING -0.1dB"
          : "CEILING -0.1dB";
        limiterBadgeRef.current.className = t.limiterActive
          ? "font-mono text-[10px] px-1.5 py-0.5 rounded bg-amber-500/20 text-amber-300 border border-amber-500/40"
          : "font-mono text-[10px] px-1.5 py-0.5 rounded bg-emerald-500/10 text-emerald-400";
      }
    };

    return telemetryFeed.subscribe(updateMeters);
  }, [telemetryFeed]);

  return (
    <aside className="w-72 shrink-0 glass-panel border-r border-white/[0.07] p-3.5 flex flex-col justify-between gap-3 overflow-y-auto">
      <div className="space-y-3">
        <div className="flex items-center justify-between px-1">
          <h2 className="text-[11px] font-bold uppercase tracking-widest text-slate-400">
            Dual-Bus Console Mixer
          </h2>
          <span
            ref={gateBadgeRef}
            className="inline-flex items-center gap-1 text-[10px] font-mono px-1.5 py-0.5 rounded bg-white/[0.04] text-slate-500"
          >
            <span ref={gateDotRef} className="w-1.5 h-1.5 rounded-full bg-slate-600" />
            GATE
          </span>
        </div>

        {/* Channel 1: Microphone Input + FX */}
        <ChannelStrip
          title="Mic + Voice FX"
          subtitle="BUS 1 + BUS 2 (OPT)"
          icon={mixer.micMuted ? <MicOff className="w-4 h-4" /> : <Mic className="w-4 h-4" />}
          gainDb={mixer.micGainDb}
          muted={mixer.micMuted}
          leftBarRef={micLRef}
          rightBarRef={micRRef}
          accentClass="text-emerald-400"
          onGainChange={(micGainDb) => onChangeMixer({ micGainDb })}
          onToggleMute={() => onChangeMixer({ micMuted: !mixer.micMuted })}
          extraControl={
            <button
              type="button"
              aria-pressed={mixer.hearMyself}
              onClick={() => onChangeMixer({ hearMyself: !mixer.hearMyself })}
              title="Hear Myself (Route processed mic to Monitor Headphones)"
              className={`py-1.5 px-2.5 rounded-lg text-[11px] font-semibold inline-flex items-center gap-1 border transition ${
                mixer.hearMyself
                  ? "bg-cyan-500/25 border-cyan-400/70 text-cyan-200 shadow-glow-cyan"
                  : "bg-white/[0.04] hover:bg-white/[0.08] border-white/[0.06] text-slate-400"
              }`}
            >
              <Ear className="w-3.5 h-3.5" />
              {mixer.hearMyself ? "HEAR ON" : "HEAR"}
            </button>
          }
        />

        {/* Channel 2: Polyphonic Soundboard */}
        <ChannelStrip
          title="Soundboard Bus"
          subtitle="BUS 1 + BUS 2 (MON)"
          icon={<Disc3 className="w-4 h-4" />}
          gainDb={mixer.soundboardGainDb}
          muted={mixer.soundboardMuted}
          leftBarRef={sbLRef}
          rightBarRef={sbRRef}
          accentClass="text-cyan-400"
          onGainChange={(soundboardGainDb) => onChangeMixer({ soundboardGainDb })}
          onToggleMute={() => onChangeMixer({ soundboardMuted: !mixer.soundboardMuted })}
          extraControl={
            <button
              type="button"
              aria-pressed={mixer.monitorSoundboard}
              onClick={() => onChangeMixer({ monitorSoundboard: !mixer.monitorSoundboard })}
              title="Hear Soundboard (Dengarkan suara soundboard di headphone Anda)"
              className={`py-1.5 px-2.5 rounded-lg text-[11px] font-semibold inline-flex items-center gap-1 border transition ${
                mixer.monitorSoundboard
                  ? "bg-cyan-500/25 border-cyan-400/70 text-cyan-200 shadow-glow-cyan"
                  : "bg-white/[0.04] hover:bg-white/[0.08] border-white/[0.06] text-slate-400"
              }`}
            >
              <Ear className="w-3.5 h-3.5" />
              {mixer.monitorSoundboard ? "HEAR ON" : "HEAR"}
            </button>
          }
        />

        {/* Channel 3: Audio App (Isolated Process Capture) */}
        <ChannelStrip
          title="Audio App"
          subtitle="APP -> VIRTUAL BUS 1"
          icon={<AppWindow className="w-4 h-4" />}
          gainDb={mixer.loopbackGainDb}
          muted={mixer.loopbackMuted}
          leftBarRef={lbLRef}
          rightBarRef={lbRRef}
          accentClass="text-amber-400"
          onGainChange={(loopbackGainDb) => onChangeMixer({ loopbackGainDb })}
          onToggleMute={() => onChangeMixer({ loopbackMuted: !mixer.loopbackMuted })}
        />

        {/* Channel 4: Headphone Monitor Out */}
        <ChannelStrip
          title="Monitor Master"
          subtitle="HEADPHONES OUT"
          icon={<Headphones className="w-4 h-4" />}
          gainDb={mixer.monitorGainDb}
          muted={mixer.monitorMuted}
          leftBarRef={monLRef}
          rightBarRef={monRRef}
          accentClass="text-emerald-300"
          onGainChange={(monitorGainDb) => onChangeMixer({ monitorGainDb })}
          onToggleMute={() => onChangeMixer({ monitorMuted: !mixer.monitorMuted })}
        />
      </div>

      {/* Master Virtual Bus & Limiter Status Footer */}
      <div className="bg-[#0D0F12] border border-white/[0.07] rounded-xl p-3 space-y-2">
        <div className="flex items-center justify-between text-[11px]">
          <span className="font-semibold text-slate-300 inline-flex items-center gap-1.5">
            <ShieldCheck className="w-3.5 h-3.5 text-emerald-400" />
            Soft-Knee Limiter
          </span>
          <span
            ref={limiterBadgeRef}
            className="font-mono text-[10px] px-1.5 py-0.5 rounded bg-emerald-500/10 text-emerald-400"
          >
            CEILING -0.1dB
          </span>
        </div>

        <div className="space-y-1">
          <div className="flex justify-between text-[10px] font-mono text-slate-400">
            <span>VIRTUAL MIC OUT</span>
            <span ref={vbusDbTextRef}>-60.0 dBFS</span>
          </div>
          <div className="h-2 bg-black/70 rounded-full overflow-hidden p-[1px] border border-white/[0.05]">
            <div
              ref={vbusBarRef}
              className="h-full rounded-full bg-gradient-to-r from-emerald-500 to-cyan-400"
              style={{ width: "0%" }}
            />
          </div>
        </div>
      </div>
    </aside>
  );
};