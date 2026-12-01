// File: SonicDeckPro/src/components/AboutModal.tsx

import React, { useEffect, useState } from "react";
import {
  Activity,
  Check,
  Copy,
  Cpu,
  Disc3,
  ExternalLink,
  Github,
  Info,
  Keyboard,
  Radio,
  Sliders,
  X
} from "lucide-react";

interface AboutModalProps {
  open: boolean;
  onClose: () => void;
}

const GITHUB_URL = "https://github.com/ihsanamiruddinn";

export const AboutModal: React.FC<AboutModalProps> = ({ open, onClose }) => {
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!open) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  const handleCopyGithub = async () => {
    try {
      await navigator.clipboard.writeText(GITHUB_URL);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2000);
    } catch {
      setCopied(false);
    }
  };

  return (
    <div
      onClick={onClose}
      className="fixed inset-0 z-50 bg-black/80 backdrop-blur-sm flex items-center justify-center p-4"
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="glass-panel w-full max-w-xl rounded-2xl border border-white/10 shadow-2xl overflow-hidden flex flex-col"
      >
        {/* Top Modal Header */}
        <div className="px-5 py-3.5 border-b border-white/[0.07] flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Info className="w-4 h-4 text-emerald-400" />
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-300">
              About Application
            </h3>
          </div>
          <button
            type="button"
            onClick={onClose}
            title="Close"
            className="p-1.5 rounded-lg hover:bg-white/10 text-slate-400 hover:text-white transition"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Body */}
        <div className="p-5 space-y-4 overflow-y-auto max-h-[80vh]">
          {/* Brand Banner */}
          <div className="bg-[#0D0F12]/90 border border-white/[0.07] rounded-2xl p-4 flex items-center gap-4">
            <div className="relative flex items-center justify-center w-14 h-14 rounded-2xl bg-gradient-to-br from-emerald-500/25 to-cyan-500/25 border border-emerald-500/45 shadow-glow-emerald shrink-0">
              <Activity className="w-7 h-7 text-emerald-400" />
              <span className="absolute -top-1 -right-1 w-2.5 h-2.5 rounded-full bg-emerald-400 animate-pulse" />
            </div>

            <div className="min-w-0 flex-1">
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="text-base font-extrabold tracking-wide text-white">
                  SONICDECK <span className="text-emerald-400">PRO</span>
                </h2>
                <span className="text-[10px] font-mono px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-300 border border-emerald-500/30">
                  v1.0.0
                </span>
                <span className="text-[10px] font-mono px-2 py-0.5 rounded-full bg-cyan-500/15 text-cyan-300 border border-cyan-500/30">
                  STUDIO EDITION
                </span>
              </div>
              <p className="text-xs text-slate-400 mt-1 leading-relaxed">
                Low-Latency Real-Time Voice Changer, Dual-Bus WASAPI Audio Router &amp;
                Polyphonic Soundboard untuk Windows.
              </p>
            </div>
          </div>

          {/* Developer Profile Card */}
          <div className="bg-gradient-to-br from-emerald-500/[0.08] to-cyan-500/[0.06] border border-emerald-500/30 rounded-2xl p-4 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
            <div className="flex items-center gap-3 min-w-0">
              <div className="w-11 h-11 rounded-xl bg-[#0D0F12] border border-emerald-400/40 flex items-center justify-center text-sm font-extrabold text-emerald-300 shrink-0">
                IA
              </div>
              <div className="min-w-0">
                <div className="text-[10px] font-mono uppercase tracking-wider text-emerald-400">
                  Developer &amp; Creator
                </div>
                <div className="text-sm font-bold text-white truncate">
                  Ihsan Amiruddin
                </div>
                <div className="text-[11px] font-mono text-slate-400 truncate">
                  github.com/ihsanamiruddinn
                </div>
              </div>
            </div>

            <div className="flex items-center gap-2 shrink-0">
              <button
                type="button"
                onClick={handleCopyGithub}
                title="Salin link GitHub"
                className="px-2.5 py-2 rounded-xl bg-[#0D0F12]/90 hover:bg-white/10 border border-white/10 text-xs font-semibold text-slate-300 inline-flex items-center gap-1.5 transition"
              >
                {copied ? (
                  <>
                    <Check className="w-3.5 h-3.5 text-emerald-400" />
                    <span className="text-emerald-300">Copied</span>
                  </>
                ) : (
                  <>
                    <Copy className="w-3.5 h-3.5" />
                    <span>Copy</span>
                  </>
                )}
              </button>

              <a
                href={GITHUB_URL}
                target="_blank"
                rel="noopener noreferrer"
                className="px-3.5 py-2 rounded-xl bg-gradient-to-r from-emerald-500 to-cyan-500 text-slate-950 text-xs font-bold inline-flex items-center gap-1.5 shadow-glow-emerald hover:opacity-95 transition"
              >
                <Github className="w-3.5 h-3.5" />
                <span>GitHub</span>
                <ExternalLink className="w-3 h-3" />
              </a>
            </div>
          </div>

          {/* Core Engine Specifications */}
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
            <div className="bg-[#0D0F12]/85 border border-white/[0.06] rounded-xl p-3 flex items-start gap-2.5">
              <Cpu className="w-4 h-4 text-emerald-400 shrink-0 mt-0.5" />
              <div>
                <div className="text-xs font-bold text-slate-200">
                  Rust Native Audio Engine
                </div>
                <div className="text-[11px] text-slate-400">
                  48 kHz / 32-bit Float lock-free WASAPI pipeline dengan latensi rendah.
                </div>
              </div>
            </div>

            <div className="bg-[#0D0F12]/85 border border-white/[0.06] rounded-xl p-3 flex items-start gap-2.5">
              <Sliders className="w-4 h-4 text-cyan-400 shrink-0 mt-0.5" />
              <div>
                <div className="text-xs font-bold text-slate-200">
                  Real-Time Voice DSP
                </div>
                <div className="text-[11px] text-slate-400">
                  WSOLA Pitch Shifter, Cepstral Formant Sculptor &amp; Envelope Noise Gate.
                </div>
              </div>
            </div>

            <div className="bg-[#0D0F12]/85 border border-white/[0.06] rounded-xl p-3 flex items-start gap-2.5">
              <Disc3 className="w-4 h-4 text-emerald-400 shrink-0 mt-0.5" />
              <div>
                <div className="text-xs font-bold text-slate-200">
                  16-Slot Polyphonic Matrix
                </div>
                <div className="text-[11px] text-slate-400">
                  Mendukung Drag &amp; Drop lokal, Trim, Loop &amp; integrasi MyInstants ID.
                </div>
              </div>
            </div>

            <div className="bg-[#0D0F12]/85 border border-white/[0.06] rounded-xl p-3 flex items-start gap-2.5">
              <Radio className="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
              <div>
                <div className="text-xs font-bold text-slate-200">
                  Dual-Bus &amp; App Loopback
                </div>
                <div className="text-[11px] text-slate-400">
                  Routing terpisah untuk Virtual Mic (Discord/Game) &amp; Headphone Monitor.
                </div>
              </div>
            </div>
          </div>

          {/* Quick Tips */}
          <div className="bg-[#0D0F12]/80 border border-white/[0.06] rounded-xl p-3 space-y-1.5">
            <div className="flex items-center gap-1.5 text-[11px] font-bold uppercase tracking-wider text-slate-300">
              <Keyboard className="w-3.5 h-3.5 text-cyan-400" />
              Tips Penggunaan Cepat
            </div>
            <ul className="text-[11px] text-slate-400 space-y-1 list-disc list-inside">
              <li>
                Tarik &amp; lepas (<strong className="text-slate-200">Drag &amp; Drop</strong>) file
                audio/video langsung ke slot pad mana saja.
              </li>
              <li>
                Arahkan kursor ke slider volume pad dan putar{" "}
                <strong className="text-slate-200">Scroll Wheel</strong> untuk mengatur volume cepat.
              </li>
              <li>
                Gunakan <strong className="text-slate-200">Global Hotkey</strong> agar soundboard
                tetap bisa dipicu saat bermain game fullscreen.
              </li>
            </ul>
          </div>
        </div>

        {/* Footer */}
        <div className="px-5 py-3 bg-[#0D0F12]/90 border-t border-white/[0.07] flex items-center justify-between">
          <span className="text-[11px] text-slate-500">
            © 2026 Ihsan Amiruddin • Tauri v2, Rust &amp; React
          </span>
          <button
            type="button"
            onClick={onClose}
            className="px-4 py-1.5 rounded-lg text-xs font-bold bg-white/[0.08] hover:bg-white/[0.14] text-white transition"
          >
            Tutup
          </button>
        </div>
      </div>
    </div>
  );
};