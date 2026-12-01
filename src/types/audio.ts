// File: SonicDeckPro/src/types/audio.ts

export interface AudioDeviceInfo {
  id: string;
  name: string;
  isDefault: boolean;
  isVirtualDriver: boolean;
  sampleRate: number;
  channels: number;
}

export interface RunningAppInfo {
  pid: number;
  name: string;
  title: string;
  iconDataUrl?: string | null;
}

export interface AudioSystemDevices {
  inputs: AudioDeviceInfo[];
  outputs: AudioDeviceInfo[];
  runningApps: RunningAppInfo[];
  selectedInputId: string;
  selectedVirtualOutputId: string;
  selectedMonitorOutputId: string;
  selectedLoopbackPid: number;
  virtualDriverInstalled: boolean;
  sampleRate: number;
  bufferSize: number;
  estimatedLatencyMs: number;
}

export type VoicePresetId =
  | "Clean"
  | "Female"
  | "DeepBass"
  | "Chipmunk"
  | "WalkieTalkie"
  | "CaveEcho"
  | "Robot";

export interface VoiceFxConfig {
  preset: VoicePresetId;
  fxEnabled: boolean;
  pitchSemitones: number;
  formantShift: number;
  gateThresholdDb: number;
  highPassHz: number;
  mixWet: number;
  effectIntensity: number;
}

export type PlaybackMode = "Overlap" | "Single";

export interface MixerConfig {
  micGainDb: number;
  soundboardGainDb: number;
  loopbackGainDb: number;
  monitorGainDb: number;
  micMuted: boolean;
  soundboardMuted: boolean;
  loopbackMuted: boolean;
  monitorMuted: boolean;
  hearMyself: boolean;
  monitorSoundboard: boolean;
  playbackMode: PlaybackMode;
}

export interface SoundPad {
  slot: number;
  name: string;
  filePath: string | null;
  icon: string;
  color: string;
  gainDb: number;
  loopEnabled: boolean;
  trimStart: number;
  trimEnd: number;
  hotkey: string | null;
  durationSec: number;
  waveformPeaks: number[];
}

export interface MyInstantItem {
  id: string;
  title: string;
  mp3Url: string;
  color: string;
}

export interface ChannelMeter {
  peakLeftDb: number;
  peakRightDb: number;
  rmsDb: number;
  clipping: boolean;
}

export interface ActiveVoiceProgress {
  slot: number;
  progress: number;
}

export interface AudioTelemetry {
  mic: ChannelMeter;
  soundboard: ChannelMeter;
  loopback: ChannelMeter;
  virtualBus: ChannelMeter;
  monitorBus: ChannelMeter;
  gateOpen: boolean;
  limiterActive: boolean;
  cpuLoadPercent: number;
  waveformSamples: number[];
  spectrumBins: number[];
  activePads: ActiveVoiceProgress[];
}