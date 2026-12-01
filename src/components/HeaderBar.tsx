// File: SonicDeckPro/src/components/HeaderBar.tsx

import React, { useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Activity,
  AlertTriangle,
  AppWindow,
  Check,
  CheckCircle2,
  ChevronDown,
  Cpu,
  Headphones,
  Info,
  Mic,
  Minus,
  Radio,
  RefreshCw,
  Square,
  X
} from "lucide-react";
import { TelemetryFeed } from "../hooks/useAudioTelemetry";
import { AudioSystemDevices, AudioTelemetry } from "../types/audio";

const IS_TAURI = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

interface HeaderBarProps {
  devices: AudioSystemDevices;
  telemetryFeed: TelemetryFeed;
  onSelectInput: (id: string) => void;
  onSelectVirtualOutput: (id: string) => void;
  onSelectMonitorOutput: (id: string) => void;
  onSelectLoopbackPid: (pid: number) => void;
  onRefreshDevices: () => void;
  onPanicStop: () => void;
  onOpenDriverGuide: () => void;
  onOpenAbout: () => void;
  onRequestClose: () => void;
}

export const HeaderBar: React.FC<HeaderBarProps> = ({
  devices,
  telemetryFeed,
  onSelectInput,
  onSelectVirtualOutput,
  onSelectMonitorOutput,
  onSelectLoopbackPid,
  onRefreshDevices,
  onPanicStop,
  onOpenDriverGuide,
  onOpenAbout,
  onRequestClose
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const cpuTextRef = useRef<HTMLSpanElement | null>(null);
  const appDropdownRef = useRef<HTMLDivElement | null>(null);
  const [isMaximized, setIsMaximized] = useState(false);
  const [appMenuOpen, setAppMenuOpen] = useState(false);

  useEffect(() => {
    if (!IS_TAURI) return;
    const win = getCurrentWindow();
    win.isMaximized().then(setIsMaximized).catch(() => {});
  }, []);

  useEffect(() => {
    if (!appMenuOpen) return;
    const handleOutsideClick = (e: MouseEvent) => {
      if (appDropdownRef.current && !appDropdownRef.current.contains(e.target as Node)) {
        setAppMenuOpen(false);
      }
    };
    const handleEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") setAppMenuOpen(false);
    };
    document.addEventListener("mousedown", handleOutsideClick);
    document.addEventListener("keydown", handleEsc);
    return () => {
      document.removeEventListener("mousedown", handleOutsideClick);
      document.removeEventListener("keydown", handleEsc);
    };
  }, [appMenuOpen]);

  const selectedApp = devices.runningApps.find(
    (app) => app.pid === devices.selectedLoopbackPid
  );

  const handleMinimize = async () => {
    if (!IS_TAURI) return;
    await getCurrentWindow().minimize().catch(console.error);
  };

  const handleToggleMaximize = async () => {
    if (!IS_TAURI) return;
    const win = getCurrentWindow();
    await win.toggleMaximize().catch(console.error);
    const max = await win.isMaximized().catch(() => false);
    setIsMaximized(max);
  };

  const handleClose = () => {
    onRequestClose();
  };

  const handleTitlebarMouseDown = async (e: React.MouseEvent<HTMLDivElement>) => {
    if (!IS_TAURI || e.button !== 0) return;
    const target = e.target as HTMLElement;
    if (target.closest("button, select, input, a, [data-no-drag]")) return;
    if (e.detail === 2) {
      await handleToggleMaximize();
      return;
    }
    await getCurrentWindow().startDragging().catch(console.error);
  };

  useEffect(() => {
    const drawTelemetry = (telemetry: AudioTelemetry) => {
      if (cpuTextRef.current) {
        cpuTextRef.current.textContent = `DSP ${telemetry.cpuLoadPercent.toFixed(1)}%`;
      }

      const canvas = canvasRef.current;
      if (!canvas) return;
      const ctx = canvas.getContext("2d");
      if (!ctx) return;

      const w = canvas.width;
      const h = canvas.height;
      ctx.clearRect(0, 0, w, h);

      ctx.strokeStyle = "rgba(255,255,255,0.06)";
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(0, h / 2);
      ctx.lineTo(w, h / 2);
      ctx.stroke();

      const bins = telemetry.spectrumBins;
      if (bins.length > 0) {
        const barW = w / bins.length;
        ctx.fillStyle = "rgba(6, 182, 212, 0.24)";
        bins.forEach((val, idx) => {
          const barH = Math.max(2, val * (h - 4));
          ctx.fillRect(idx * barW + 1, h - barH, barW - 2, barH);
        });
      }

      const samples = telemetry.waveformSamples;
      if (samples.length > 1) {
        ctx.strokeStyle = "#10B981";
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        samples.forEach((s, i) => {
          const x = (i / (samples.length - 1)) * w;
          const y = h / 2 - s * (h * 0.42);
          if (i === 0) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        });
        ctx.stroke();
      }
    };

    return telemetryFeed.subscribe(drawTelemetry);
  }, [telemetryFeed]);

  return (
    <header className="glass-panel border-b border-white/[0.08] flex flex-col z-30 select-none">
      {/* Top Integrated Studio Titlebar (Draggable) + Native Window Controls */}
      <div
        data-tauri-drag-region
        onMouseDown={handleTitlebarMouseDown}
        className="h-10 bg-[#090B0E]/95 border-b border-white/[0.06] pl-4 pr-1 flex items-center justify-between gap-4 cursor-grab active:cursor-grabbing"
      >
        {/* Left: Brand Identity & Real-Time Engine Status */}
        <div data-tauri-drag-region className="flex items-center gap-3 pointer-events-none">
          <div className="relative flex items-center justify-center w-6 h-6 rounded-lg bg-gradient-to-br from-emerald-500/25 to-cyan-500/25 border border-emerald-500/45 shadow-glow-emerald">
            <Activity className="w-3.5 h-3.5 text-emerald-400" />
            <span className="absolute -top-0.5 -right-0.5 w-2 h-2 rounded-full bg-emerald-400 animate-pulse" />
          </div>

          <div className="flex items-center gap-2">
            <span className="text-xs font-extrabold tracking-wider text-white">
              SONICDECK <span className="text-emerald-400">PRO</span>
            </span>
            <span className="text-[9px] font-mono uppercase tracking-wider px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-300 border border-emerald-500/30">
              48KHZ / 32F
            </span>
          </div>

          <div className="hidden sm:flex items-center gap-2 text-[10px] font-mono text-slate-400 pl-2 border-l border-white/10">
            <span>LATENCY {devices.estimatedLatencyMs.toFixed(1)}ms</span>
            <span className="text-slate-600">•</span>
            <span className="inline-flex items-center gap-1 text-cyan-300/90">
              <Cpu className="w-3 h-3 text-cyan-400" />
              <span ref={cpuTextRef}>DSP 0.3%</span>
            </span>
          </div>
        </div>

        {/* Center-Right: Live Mini Oscilloscope + Window Caption Controls */}
        <div className="flex items-center gap-2">
          <div className="hidden lg:flex items-center bg-[#0D0F12] border border-white/[0.07] rounded-md px-1.5 py-0.5 mr-2">
            <canvas ref={canvasRef} width={132} height={22} className="block" />
          </div>

          {/* Windows Caption Buttons (Minimize / Maximize / Close) */}
          <div className="flex items-center h-9">
            <button
              type="button"
              onClick={onOpenAbout}
              title="About SonicDeck Pro & Developer"
              className="px-2.5 h-8 rounded-md flex items-center justify-center gap-1.5 text-slate-400 hover:text-emerald-300 hover:bg-white/[0.08] transition mr-1"
            >
              <Info className="w-3.5 h-3.5" />
              <span className="hidden md:inline text-[11px] font-semibold">About</span>
            </button>

            <button
              type="button"
              onClick={handleMinimize}
              title="Minimize"
              className="w-10 h-8 rounded-md flex items-center justify-center text-slate-400 hover:text-white hover:bg-white/[0.08] transition"
            >
              <Minus className="w-3.5 h-3.5" />
            </button>

            <button
              type="button"
              onClick={handleToggleMaximize}
              title={isMaximized ? "Restore Down" : "Maximize"}
              className="w-10 h-8 rounded-md flex items-center justify-center text-slate-400 hover:text-white hover:bg-white/[0.08] transition"
            >
              {isMaximized ? (
                <div className="relative w-3 h-3">
                  <span className="absolute top-0 right-0 w-2 h-2 border border-current rounded-[1px]" />
                  <span className="absolute bottom-0 left-0 w-2 h-2 border border-current bg-[#090B0E] rounded-[1px]" />
                </div>
              ) : (
                <Square className="w-3 h-3" />
              )}
            </button>

            <button
              type="button"
              onClick={handleClose}
              title="Close SonicDeck Pro"
              className="w-10 h-8 rounded-md flex items-center justify-center text-slate-400 hover:text-white hover:bg-red-500/85 transition"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>
      </div>

      {/* Sub-Header: Single-Row Aligned 4-Channel Audio Routing & Global Panic Controls */}
      <div className="px-4 py-2.5 flex items-center gap-2.5">
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-2.5 flex-1 min-w-0">
          {/* 1. Hardware Mic Input */}
          <div className="bg-[#0D0F12]/90 border border-white/[0.07] hover:border-white/15 rounded-xl px-3 py-1.5 transition">
            <label className="flex items-center gap-1.5 text-[10px] font-bold uppercase tracking-wider text-slate-400 mb-0.5">
              <Mic className="w-3 h-3 text-emerald-400 shrink-0" />
              Mic Input
            </label>
            <select
              value={devices.selectedInputId}
              onFocus={onRefreshDevices}
              onChange={(e) => onSelectInput(e.target.value)}
              className="w-full bg-transparent text-xs text-slate-100 font-medium focus:outline-none truncate cursor-pointer"
            >
              {devices.inputs.map((dev) => (
                <option key={dev.id} value={dev.id} className="bg-[#161A20] text-slate-100">
                  {dev.name}
                </option>
              ))}
            </select>
          </div>

          {/* 2. Virtual Mic Bus 1 */}
          <div className="bg-[#0D0F12]/90 border border-white/[0.07] hover:border-white/15 rounded-xl px-3 py-1.5 transition">
            <div className="flex items-center justify-between gap-1 mb-0.5">
              <label className="flex items-center gap-1.5 text-[10px] font-bold uppercase tracking-wider text-slate-400 truncate">
                <Radio className="w-3 h-3 text-cyan-400 shrink-0" />
                Virtual Bus 1
              </label>
              {devices.virtualDriverInstalled ? (
                <span className="inline-flex items-center gap-1 text-[9px] font-mono text-emerald-400 shrink-0">
                  <CheckCircle2 className="w-2.5 h-2.5" /> WDM Active
                </span>
              ) : (
                <button
                  type="button"
                  onClick={onOpenDriverGuide}
                  className="inline-flex items-center gap-1 text-[9px] font-mono text-amber-400 hover:underline shrink-0"
                >
                  <AlertTriangle className="w-2.5 h-2.5" /> Setup Driver
                </button>
              )}
            </div>
            <select
              value={devices.selectedVirtualOutputId}
              onFocus={onRefreshDevices}
              onChange={(e) => onSelectVirtualOutput(e.target.value)}
              className="w-full bg-transparent text-xs text-slate-100 font-medium focus:outline-none truncate cursor-pointer"
            >
              {devices.outputs.map((dev) => (
                <option key={dev.id} value={dev.id} className="bg-[#161A20] text-slate-100">
                  {dev.name}
                </option>
              ))}
            </select>
          </div>

          {/* 3. Headphone Monitor Bus 2 */}
          <div className="bg-[#0D0F12]/90 border border-white/[0.07] hover:border-white/15 rounded-xl px-3 py-1.5 transition">
            <label className="flex items-center gap-1.5 text-[10px] font-bold uppercase tracking-wider text-slate-400 mb-0.5">
              <Headphones className="w-3 h-3 text-emerald-400 shrink-0" />
              Monitor Output
            </label>
            <select
              value={devices.selectedMonitorOutputId}
              onFocus={onRefreshDevices}
              onChange={(e) => onSelectMonitorOutput(e.target.value)}
              className="w-full bg-transparent text-xs text-slate-100 font-medium focus:outline-none truncate cursor-pointer"
            >
              {devices.outputs.map((dev) => (
                <option key={dev.id} value={dev.id} className="bg-[#161A20] text-slate-100">
                  {dev.name}
                </option>
              ))}
            </select>
          </div>

          {/* 4. Audio App Capture (Custom Dropdown with Real Windows Application Icons) */}
          <div
            ref={appDropdownRef}
            className="relative bg-[#0D0F12]/90 border border-white/[0.07] hover:border-white/15 rounded-xl px-3 py-1.5 transition"
          >
            <label
              title="Pilih aplikasi (Chrome, Spotify, Game) yang audionya ingin dikirim ke mic virtual"
              className="flex items-center gap-1.5 text-[10px] font-bold uppercase tracking-wider text-slate-400 mb-0.5"
            >
              <AppWindow className="w-3 h-3 text-amber-400 shrink-0" />
              Audio App
            </label>

            <button
              type="button"
              onClick={() => {
                const nextOpen = !appMenuOpen;
                setAppMenuOpen(nextOpen);
                if (nextOpen) onRefreshDevices();
              }}
              className="w-full flex items-center justify-between gap-2 text-left text-xs text-slate-100 font-medium focus:outline-none cursor-pointer"
            >
              <div className="flex items-center gap-2 min-w-0">
                {selectedApp ? (
                  <>
                    {selectedApp.iconDataUrl ? (
                      <img
                        src={selectedApp.iconDataUrl}
                        alt=""
                        className="w-4 h-4 rounded-[3px] shrink-0 object-contain"
                      />
                    ) : (
                      <AppWindow className="w-3.5 h-3.5 text-amber-400 shrink-0" />
                    )}
                    <span className="truncate">
                      {selectedApp.title}{" "}
                      <span className="text-slate-400">({selectedApp.name})</span>
                    </span>
                  </>
                ) : (
                  <span className="text-slate-300 truncate">-- Off (Pilih Aplikasi) --</span>
                )}
              </div>
              <ChevronDown
                className={`w-3.5 h-3.5 text-slate-400 shrink-0 transition-transform ${
                  appMenuOpen ? "rotate-180" : ""
                }`}
              />
            </button>

            {appMenuOpen && (
              <div className="absolute left-0 right-0 top-[calc(100%+6px)] z-50 bg-[#14181F] border border-white/15 rounded-xl shadow-2xl py-1 max-h-64 overflow-y-auto">
                <button
                  type="button"
                  onClick={() => {
                    onSelectLoopbackPid(0);
                    setAppMenuOpen(false);
                  }}
                  className={`w-full px-3 py-2 text-left text-xs flex items-center justify-between gap-2 transition ${
                    devices.selectedLoopbackPid === 0
                      ? "bg-emerald-500/15 text-emerald-300 font-semibold"
                      : "text-slate-300 hover:bg-white/[0.07]"
                  }`}
                >
                  <div className="flex items-center gap-2 min-w-0">
                    <span className="w-4 h-4 rounded bg-white/[0.06] flex items-center justify-center text-[10px] text-slate-400 shrink-0">
                      ×
                    </span>
                    <span className="truncate">-- Off (Pilih Aplikasi) --</span>
                  </div>
                  {devices.selectedLoopbackPid === 0 && (
                    <Check className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                  )}
                </button>

                {devices.runningApps.map((app) => {
                  const isSelected = app.pid === devices.selectedLoopbackPid;
                  return (
                    <button
                      key={app.pid}
                      type="button"
                      onClick={() => {
                        onSelectLoopbackPid(app.pid);
                        setAppMenuOpen(false);
                      }}
                      className={`w-full px-3 py-2 text-left text-xs flex items-center justify-between gap-2 transition ${
                        isSelected
                          ? "bg-emerald-500/15 text-emerald-300 font-semibold"
                          : "text-slate-100 hover:bg-white/[0.08]"
                      }`}
                    >
                      <div className="flex items-center gap-2 min-w-0">
                        {app.iconDataUrl ? (
                          <img
                            src={app.iconDataUrl}
                            alt=""
                            className="w-4 h-4 rounded-[3px] shrink-0 object-contain"
                          />
                        ) : (
                          <AppWindow className="w-4 h-4 text-amber-400 shrink-0" />
                        )}
                        <div className="min-w-0 flex-1">
                          <div className="truncate leading-tight">{app.title}</div>
                          <div className="text-[10px] font-mono text-slate-400 truncate">
                            {app.name}
                          </div>
                        </div>
                      </div>
                      {isSelected && (
                        <Check className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                      )}
                    </button>
                  );
                })}
              </div>
            )}
          </div>
        </div>

        {/* Refresh Devices & Panic Stop Buttons */}
        <div className="flex items-center gap-2 shrink-0">
          <button
            type="button"
            onClick={onRefreshDevices}
            title="Scan ulang perangkat audio & daftar aplikasi yang berjalan"
            className="p-2.5 rounded-xl bg-white/[0.04] hover:bg-white/[0.09] border border-white/[0.08] text-slate-300 transition"
          >
            <RefreshCw className="w-4 h-4" />
          </button>

          <button
            type="button"
            onClick={onPanicStop}
            className="inline-flex items-center gap-2 px-3.5 py-2.5 rounded-xl bg-red-500/15 hover:bg-red-500/25 border border-red-500/40 text-red-300 text-xs font-bold tracking-wide transition active:scale-95"
          >
            <Square className="w-3.5 h-3.5 fill-current" />
            PANIC STOP
          </button>
        </div>
      </div>
    </header>
  );
};