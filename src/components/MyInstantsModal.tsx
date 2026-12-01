// File: SonicDeckPro/src/components/MyInstantsModal.tsx

import React, { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Download,
  Globe,
  Loader2,
  Play,
  Search,
  Sparkles,
  Square,
  X
} from "lucide-react";
import { MyInstantItem, SoundPad } from "../types/audio";

interface MyInstantsModalProps {
  open: boolean;
  pads: SoundPad[];
  onClose: () => void;
  onAssigned: (
    slot: number,
    title: string,
    filePath: string,
    color: string,
    durationSec: number,
    waveformPeaks: number[]
  ) => void;
}

export const MyInstantsModal: React.FC<MyInstantsModalProps> = ({
  open,
  pads,
  onClose,
  onAssigned
}) => {
  const [query, setQuery] = useState("");
  const [items, setItems] = useState<MyInstantItem[]>([]);
  const [loading, setLoading] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [previewId, setPreviewId] = useState<string | null>(null);
  const [downloadingId, setDownloadingId] = useState<string | null>(null);
  const [targetSlot, setTargetSlot] = useState<number>(() => {
    const firstEmpty = pads.find((p) => !p.filePath);
    return firstEmpty ? firstEmpty.slot : 0;
  });

  const audioRef = useRef<HTMLAudioElement | null>(null);

  useEffect(() => {
    if (!open) {
      if (audioRef.current) {
        audioRef.current.pause();
        audioRef.current = null;
      }
      setPreviewId(null);
      return;
    }

    const firstEmpty = pads.find((p) => !p.filePath);
    if (firstEmpty) setTargetSlot(firstEmpty.slot);
    fetchSounds("");
  }, [open]);

  const fetchSounds = async (searchQuery: string) => {
    setLoading(true);
    setErrorMsg(null);
    try {
      const results = await invoke<MyInstantItem[]>("search_myinstants", {
        query: searchQuery
      });
      setItems(results);
      if (results.length === 0) {
        setErrorMsg("Tidak ada suara ditemukan di MyInstants untuk kata kunci tersebut.");
      }
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setLoading(false);
    }
  };

  const handleSearchSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    fetchSounds(query);
  };

  const handleTogglePreview = (item: MyInstantItem) => {
    if (previewId === item.id) {
      if (audioRef.current) {
        audioRef.current.pause();
        audioRef.current = null;
      }
      setPreviewId(null);
      return;
    }

    if (audioRef.current) {
      audioRef.current.pause();
    }

    const audio = new Audio(item.mp3Url);
    audioRef.current = audio;
    setPreviewId(item.id);
    audio.onended = () => setPreviewId(null);
    audio.onerror = () => {
      setPreviewId(null);
      setErrorMsg('Gagal memutar preview "' + item.title + '"');
    };
    audio.play().catch(() => setPreviewId(null));
  };

  const handleAssignToPad = async (item: MyInstantItem) => {
    setDownloadingId(item.id);
    setErrorMsg(null);
    try {
      const [savedPath, meta] = await invoke<
        [string, { durationSec: number; waveformPeaks: number[] }]
      >("download_and_assign_myinstant", {
        slot: targetSlot,
        title: item.title,
        mp3Url: item.mp3Url
      });

      onAssigned(
        targetSlot,
        item.title,
        savedPath,
        item.color,
        meta.durationSec,
        meta.waveformPeaks
      );
      onClose();
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setDownloadingId(null);
    }
  };

  if (!open) return null;

  return (
    <div className="fixed inset-0 z-50 bg-black/80 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="glass-panel w-full max-w-3xl rounded-2xl border border-white/10 shadow-2xl flex flex-col max-h-[85vh] overflow-hidden">
        {/* Header */}
        <div className="px-5 py-4 border-b border-white/[0.07] flex items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="w-8 h-8 rounded-lg bg-cyan-500/20 border border-cyan-500/40 flex items-center justify-center text-cyan-300">
              <Globe className="w-4 h-4" />
            </div>
            <div>
              <h3 className="text-sm font-bold text-white flex items-center gap-2">
                MyInstants Indonesia Online Soundboard
                <span className="text-[10px] font-mono px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-300 border border-emerald-500/30">
                  myinstants.com/en/index/id
                </span>
              </h3>
              <p className="text-[11px] text-slate-400">
                Cari meme & efek suara viral Indonesia, dengarkan preview, lalu pasang langsung ke pad
              </p>
            </div>
          </div>

          <button
            onClick={onClose}
            className="p-1.5 rounded-lg hover:bg-white/10 text-slate-400 hover:text-white"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Search & Target Slot Bar */}
        <div className="p-4 border-b border-white/[0.07] bg-[#0D0F12]/70 flex flex-wrap items-center gap-3">
          <form onSubmit={handleSearchSubmit} className="flex-1 min-w-[220px] flex gap-2">
            <div className="relative flex-1">
              <Search className="w-4 h-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" />
              <input
                type="text"
                placeholder="Cari suara (misal: hidup jokowi, kaget, bruh, anime, MLBB)..."
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                className="w-full bg-[#161A20] border border-white/10 rounded-xl pl-9 pr-3 py-2 text-xs text-white placeholder:text-slate-500 focus:outline-none focus:border-emerald-500"
              />
            </div>
            <button
              type="submit"
              disabled={loading}
              className="px-4 py-2 rounded-xl text-xs font-bold bg-gradient-to-r from-emerald-500 to-cyan-500 text-slate-950 hover:opacity-95 disabled:opacity-50"
            >
              {loading ? "Mencari..." : "Cari"}
            </button>
            {query && (
              <button
                type="button"
                onClick={() => {
                  setQuery("");
                  fetchSounds("");
                }}
                className="px-3 py-2 rounded-xl text-xs font-semibold bg-white/[0.06] hover:bg-white/10 text-slate-300"
              >
                Trending ID
              </button>
            )}
          </form>

          {/* Target Pad Selector */}
          <div className="flex items-center gap-2 bg-[#161A20] border border-white/10 rounded-xl px-3 py-1.5">
            <Sparkles className="w-3.5 h-3.5 text-emerald-400" />
            <span className="text-[11px] text-slate-400">Pasang ke:</span>
            <select
              value={targetSlot}
              onChange={(e) => setTargetSlot(Number(e.target.value))}
              className="bg-transparent text-xs font-semibold text-white focus:outline-none cursor-pointer"
            >
              {pads.map((p) => (
                <option key={p.slot} value={p.slot} className="bg-[#161A20] text-white">
                  Pad #{String(p.slot + 1).padStart(2, "0")} ({p.filePath ? p.name : "Kosong"})
                </option>
              ))}
            </select>
          </div>
        </div>

        {/* Results Grid */}
        <div className="p-4 flex-1 overflow-y-auto">
          {errorMsg && (
            <div className="mb-3 px-3.5 py-2.5 rounded-xl bg-red-500/15 border border-red-500/40 text-xs text-red-300">
              {errorMsg}
            </div>
          )}

          {loading ? (
            <div className="py-16 flex flex-col items-center justify-center text-slate-400 gap-2.5">
              <Loader2 className="w-7 h-7 animate-spin text-emerald-400" />
              <span className="text-xs">Memuat daftar suara dari MyInstants Indonesia...</span>
            </div>
          ) : (
            <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 gap-2.5">
              {items.map((item) => {
                const isPreviewing = previewId === item.id;
                const isAssigning = downloadingId === item.id;

                return (
                  <div
                    key={item.id}
                    className="bg-[#0D0F12]/90 border border-white/[0.08] hover:border-white/20 rounded-xl p-3 flex flex-col justify-between gap-2.5"
                  >
                    <div className="flex items-start gap-2.5">
                      <span
                        className="w-3 h-3 rounded-full shrink-0 mt-1"
                        style={{ backgroundColor: item.color }}
                      />
                      <div className="text-xs font-semibold text-slate-100 line-clamp-2 leading-snug">
                        {item.title}
                      </div>
                    </div>

                    <div className="flex items-center gap-1.5 pt-1">
                      <button
                        type="button"
                        onClick={() => handleTogglePreview(item)}
                        className={`px-2.5 py-1.5 rounded-lg text-[11px] font-semibold inline-flex items-center gap-1 border transition ${
                          isPreviewing
                            ? "bg-amber-500/20 border-amber-400 text-amber-300"
                            : "bg-white/[0.05] hover:bg-white/10 border-white/10 text-slate-300"
                        }`}
                      >
                        {isPreviewing ? (
                          <>
                            <Square className="w-3 h-3 fill-current" /> Stop
                          </>
                        ) : (
                          <>
                            <Play className="w-3 h-3 fill-current" /> Preview
                          </>
                        )}
                      </button>

                      <button
                        type="button"
                        disabled={Boolean(downloadingId)}
                        onClick={() => handleAssignToPad(item)}
                        className="flex-1 py-1.5 px-2.5 rounded-lg text-[11px] font-bold bg-emerald-500/20 hover:bg-emerald-500/30 border border-emerald-500/40 text-emerald-300 inline-flex items-center justify-center gap-1.5 transition disabled:opacity-50"
                      >
                        {isAssigning ? (
                          <>
                            <Loader2 className="w-3 h-3 animate-spin" /> Memuat...
                          </>
                        ) : (
                          <>
                            <Download className="w-3 h-3" /> Pasang ke #{targetSlot + 1}
                          </>
                        )}
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};