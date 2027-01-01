import type { SlotId } from '../types';

export interface TransportSnapshot {
  isPlaying: boolean;
  currentTime: number;
  duration: number;
  activeSlot: SlotId;
  loop: boolean;
  loudnessMatch: boolean;
  hasAudio: boolean;
  activeUrl: string | null;
  error: string | null;
  slotLabels: Record<SlotId, string | null>;
}

type AudioListener = (snap: TransportSnapshot) => void;

const globalAudioState = globalThis as typeof globalThis & {
  __lsAudioListeners?: Set<AudioListener>;
  __lsAudioElements?: HTMLAudioElement[];
  __lsAudioRafId?: number | null;
};

const SLOTS: SlotId[] = ['A', 'B', 'C', 'D'];
const REF_LUFS = -16.0;

function gainForLufs(lufs: number | null | undefined, enabled: boolean): number {
  if (!enabled || lufs === null || lufs === undefined || !Number.isFinite(lufs)) return 1.0;
  const deltaDb = Math.max(-12, Math.min(6, REF_LUFS - lufs));
  return Math.max(0.2, Math.min(1.0, Math.pow(10, deltaDb / 20)));
}

/**
 * Quad-slot synchronized A/B/C/D audio engine with optional LUFS loudness matching.
 * Uses native <audio> lifecycle events + requestAnimationFrame for smooth playhead updates
 * and a globalThis bridge so Vite HMR never splits listeners or leaks playing elements.
 */
class MultiSlotAudioEngine {
  private elements: Record<SlotId, HTMLAudioElement>;
  private slotUrls: Record<SlotId, string | null> = { A: null, B: null, C: null, D: null };
  private slotLabels: Record<SlotId, string | null> = { A: null, B: null, C: null, D: null };
  private slotLufs: Record<SlotId, number | null> = { A: null, B: null, C: null, D: null };
  private slotDurations: Record<SlotId, number> = { A: 0, B: 0, C: 0, D: 0 };
  private pendingSeek: Record<SlotId, number | null> = { A: null, B: null, C: null, D: null };
  private activeSlot: SlotId = 'A';
  private loopEnabled = false;
  private loudnessMatch = true;
  private playIntent = false;
  private playToken = 0;
  private rafId: number | null = null;
  private lastRafEmitTs = 0;
  private lastError: string | null = null;
  private listeners: Set<AudioListener>;

  constructor() {
    if (
      globalAudioState.__lsAudioRafId !== null &&
      globalAudioState.__lsAudioRafId !== undefined &&
      typeof window !== 'undefined'
    ) {
      window.cancelAnimationFrame(globalAudioState.__lsAudioRafId);
      globalAudioState.__lsAudioRafId = null;
    }
    if (globalAudioState.__lsAudioElements) {
      for (const oldEl of globalAudioState.__lsAudioElements) {
        try {
          oldEl.pause();
        } catch {
          /* ignore */
        }
      }
    }

    this.listeners = globalAudioState.__lsAudioListeners ?? new Set<AudioListener>();
    globalAudioState.__lsAudioListeners = this.listeners;

    this.elements = {
      A: new Audio(),
      B: new Audio(),
      C: new Audio(),
      D: new Audio(),
    };
    globalAudioState.__lsAudioElements = SLOTS.map((s) => this.elements[s]);

    for (const s of SLOTS) {
      const el = this.elements[s];
      el.preload = 'metadata';

      const onReady = () => {
        if (Number.isFinite(el.duration) && el.duration > 0) {
          this.slotDurations[s] = el.duration;
        }
        if (this.activeSlot === s) this.lastError = null;
        this.applyPendingSeek(s);
        if (this.activeSlot === s) this.emit();
      };

      el.addEventListener('loadedmetadata', onReady);
      el.addEventListener('durationchange', onReady);
      el.addEventListener('canplay', onReady);

      el.addEventListener('play', () => {
        if (this.activeSlot !== s) return;
        this.playIntent = true;
        this.startProgressLoop();
        this.emit();
      });

      el.addEventListener('playing', () => {
        if (this.activeSlot !== s) return;
        this.playIntent = true;
        this.applyPendingSeek(s);
        if (el.currentTime > 0) {
          this.pendingSeek[s] = null;
        }
        this.startProgressLoop();
        this.emit();
      });

      el.addEventListener('pause', () => {
        if (this.activeSlot !== s || !el.paused) return;
        this.playIntent = false;
        this.stopProgressLoop();
        this.emit();
      });

      el.addEventListener('seeking', () => {
        if (this.activeSlot === s) this.emit();
      });

      el.addEventListener('seeked', () => {
        if (this.activeSlot === s) this.emit();
      });

      el.addEventListener('timeupdate', () => {
        if (this.activeSlot !== s) return;
        this.applyPendingSeek(s);
        if (el.currentTime > 0) {
          this.pendingSeek[s] = null;
        }
        this.emit();
      });

      el.addEventListener('error', () => {
        if (this.activeSlot === s && (el.currentSrc || el.src)) {
          this.playIntent = false;
          this.stopProgressLoop();
          this.lastError = 'Audio could not be loaded or decoded.';
          this.emit();
        }
      });

      el.addEventListener('ended', () => {
        if (this.activeSlot !== s) return;
        if (this.loopEnabled) {
          this.pendingSeek[s] = null;
          try {
            el.currentTime = 0;
          } catch {
            /* ignore */
          }
          const token = ++this.playToken;
          this.playIntent = true;
          this.startProgressLoop();
          void el.play().catch((err) => {
            if (token !== this.playToken) return;
            this.playIntent = false;
            this.stopProgressLoop();
            this.lastError = err instanceof Error ? err.message : 'Playback failed.';
            this.emit();
          });
        } else {
          this.playIntent = false;
          this.stopProgressLoop();
          this.emit();
        }
      });
    }

    this.emit();
  }

  private applyPendingSeek(s: SlotId) {
    const pending = this.pendingSeek[s];
    if (pending === null) return;
    const el = this.elements[s];
    if (el.readyState < 1) return;
    const maxDur =
      Number.isFinite(el.duration) && el.duration > 0 ? el.duration : this.slotDurations[s];
    const target = maxDur > 0 ? Math.max(0, Math.min(pending, maxDur)) : Math.max(0, pending);
    this.pendingSeek[s] = null;
    try {
      el.currentTime = target;
    } catch {
      /* ignore seek failure before media is seekable */
    }
  }

  private pauseAllKnownElements() {
    for (const s of SLOTS) {
      try {
        this.elements[s].pause();
      } catch {
        /* ignore */
      }
    }
    if (globalAudioState.__lsAudioElements) {
      for (const el of globalAudioState.__lsAudioElements) {
        try {
          el.pause();
        } catch {
          /* ignore */
        }
      }
    }
  }

  private startProgressLoop() {
    if (this.rafId !== null || typeof window === 'undefined') return;
    this.lastRafEmitTs = 0;
    const tick = (ts: number) => {
      const el = this.activeEl();
      if (!this.playIntent && el.paused) {
        this.rafId = null;
        globalAudioState.__lsAudioRafId = null;
        return;
      }
      if (ts - this.lastRafEmitTs >= 32) {
        this.lastRafEmitTs = ts;
        this.emit();
      }
      this.rafId = window.requestAnimationFrame(tick);
      globalAudioState.__lsAudioRafId = this.rafId;
    };
    this.rafId = window.requestAnimationFrame(tick);
    globalAudioState.__lsAudioRafId = this.rafId;
  }

  private stopProgressLoop() {
    if (this.rafId !== null && typeof window !== 'undefined') {
      window.cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
    if (
      globalAudioState.__lsAudioRafId !== null &&
      globalAudioState.__lsAudioRafId !== undefined &&
      typeof window !== 'undefined'
    ) {
      window.cancelAnimationFrame(globalAudioState.__lsAudioRafId);
      globalAudioState.__lsAudioRafId = null;
    }
  }

  subscribe(fn: AudioListener): () => void {
    this.listeners.add(fn);
    fn(this.snapshot());
    return () => {
      this.listeners.delete(fn);
    };
  }

  private activeEl() {
    return this.elements[this.activeSlot];
  }

  private applyVolumes() {
    for (const s of SLOTS) {
      this.elements[s].volume = gainForLufs(this.slotLufs[s], this.loudnessMatch);
    }
  }

  private emit() {
    const snap = this.snapshot();
    for (const fn of this.listeners) fn(snap);
  }

  snapshot(): TransportSnapshot {
    const el = this.activeEl();
    const hasSrc = Boolean(el.currentSrc || el.src || this.slotUrls[this.activeSlot]);
    const rawDur = hasSrc && Number.isFinite(el.duration) && el.duration > 0 ? el.duration : 0;
    const duration = rawDur > 0 ? rawDur : hasSrc ? this.slotDurations[this.activeSlot] : 0;
    const isPlaying = hasSrc && (!el.paused || this.playIntent);
    const pending = this.pendingSeek[this.activeSlot];
    const elTime = Number.isFinite(el.currentTime) ? el.currentTime : 0;
    const rawTime = hasSrc ? (elTime > 0 ? elTime : pending !== null ? pending : 0) : 0;
    const currentTime =
      duration > 0 ? Math.max(0, Math.min(rawTime, duration)) : Math.max(0, rawTime);

    return {
      isPlaying,
      currentTime,
      duration,
      activeSlot: this.activeSlot,
      loop: this.loopEnabled,
      loudnessMatch: this.loudnessMatch,
      hasAudio: hasSrc,
      activeUrl: this.slotUrls[this.activeSlot],
      error: this.lastError,
      slotLabels: { ...this.slotLabels },
    };
  }

  clearAllSlots() {
    this.playToken += 1;
    this.playIntent = false;
    this.stopProgressLoop();
    this.pauseAllKnownElements();
    this.lastError = null;
    for (const s of SLOTS) {
      const el = this.elements[s];
      el.removeAttribute('src');
      el.load();
      this.slotUrls[s] = null;
      this.slotLabels[s] = null;
      this.slotLufs[s] = null;
      this.slotDurations[s] = 0;
      this.pendingSeek[s] = null;
    }
    this.activeSlot = 'A';
    this.emit();
  }

  releasePreview(slot: SlotId, url: string | null) {
    if (!url || this.slotUrls[slot] !== url) return;
    if (this.activeSlot === slot) this.pause();
    this.loadSlot(slot, null, '', 0);
    this.lastError = null;
    this.emit();
  }

  loadSlot(
    slot: SlotId,
    url: string | null,
    label: string,
    durationFallback: number,
    estimatedLufs?: number | null,
  ) {
    const el = this.elements[slot];
    const safeFallback =
      Number.isFinite(durationFallback) && durationFallback > 0 ? durationFallback : 0;
    const sameUrl = Boolean(url) && this.slotUrls[slot] === url && Boolean(el.currentSrc || el.src);

    this.slotUrls[slot] = url;
    this.slotLabels[slot] = url ? label : null;
    this.slotLufs[slot] = estimatedLufs ?? null;
    this.lastError = null;
    el.volume = gainForLufs(this.slotLufs[slot], this.loudnessMatch);

    if (sameUrl) {
      if (this.slotDurations[slot] <= 0 && safeFallback > 0) {
        this.slotDurations[slot] = safeFallback;
      }
      this.emit();
      return;
    }

    const wasPlaying = this.activeSlot === slot && (!el.paused || this.playIntent);
    if (this.activeSlot === slot) this.playToken += 1;
    this.slotDurations[slot] = safeFallback;
    this.pendingSeek[slot] = null;

    if (url) {
      el.src = url;
      el.load();
    } else {
      el.pause();
      el.removeAttribute('src');
      el.load();
      if (this.activeSlot === slot) {
        this.playIntent = false;
        this.stopProgressLoop();
      }
      this.lastError = 'No playable local audio URL for this track.';
    }

    if (wasPlaying && url) {
      void this.play();
    } else {
      this.emit();
    }
  }

  selectSlot(slot: SlotId) {
    if (this.activeSlot === slot) return;
    const prevEl = this.activeEl();
    const wasPlaying = !prevEl.paused || this.playIntent;
    const pos = this.snapshot().currentTime;

    this.playToken += 1;
    this.playIntent = false;
    this.stopProgressLoop();
    this.pauseAllKnownElements();

    this.activeSlot = slot;
    this.lastError = null;
    const el = this.activeEl();
    const url = this.slotUrls[slot];

    if (url && !el.src) {
      el.src = url;
    }

    if (url || el.src || el.currentSrc) {
      const maxDur =
        Number.isFinite(el.duration) && el.duration > 0 ? el.duration : this.slotDurations[slot];
      const targetPos = maxDur > 0 ? Math.max(0, Math.min(pos, maxDur)) : Math.max(0, pos);
      if (el.readyState >= 1) {
        this.pendingSeek[slot] = null;
        try {
          el.currentTime = targetPos;
        } catch {
          this.pendingSeek[slot] = targetPos > 0 ? targetPos : null;
        }
      } else {
        this.pendingSeek[slot] = targetPos > 0 ? targetPos : null;
      }
      if (wasPlaying) {
        void this.play();
        return;
      }
    }
    this.emit();
  }

  async play() {
    const slot = this.activeSlot;
    const el = this.elements[slot];
    const url = this.slotUrls[slot];
    if (!el.src && url) {
      el.src = url;
    }
    if (!el.src && !el.currentSrc) {
      this.playIntent = false;
      this.stopProgressLoop();
      this.emit();
      return;
    }

    // loadSlot/selectSlot may already have resumed this element synchronously.
    if (this.playIntent && !el.paused && !el.ended) return;
    const token = ++this.playToken;
    this.lastError = null;
    this.playIntent = true;
    this.startProgressLoop();
    this.emit();

    try {
      await el.play();
      // The same element may now be playing a newer URL. Only the current
      // request owns playback. pause(), stop() and slot changes pause directly.
      if (token !== this.playToken || this.activeSlot !== slot) return;
      this.playIntent = true;
      this.startProgressLoop();
      this.emit();
    } catch (err) {
      if (token !== this.playToken) return;
      this.playIntent = false;
      this.stopProgressLoop();
      this.lastError = err instanceof Error ? err.message : 'Playback failed.';
      this.emit();
    }
  }

  pause() {
    this.playToken += 1;
    this.playIntent = false;
    this.stopProgressLoop();
    this.pauseAllKnownElements();
    this.emit();
  }

  stop() {
    this.playToken += 1;
    this.playIntent = false;
    this.stopProgressLoop();
    this.pauseAllKnownElements();
    for (const s of SLOTS) {
      const el = this.elements[s];
      this.pendingSeek[s] = null;
      if (el.src || el.currentSrc) {
        try {
          el.currentTime = 0;
        } catch {
          /* ignore seek before metadata */
        }
      }
    }
    this.emit();
  }

  toggle() {
    if (this.snapshot().isPlaying) this.pause();
    else void this.play();
  }

  seek(timeSec: number) {
    const slot = this.activeSlot;
    const el = this.elements[slot];
    const url = this.slotUrls[slot];
    if (!el.src && !el.currentSrc && !url) return;
    if (!el.src && url) {
      el.src = url;
    }
    const maxDur =
      Number.isFinite(el.duration) && el.duration > 0 ? el.duration : this.slotDurations[slot];
    const target = maxDur > 0 ? Math.max(0, Math.min(timeSec, maxDur)) : Math.max(0, timeSec);
    if (el.readyState >= 1) {
      this.pendingSeek[slot] = null;
      try {
        el.currentTime = target;
      } catch {
        this.pendingSeek[slot] = target > 0 ? target : null;
      }
    } else {
      this.pendingSeek[slot] = target > 0 ? target : null;
    }
    this.emit();
  }

  toggleLoop() {
    this.loopEnabled = !this.loopEnabled;
    this.emit();
  }

  toggleLoudnessMatch() {
    this.loudnessMatch = !this.loudnessMatch;
    this.applyVolumes();
    this.emit();
  }
}

export const audioEngine = new MultiSlotAudioEngine();
