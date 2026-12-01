// File: SonicDeckPro/src/hooks/useAudioTelemetry.ts

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { ActiveVoiceProgress, AudioTelemetry, ChannelMeter } from "../types/audio";

const INITIAL_METER: ChannelMeter = {
  peakLeftDb: -60,
  peakRightDb: -60,
  rmsDb: -60,
  clipping: false
};

export const INITIAL_TELEMETRY: AudioTelemetry = {
  mic: { ...INITIAL_METER },
  soundboard: { ...INITIAL_METER },
  loopback: { ...INITIAL_METER },
  virtualBus: { ...INITIAL_METER },
  monitorBus: { ...INITIAL_METER },
  gateOpen: false,
  limiterActive: false,
  cpuLoadPercent: 0.3,
  waveformSamples: new Array(48).fill(0),
  spectrumBins: new Array(20).fill(0.03),
  activePads: []
};

export type TelemetryListener = (telemetry: AudioTelemetry) => void;

export interface TelemetryFeed {
  latestRef: React.MutableRefObject<AudioTelemetry>;
  subscribe: (listener: TelemetryListener) => () => void;
}

const IS_TAURI = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export function useAudioTelemetry(simulatedActiveSlots: number[]): {
  telemetryFeed: TelemetryFeed;
  activePads: ActiveVoiceProgress[];
} {
  const latestRef = useRef<AudioTelemetry>(INITIAL_TELEMETRY);
  const listenersRef = useRef<Set<TelemetryListener>>(new Set());
  const [activePads, setActivePads] = useState<ActiveVoiceProgress[]>([]);
  const phaseRef = useRef(0);

  const publish = useCallback((next: AudioTelemetry) => {
    latestRef.current = next;
    listenersRef.current.forEach((fn) => fn(next));

    // Only trigger React state update when active soundboard pads actually change
    setActivePads((prev) => {
      if (prev.length === 0 && next.activePads.length === 0) return prev;
      if (
        prev.length === next.activePads.length &&
        prev.every(
          (item, idx) =>
            item.slot === next.activePads[idx].slot &&
            Math.abs(item.progress - next.activePads[idx].progress) < 0.02
        )
      ) {
        return prev;
      }
      return next.activePads;
    });
  }, []);

  const subscribe = useCallback((listener: TelemetryListener) => {
    listenersRef.current.add(listener);
    listener(latestRef.current);
    return () => {
      listenersRef.current.delete(listener);
    };
  }, []);

  const telemetryFeed = useMemo<TelemetryFeed>(
    () => ({ latestRef, subscribe }),
    [subscribe]
  );

  useEffect(() => {
    if (IS_TAURI) {
      let unlisten: (() => void) | undefined;
      listen<AudioTelemetry>("audio-telemetry", (event) => {
        publish(event.payload);
      }).then((fn) => {
        unlisten = fn;
      });
      return () => {
        if (unlisten) unlisten();
      };
    }

    const interval = window.setInterval(() => {
      phaseRef.current += 0.18;
      const t = phaseRef.current;
      const hasActivePad = simulatedActiveSlots.length > 0;
      const padEnergy = hasActivePad ? 0.55 + 0.25 * Math.sin(t * 3.1) : 0.0;
      const micEnergy = 0.08 + 0.05 * Math.abs(Math.sin(t * 0.7));
      const totalEnergy = Math.min(0.95, micEnergy + padEnergy);

      const waveformSamples = Array.from({ length: 48 }, (_, i) => {
        const env = Math.sin((i / 48) * Math.PI);
        return env * totalEnergy * Math.sin(i * 0.45 + t * 2.5);
      });

      const spectrumBins = Array.from({ length: 20 }, (_, i) => {
        const decay = Math.exp(-i * 0.09);
        return Math.min(
          1,
          Math.max(0.03, totalEnergy * decay * (0.65 + 0.35 * Math.sin(t * 2 + i * 0.5)))
        );
      });

      const toDb = (lin: number) =>
        lin <= 0.001 ? -60 : Math.max(-60, Math.min(0, 20 * Math.log10(lin)));

      publish({
        mic: {
          peakLeftDb: toDb(micEnergy),
          peakRightDb: toDb(micEnergy * 0.96),
          rmsDb: toDb(micEnergy * 0.7),
          clipping: false
        },
        soundboard: {
          peakLeftDb: toDb(padEnergy),
          peakRightDb: toDb(padEnergy * 0.98),
          rmsDb: toDb(padEnergy * 0.75),
          clipping: false
        },
        loopback: { ...INITIAL_METER },
        virtualBus: {
          peakLeftDb: toDb(totalEnergy),
          peakRightDb: toDb(totalEnergy * 0.97),
          rmsDb: toDb(totalEnergy * 0.72),
          clipping: false
        },
        monitorBus: {
          peakLeftDb: toDb(padEnergy * 0.9),
          peakRightDb: toDb(padEnergy * 0.9),
          rmsDb: toDb(padEnergy * 0.65),
          clipping: false
        },
        gateOpen: micEnergy > 0.1,
        limiterActive: totalEnergy > 0.88,
        cpuLoadPercent: hasActivePad ? 1.4 : 0.4,
        waveformSamples,
        spectrumBins,
        activePads: simulatedActiveSlots.map((slot) => ({
          slot,
          progress: (Math.sin(t) + 1) * 0.5
        }))
      });
    }, 50);

    return () => window.clearInterval(interval);
  }, [simulatedActiveSlots, publish]);

  return { telemetryFeed, activePads };
}