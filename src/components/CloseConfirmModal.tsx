// File: SonicDeckPro/src/components/CloseConfirmModal.tsx

import React, { useEffect } from "react";
import { ArrowDownToLine, Power, Radio, X } from "lucide-react";

interface CloseConfirmModalProps {
  open: boolean;
  onCancel: () => void;
  onMinimizeToTray: () => void;
  onExitTotal: () => void;
}

export const CloseConfirmModal: React.FC<CloseConfirmModalProps> = ({
  open,
  onCancel,
  onMinimizeToTray,
  onExitTotal
}) => {
  useEffect(() => {
    if (!open) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onCancel();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [open, onCancel]);

  if (!open) return null;

  return (
    <div
      onClick={onCancel}
      className="fixed inset-0 z-50 bg-black/80 backdrop-blur-sm flex items-center justify-center p-4"
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="glass-panel w-full max-w-md rounded-2xl border border-white/10 shadow-2xl overflow-hidden flex flex-col"
      >
        {/* Header */}
        <div className="px-5 py-3.5 border-b border-white/[0.07] flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Radio className="w-4 h-4 text-emerald-400" />
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
              Tutup SonicDeck Pro
            </h3>
          </div>
          <button
            type="button"
            onClick={onCancel}
            title="Batal"
            className="p-1.5 rounded-lg hover:bg-white/10 text-slate-400 hover:text-white transition"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Body */}
        <div className="p-5 space-y-3.5">
          <p className="text-xs text-slate-300 leading-relaxed">
            Pilih apakah Anda ingin tetap menjalankan <strong className="text-white">SonicDeck Pro</strong> di latar belakang (System Tray) atau menutup aplikasi sepenuhnya:
          </p>

          {/* Option 1: Minimize to System Tray */}
          <button
            type="button"
            onClick={onMinimizeToTray}
            className="w-full text-left bg-gradient-to-br from-emerald-500/15 to-cyan-500/10 hover:from-emerald-500/25 hover:to-cyan-500/20 border border-emerald-400/50 rounded-xl p-3.5 flex items-start gap-3.5 transition group shadow-glow-emerald"
          >
            <div className="w-10 h-10 rounded-xl bg-emerald-500/20 border border-emerald-400/40 flex items-center justify-center text-emerald-300 shrink-0 mt-0.5 group-hover:scale-105 transition">
              <ArrowDownToLine className="w-5 h-5" />
            </div>
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-2">
                <span className="text-xs font-bold text-white">
                  Masuk ke System Tray (Tetap Berjalan)
                </span>
                <span className="text-[9px] font-mono uppercase px-1.5 py-0.5 rounded bg-emerald-500/25 text-emerald-300 border border-emerald-400/40">
                  Disarankan
                </span>
              </div>
              <p className="text-[11px] text-slate-300 mt-1 leading-relaxed">
                Jendela ditutup &amp; hilang dari Taskbar, namun Voice Changer, Soundboard, dan Hotkey tetap aktif di System Tray. Klik ikon tray untuk membuka kembali.
              </p>
            </div>
          </button>

          {/* Option 2: Close Total */}
          <button
            type="button"
            onClick={onExitTotal}
            className="w-full text-left bg-[#0D0F12]/90 hover:bg-red-500/15 border border-white/10 hover:border-red-500/45 rounded-xl p-3.5 flex items-start gap-3.5 transition group"
          >
            <div className="w-10 h-10 rounded-xl bg-red-500/15 border border-red-500/35 flex items-center justify-center text-red-400 shrink-0 mt-0.5 group-hover:scale-105 transition">
              <Power className="w-5 h-5" />
            </div>
            <div className="min-w-0 flex-1">
              <div className="text-xs font-bold text-red-300 group-hover:text-red-200">
                Keluar Total (Close App)
              </div>
              <p className="text-[11px] text-slate-400 mt-1 leading-relaxed">
                Menghentikan mesin audio WASAPI, Voice Changer, dan menutup aplikasi sepenuhnya.
              </p>
            </div>
          </button>
        </div>

        {/* Footer */}
        <div className="px-5 py-3 bg-[#0D0F12]/90 border-t border-white/[0.07] flex justify-end">
          <button
            type="button"
            onClick={onCancel}
            className="px-4 py-1.5 rounded-lg text-xs font-semibold text-slate-300 hover:bg-white/10 transition"
          >
            Batal
          </button>
        </div>
      </div>
    </div>
  );
};