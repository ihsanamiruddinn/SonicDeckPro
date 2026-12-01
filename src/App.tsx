// File: SonicDeckPro/src/App.tsx

import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { AlertCircle, Terminal, X } from "lucide-react";
import { HeaderBar } from "./components/HeaderBar";
import { MixerSidebar } from "./components/MixerSidebar";
import { VoiceFxPanel } from "./components/VoiceFxPanel";
import { SoundboardGrid } from "./components/SoundboardGrid";
import { PadEditorModal } from "./components/PadEditorModal";
import { MyInstantsModal } from "./components/MyInstantsModal";
import { AboutModal } from "./components/AboutModal";
import { CloseConfirmModal } from "./components/CloseConfirmModal";
import { useAudioTelemetry } from "./hooks/useAudioTelemetry";
import {
  AudioSystemDevices,
  MixerConfig,
  PlaybackMode,
  SoundPad,
  VoiceFxConfig
} from "./types/audio";

const IS_TAURI = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const DEFAULT_DEVICES: AudioSystemDevices = {
  inputs: [
    {
      id: "default-mic",
      name: "Microphone (Studio USB Condenser)",
      isDefault: true,
      isVirtualDriver: false,
      sampleRate: 48000,
      channels: 2
    }
  ],
  outputs: [
    {
      id: "virtual-sonicdeck",
      name: "SonicDeck Virtual Audio (WDM Fallback)",
      isDefault: false,
      isVirtualDriver: false,
      sampleRate: 48000,
      channels: 2
    },
    {
      id: "default-headphones",
      name: "Headphones (Realtek High Definition Audio)",
      isDefault: true,
      isVirtualDriver: false,
      sampleRate: 48000,
      channels: 2
    }
  ],
  runningApps: [],
  selectedInputId: "default-mic",
  selectedVirtualOutputId: "virtual-sonicdeck",
  selectedMonitorOutputId: "default-headphones",
  selectedLoopbackPid: 0,
  virtualDriverInstalled: false,
  sampleRate: 48000,
  bufferSize: 256,
  estimatedLatencyMs: 5.33
};

function createInitialPads(): SoundPad[] {
  return Array.from({ length: 16 }, (_, slot) => ({
    slot,
    name: "Pad " + (slot + 1),
    filePath: null,
    icon: "volume",
    color: "#10B981",
    gainDb: 0,
    loopEnabled: false,
    trimStart: 0,
    trimEnd: 1,
    hotkey: slot < 4 ? "Ctrl+Numpad" + (slot + 1) : null,
    durationSec: 0,
    waveformPeaks: new Array(28).fill(0.15)
  }));
}

export default function App() {
  const [devices, setDevices] = useState<AudioSystemDevices>(DEFAULT_DEVICES);
  const [mixer, setMixer] = useState<MixerConfig>({
    micGainDb: 0,
    soundboardGainDb: -2,
    loopbackGainDb: -3,
    monitorGainDb: 0,
    micMuted: false,
    soundboardMuted: false,
    loopbackMuted: false,
    monitorMuted: false,
    hearMyself: false,
    monitorSoundboard: true,
    playbackMode: "Overlap"
  });

  const [fx, setFx] = useState<VoiceFxConfig>({
    preset: "Clean",
    fxEnabled: true,
    pitchSemitones: 0,
    formantShift: 0,
    gateThresholdDb: -48,
    highPassHz: 80,
    mixWet: 0,
    effectIntensity: 0.2
  });

  const [pads, setPads] = useState<SoundPad[]>(createInitialPads);
  const [editingPad, setEditingPad] = useState<SoundPad | null>(null);
  const [simulatedSlots, setSimulatedSlots] = useState<number[]>([]);
  const [showDriverModal, setShowDriverModal] = useState(false);
  const [showMyInstantsModal, setShowMyInstantsModal] = useState(false);
  const [showAboutModal, setShowAboutModal] = useState(false);
  const [showCloseModal, setShowCloseModal] = useState(false);
  const [loadingSlot, setLoadingSlot] = useState<number | null>(null);
  const [hoveredSlot, setHoveredSlot] = useState<number | null>(null);
  const [toastError, setToastError] = useState<string | null>(null);
  const [profileHydrated, setProfileHydrated] = useState(false);

  const padsRef = useRef(pads);
  padsRef.current = pads;
  const mixerRef = useRef(mixer);
  mixerRef.current = mixer;
  const hoveredSlotRef = useRef<number | null>(hoveredSlot);
  hoveredSlotRef.current = hoveredSlot;

  const { telemetryFeed, activePads } = useAudioTelemetry(simulatedSlots);

  const showToast = useCallback((msg: string) => {
    setToastError(msg);
    window.setTimeout(() => {
      setToastError((prev) => (prev === msg ? null : prev));
    }, 5000);
  }, []);

  const refreshDevices = useCallback(async () => {
    if (!IS_TAURI) return;
    try {
      const res = await invoke<AudioSystemDevices>("get_audio_devices");
      setDevices(res);
    } catch (err) {
      console.error("Failed to fetch audio devices:", err);
    }
  }, []);

  // Automatically refresh device list when Windows plugs/unplugs audio hardware
  useEffect(() => {
    if (!IS_TAURI || !navigator.mediaDevices?.addEventListener) return;
    const onDeviceChange = () => {
      refreshDevices();
    };
    navigator.mediaDevices.addEventListener("devicechange", onDeviceChange);
    return () => {
      navigator.mediaDevices.removeEventListener("devicechange", onDeviceChange);
    };
  }, [refreshDevices]);

  // Persist user routing, mixer, voice FX, and soundboard pads automatically
  useEffect(() => {
    if (!IS_TAURI || !profileHydrated) return;
    const timer = window.setTimeout(() => {
      invoke("save_app_profile", {
        profile: {
          selectedInputId: devices.selectedInputId,
          selectedVirtualOutputId: devices.selectedVirtualOutputId,
          selectedMonitorOutputId: devices.selectedMonitorOutputId,
          mixer,
          fx,
          pads
        }
      }).catch(console.error);
    }, 350);

    return () => window.clearTimeout(timer);
  }, [
    profileHydrated,
    devices.selectedInputId,
    devices.selectedVirtualOutputId,
    devices.selectedMonitorOutputId,
    mixer,
    fx,
    pads
  ]);
  // Hydrate saved profile & audio devices on startup, then transition from Splashscreen
  useEffect(() => {
    if (!IS_TAURI) {
      setProfileHydrated(true);
      return;
    }

    let cancelled = false;
    const splashStartedAt = performance.now();

    (async () => {
      try {
        const sys = await invoke<AudioSystemDevices>("get_audio_devices");
        const saved = await invoke<{
          selectedInputId: string;
          selectedVirtualOutputId: string;
          selectedMonitorOutputId: string;
          mixer: MixerConfig;
          fx: VoiceFxConfig;
          pads: SoundPad[];
        } | null>("load_app_profile").catch(() => null);

        if (cancelled) return;

        if (saved) {
          const validIn = sys.inputs.some((i) => i.id === saved.selectedInputId)
            ? saved.selectedInputId
            : sys.selectedInputId;
          const validVirt = sys.outputs.some((o) => o.id === saved.selectedVirtualOutputId)
            ? saved.selectedVirtualOutputId
            : sys.selectedVirtualOutputId;
          const validMon = sys.outputs.some((o) => o.id === saved.selectedMonitorOutputId)
            ? saved.selectedMonitorOutputId
            : sys.selectedMonitorOutputId;

          setDevices({
            ...sys,
            selectedInputId: validIn,
            selectedVirtualOutputId: validVirt,
            selectedMonitorOutputId: validMon
          });
          mixerRef.current = saved.mixer;
          setMixer(saved.mixer);
          setFx(saved.fx);
          if (saved.pads && saved.pads.length === 16) {
            setPads(saved.pads);
          }

          await invoke("set_audio_devices", {
            inputId: validIn,
            virtualOutputId: validVirt,
            monitorOutputId: validMon,
            loopbackPid: sys.selectedLoopbackPid
          }).catch(console.error);
          await invoke("update_mixer_state", { config: saved.mixer }).catch(console.error);
          await invoke("set_voice_fx", { config: saved.fx }).catch(console.error);
        } else {
          setDevices(sys);
        }
      } catch (err) {
        console.error("Failed to initialize audio profile:", err);
      } finally {
        if (!cancelled) {
          setProfileHydrated(true);
          const elapsed = performance.now() - splashStartedAt;
          const remainingDelay = Math.max(0, 1250 - elapsed);
          window.setTimeout(() => {
            if (cancelled) return;
            window.requestAnimationFrame(() => {
              window.requestAnimationFrame(() => {
                if (!cancelled) {
                  invoke("close_splashscreen").catch(console.error);
                }
              });
            });
          }, remainingDelay);
        }
      }
    })();

    return () => {
      cancelled = true;
    };
  }, []);

  // Listen for OS/Alt+F4 close requests from Tauri backend to show Close vs Tray modal
  useEffect(() => {
    if (!IS_TAURI) return;
    let unlisten: (() => void) | undefined;

    listen("request-close-dialog", () => {
      setShowCloseModal(true);
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(console.error);

    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const handleMinimizeToTray = useCallback(async () => {
    setShowCloseModal(false);
    if (IS_TAURI) {
      await invoke("minimize_to_tray").catch(console.error);
    }
  }, []);

  const handleExitTotal = useCallback(async () => {
    setShowCloseModal(false);
    if (IS_TAURI) {
      await invoke("exit_app").catch(console.error);
    } else {
      window.close();
    }
  }, []);

  const handleLoadAudioFile = useCallback(
    async (slot: number, providedPath?: string) => {
      let selectedPath = providedPath;

      if (!selectedPath) {
        if (!IS_TAURI) {
          showToast("File picker hanya tersedia saat berjalan di aplikasi desktop Tauri.");
          return;
        }
        try {
          const chosen = await open({
            multiple: false,
            title: `Pilih File Audio untuk Pad #${slot + 1}`,
            filters: [
              {
                name: "Audio & Video Files",
                extensions: ["mp3", "wav", "ogg", "flac", "m4a", "aac", "wma", "mp4", "webm"]
              }
            ]
          });
          if (!chosen) return;
          selectedPath = Array.isArray(chosen) ? chosen[0] : chosen;
        } catch (err) {
          showToast("Gagal membuka file picker: " + String(err));
          return;
        }
      }

      if (!selectedPath) return;

      const fileName =
        selectedPath.split(/[\\/]/).pop()?.replace(/\.[^/.]+$/, "") || "Pad " + (slot + 1);

      if (IS_TAURI) {
        setLoadingSlot(slot);
        try {
          const loadedMeta = await invoke<{
            durationSec: number;
            waveformPeaks: number[];
          }>("load_pad_audio", { slot, filePath: selectedPath });

          const existingPad = padsRef.current.find((p) => p.slot === slot);
          const updatedPad: SoundPad = {
            ...(existingPad ?? {
              slot,
              icon: "volume",
              color: "#10B981",
              gainDb: 0,
              loopEnabled: false,
              hotkey: null
            }),
            name: fileName,
            filePath: selectedPath!,
            durationSec: loadedMeta.durationSec,
            waveformPeaks: loadedMeta.waveformPeaks,
            trimStart: 0,
            trimEnd: 1
          };

          setPads((prev) => prev.map((p) => (p.slot === slot ? updatedPad : p)));
          setEditingPad((prev) => (prev && prev.slot === slot ? updatedPad : prev));
          await invoke("update_pad_metadata", { pad: updatedPad }).catch(console.error);
        } catch (err) {
          showToast('Gagal memuat audio "' + fileName + '": ' + String(err));
        } finally {
          setLoadingSlot((prev) => (prev === slot ? null : prev));
        }
      } else {
        setPads((prev) =>
          prev.map((p) =>
            p.slot === slot
              ? {
                  ...p,
                  name: fileName,
                  filePath: selectedPath!,
                  durationSec: 2.4,
                  waveformPeaks: Array.from({ length: 28 }, (_, i) =>
                    Math.max(0.15, Math.abs(Math.sin(i * 0.45 + slot)))
                  )
                }
              : p
          )
        );
      }
    },
    [showToast]
  );

  // Native Tauri v2 OS File Drag-and-Drop listener
  useEffect(() => {
    if (!IS_TAURI) return;
    let unlisten: (() => void) | undefined;

    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "over") {
          const pos = event.payload.position;
          const el = document.elementFromPoint(pos.x, pos.y);
          const padEl = el?.closest("[data-pad-slot]") as HTMLElement | null;
          if (padEl) {
            const slotNum = Number(padEl.getAttribute("data-pad-slot"));
            if (!Number.isNaN(slotNum)) {
              setHoveredSlot(slotNum);
              return;
            }
          }
          setHoveredSlot(null);
        } else if (event.payload.type === "drop") {
          const paths = event.payload.paths;
          const target =
            hoveredSlotRef.current ??
            padsRef.current.find((p) => !p.filePath)?.slot ??
            0;
          setHoveredSlot(null);
          if (paths && paths.length > 0) {
            handleLoadAudioFile(target, paths[0]);
          }
        } else if (event.payload.type === "leave") {
          setHoveredSlot(null);
        }
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(console.error);

    return () => {
      if (unlisten) unlisten();
    };
  }, [handleLoadAudioFile]);

  const handleDeviceSelection = useCallback(
    async (
      inputId: string,
      virtualOutId: string,
      monitorOutId: string,
      loopbackPid: number
    ) => {
      setDevices((prev) => ({
        ...prev,
        selectedInputId: inputId,
        selectedVirtualOutputId: virtualOutId,
        selectedMonitorOutputId: monitorOutId,
        selectedLoopbackPid: loopbackPid
      }));

      if (IS_TAURI) {
        try {
          await invoke("set_audio_devices", {
            inputId,
            virtualOutputId: virtualOutId,
            monitorOutputId: monitorOutId,
            loopbackPid
          });
          // Re-sync current mixer & hear_myself flags immediately after WASAPI stream rebuild
          await invoke("update_mixer_state", { config: mixerRef.current });
        } catch (err) {
          console.error("Device routing error:", err);
        }
      }
    },
    []
  );

  const handleMixerChange = useCallback(async (patch: Partial<MixerConfig>) => {
    const next = { ...mixerRef.current, ...patch };
    mixerRef.current = next;
    setMixer(next);
    if (IS_TAURI) {
      await invoke("update_mixer_state", { config: next }).catch(console.error);
    }
  }, []);

  const handleFxChange = async (patch: Partial<VoiceFxConfig>) => {
    const next = { ...fx, ...patch };
    setFx(next);
    if (IS_TAURI) {
      await invoke("set_voice_fx", { config: next }).catch(console.error);
    }
  };

  const handleTriggerPad = async (slot: number) => {
    if (IS_TAURI) {
      await invoke("trigger_pad", { slot }).catch((err) => showToast(String(err)));
    } else {
      setSimulatedSlots((prev) =>
        mixer.playbackMode === "Single" ? [slot] : Array.from(new Set([...prev, slot]))
      );
      setTimeout(() => {
        setSimulatedSlots((prev) => prev.filter((s) => s !== slot));
      }, 1800);
    }
  };

  const handleStopPad = async (slot: number) => {
    if (IS_TAURI) {
      await invoke("stop_pad", { slot }).catch(console.error);
    } else {
      setSimulatedSlots((prev) => prev.filter((s) => s !== slot));
    }
  };

  const handlePanicStop = async () => {
    if (IS_TAURI) {
      await invoke("stop_all_pads").catch(console.error);
    } else {
      setSimulatedSlots([]);
    }
  };

  const handleSavePad = async (updated: SoundPad) => {
    setPads((prev) => prev.map((p) => (p.slot === updated.slot ? updated : p)));
    if (IS_TAURI) {
      await invoke("update_pad_metadata", { pad: updated }).catch(console.error);
    }
  };

  const handlePadGainChange = useCallback(async (slot: number, gainDb: number) => {
    const existing = padsRef.current.find((p) => p.slot === slot);
    if (!existing) return;
    const updated: SoundPad = { ...existing, gainDb };
    setPads((prev) => prev.map((p) => (p.slot === slot ? updated : p)));
    if (IS_TAURI) {
      await invoke("update_pad_metadata", { pad: updated }).catch(console.error);
    }
  }, []);

  const handleClearPad = async (slot: number) => {
    const cleared: SoundPad = {
      slot,
      name: "Pad " + (slot + 1),
      filePath: null,
      icon: "volume",
      color: "#10B981",
      gainDb: 0,
      loopEnabled: false,
      trimStart: 0,
      trimEnd: 1,
      hotkey: null,
      durationSec: 0,
      waveformPeaks: new Array(28).fill(0.15)
    };
    setPads((prev) => prev.map((p) => (p.slot === slot ? cleared : p)));
    if (IS_TAURI) {
      await invoke("clear_pad", { slot }).catch(console.error);
    }
  };

  const handleMyInstantAssigned = async (
    slot: number,
    title: string,
    filePath: string,
    color: string,
    durationSec: number,
    waveformPeaks: number[]
  ) => {
    const existing = pads.find((p) => p.slot === slot);
    const updated: SoundPad = {
      ...(existing ?? {
        slot,
        icon: "sparkles",
        gainDb: 0,
        loopEnabled: false,
        hotkey: null
      }),
      name: title,
      filePath,
      color,
      durationSec,
      waveformPeaks,
      trimStart: 0,
      trimEnd: 1
    };
    setPads((prev) => prev.map((p) => (p.slot === slot ? updated : p)));
    if (IS_TAURI) {
      await invoke("update_pad_metadata", { pad: updated }).catch(console.error);
    }
  };

  const handleTogglePlaybackMode = (playbackMode: PlaybackMode) => {
    handleMixerChange({ playbackMode });
  };

  useEffect(() => {
    if (editingPad || showMyInstantsModal || showAboutModal || showCloseModal) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.repeat) return;
      const target = e.target as HTMLElement | null;
      if (target && ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName)) return;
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
      const combo = parts.join("+");

      const matched = pads.find((p) => p.hotkey === combo && p.filePath);
      if (matched) {
        e.preventDefault();
        if (!IS_TAURI) {
          handleTriggerPad(matched.slot);
        }
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [pads, editingPad, showMyInstantsModal, showAboutModal, showCloseModal]);

  return (
    <div className="h-screen w-screen flex flex-col bg-[#0D0F12] text-slate-100 studio-grid-bg overflow-hidden">
      <HeaderBar
        devices={devices}
        telemetryFeed={telemetryFeed}
        onSelectInput={(id) =>
          handleDeviceSelection(
            id,
            devices.selectedVirtualOutputId,
            devices.selectedMonitorOutputId,
            devices.selectedLoopbackPid
          )
        }
        onSelectVirtualOutput={(id) =>
          handleDeviceSelection(
            devices.selectedInputId,
            id,
            devices.selectedMonitorOutputId,
            devices.selectedLoopbackPid
          )
        }
        onSelectMonitorOutput={(id) =>
          handleDeviceSelection(
            devices.selectedInputId,
            devices.selectedVirtualOutputId,
            id,
            devices.selectedLoopbackPid
          )
        }
        onSelectLoopbackPid={(pid) =>
          handleDeviceSelection(
            devices.selectedInputId,
            devices.selectedVirtualOutputId,
            devices.selectedMonitorOutputId,
            pid
          )
        }
        onRefreshDevices={refreshDevices}
        onPanicStop={handlePanicStop}
        onOpenDriverGuide={() => setShowDriverModal(true)}
        onOpenAbout={() => setShowAboutModal(true)}
        onRequestClose={() => setShowCloseModal(true)}
      />

      <div className="flex-1 flex min-h-0 overflow-hidden">
        <MixerSidebar
          mixer={mixer}
          telemetryFeed={telemetryFeed}
          onChangeMixer={handleMixerChange}
        />

        <main className="flex-1 p-4 flex flex-col gap-4 min-h-0 overflow-y-auto">
          <VoiceFxPanel fx={fx} onUpdateFx={handleFxChange} />

          <SoundboardGrid
            pads={pads}
            playbackMode={mixer.playbackMode}
            activePads={activePads}
            loadingSlot={loadingSlot}
            hoveredSlot={hoveredSlot}
            onHoverSlot={setHoveredSlot}
            onTriggerPad={handleTriggerPad}
            onStopPad={handleStopPad}
            onEditPad={setEditingPad}
            onLoadAudioFile={handleLoadAudioFile}
            onChangePadGain={handlePadGainChange}
            onTogglePlaybackMode={handleTogglePlaybackMode}
            onOpenMyInstants={() => setShowMyInstantsModal(true)}
          />
        </main>
      </div>

      {/* Error Notification Toast */}
      {toastError && (
        <div className="fixed bottom-4 right-4 z-50 max-w-md bg-[#1E1418] border border-red-500/50 text-red-200 px-4 py-3 rounded-xl shadow-2xl flex items-start gap-2.5 text-xs">
          <AlertCircle className="w-4 h-4 text-red-400 shrink-0 mt-0.5" />
          <span className="flex-1 leading-relaxed">{toastError}</span>
          <button
            onClick={() => setToastError(null)}
            className="text-red-400 hover:text-white"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}

      <PadEditorModal
        pad={editingPad}
        onClose={() => setEditingPad(null)}
        onSave={handleSavePad}
        onBrowseAudio={(slot) => handleLoadAudioFile(slot)}
        onClearPad={handleClearPad}
        onTestPad={handleTriggerPad}
        onLiveGainChange={handlePadGainChange}
      />

      <MyInstantsModal
        open={showMyInstantsModal}
        pads={pads}
        onClose={() => setShowMyInstantsModal(false)}
        onAssigned={handleMyInstantAssigned}
      />

      <AboutModal
        open={showAboutModal}
        onClose={() => setShowAboutModal(false)}
      />

      <CloseConfirmModal
        open={showCloseModal}
        onCancel={() => setShowCloseModal(false)}
        onMinimizeToTray={handleMinimizeToTray}
        onExitTotal={handleExitTotal}
      />

      {showDriverModal && (
        <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
          <div className="glass-panel w-full max-w-xl rounded-2xl border border-amber-500/30 p-5 space-y-4">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2 text-amber-300 font-bold text-sm">
                <Terminal className="w-4 h-4" />
                SonicDeck Virtual Audio Driver (Windows WDM SysVAD)
              </div>
              <button
                onClick={() => setShowDriverModal(false)}
                className="p-1 rounded hover:bg-white/10 text-slate-400"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <p className="text-xs text-slate-300 leading-relaxed">
              SonicDeck Pro includes a standalone WDM Virtual Audio Driver in{" "}
              <code className="text-emerald-400 font-mono">driver/</code> that exposes{" "}
              <strong className="text-white">Microphone (SonicDeck Virtual Audio)</strong>{" "}
              directly to Discord, OBS Studio, Zoom, and games without third-party virtual cables.
            </p>
            <div className="bg-[#0D0F12] border border-white/10 rounded-xl p-3 font-mono text-[11px] text-emerald-300 space-y-1">
              <div># Run PowerShell as Administrator inside SonicDeckPro\driver\:</div>
              <div className="text-cyan-300">.\build_and_install_driver.ps1</div>
            </div>
            <div className="flex justify-end gap-2">
              <button
                onClick={() => {
                  refreshDevices();
                  setShowDriverModal(false);
                }}
                className="px-4 py-1.5 rounded-lg text-xs font-bold bg-gradient-to-r from-emerald-500 to-cyan-500 text-slate-950"
              >
                Rescan Driver Endpoint
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}