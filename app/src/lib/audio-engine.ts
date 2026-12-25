import type { SlotId } from '../types';

export interface TransportSnapshot {
  isPlaying: boolean;
  currentTime: number;
  duration: number;
  activeSlot: SlotId;
  loop: boolean;
  loudnessMatch: boolean;
  slotLabels: Record<SlotId, string | null>;
}

const SLOTS: SlotId[] = ['A', 'B', 'C', 'D'];
const REF_LUFS = -16.0;

function gainForLufs(lufs: number | null | undefined, enabled: boolean): number {
  if (!enabled || lufs === null || lufs === undefined || !Number.isFinite(lufs)) return 1.0;
  const deltaDb = Math.max(-12, Math.min(6, REF_LUFS - lufs));
  return Math.max(0.2, Math.min(1.0, Math.pow(10, deltaDb / 20)));
}

/**
 * Quad-slot synchronized A/B/C/D audio engine with optional LUFS loudness matching.
 */
class MultiSlotAudioEngine {
  private elements: Record<SlotId, HTMLAudioElement>;
  private slotLabels: Record<SlotId, string | null> = { A: null, B: null, C: null, D: null };
  private slotLufs: Record<SlotId, number | null> = { A: null, B: null, C: null, D: null };
  private pendingSeek: Record<SlotId, number | null> = { A: null, B: null, C: null, D: null };
  private activeSlot: SlotId = 'A';
  private loopEnabled = false;
  private loudnessMatch = true;
  private listeners = new Set<(snap: TransportSnapshot) => void>();
  private synthTimer: number | null = null;
  private simTime = 0;
  private simDuration = 30;
  private simPlaying = false;

  constructor() {
    this.elements = {
      A: new Audio(),
      B: new Audio(),
      C: new Audio(),
      D: new Audio(),
    };
    for (const s of SLOTS) {
      const el = this.elements[s];
      el.preload = 'metadata';
      el.addEventListener('loadedmetadata', () => {
        const pending = this.pendingSeek[s];
        if (pending !== null) {
          this.pendingSeek[s] = null;
          try {
            el.currentTime = Math.min(pending, Number.isFinite(el.duration) ? el.duration : pending);
          } catch {
            /* ignore seek failure */
          }
        }
        this.emit();
      });
      el.addEventListener('timeupdate', () => this.emit());
      el.addEventListener('ended', () => {
        if (this.loopEnabled) {
          el.currentTime = 0;
          void el.play().catch(() => {});
        } else {
          this.emit();
        }
      });
    }
  }

  subscribe(fn: (snap: TransportSnapshot) => void): () => void {
    this.listeners.add(fn);
    fn(this.snapshot());
    return () => this.listeners.delete(fn);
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
    const hasSrc = Boolean(el.currentSrc || el.src);
    return {
      isPlaying: hasSrc ? !el.paused : this.simPlaying,
      currentTime: hasSrc ? el.currentTime || 0 : this.simTime,
      duration: hasSrc && Number.isFinite(el.duration) ? el.duration : this.simDuration,
      activeSlot: this.activeSlot,
      loop: this.loopEnabled,
      loudnessMatch: this.loudnessMatch,
      slotLabels: { ...this.slotLabels },
    };
  }

  loadSlot(
    slot: SlotId,
    url: string | null,
    label: string,
    durationFallback: number,
    estimatedLufs?: number | null,
  ) {
    const el = this.elements[slot];
    this.slotLabels[slot] = label;
    this.slotLufs[slot] = estimatedLufs ?? null;
    el.volume = gainForLufs(this.slotLufs[slot], this.loudnessMatch);

    const currentPos = this.snapshot().currentTime;
    const wasPlaying = this.snapshot().isPlaying && this.activeSlot === slot;

    if (url) {
      el.src = url;
      el.load();
      this.pendingSeek[slot] = Math.min(currentPos, durationFallback);
      if (el.readyState >= 1) {
        try {
          el.currentTime = this.pendingSeek[slot]!;
          this.pendingSeek[slot] = null;
        } catch {
          /* wait for loadedmetadata */
        }
      }
    } else {
      el.removeAttribute('src');
      this.pendingSeek[slot] = null;
      this.simDuration = durationFallback;
      this.simTime = Math.min(currentPos, durationFallback);
    }
    if (wasPlaying) {
      void this.play();
    } else {
      this.emit();
    }
  }

  selectSlot(slot: SlotId) {
    if (this.activeSlot === slot) return;
    const wasPlaying = this.snapshot().isPlaying;
    const pos = this.snapshot().currentTime;
    for (const s of SLOTS) this.elements[s].pause();
    this.activeSlot = slot;
    const el = this.activeEl();
    if (el.src) {
      const targetPos = Math.min(pos, Number.isFinite(el.duration) ? el.duration : pos);
      if (el.readyState >= 1) {
        try {
          el.currentTime = targetPos;
          this.pendingSeek[slot] = null;
        } catch {
          this.pendingSeek[slot] = targetPos;
        }
      } else {
        this.pendingSeek[slot] = targetPos;
      }
      if (wasPlaying) void el.play().catch(() => {});
    } else {
      this.simTime = Math.min(pos, this.simDuration);
    }
    this.emit();
  }

  async play() {
    const el = this.activeEl();
    if (el.src) {
      this.stopSimTimer();
      try {
        await el.play();
      } catch {
        // Autoplay or missing local file fallback
      }
      this.emit();
      return;
    }
    this.simPlaying = true;
    this.stopSimTimer();
    this.synthTimer = window.setInterval(() => {
      if (!this.simPlaying) return;
      this.simTime += 0.2;
      if (this.simTime >= this.simDuration) {
        if (this.loopEnabled) this.simTime = 0;
        else {
          this.simTime = 0;
          this.simPlaying = false;
          this.stopSimTimer();
        }
      }
      this.emit();
    }, 200);
    this.emit();
  }

  pause() {
    for (const s of SLOTS) this.elements[s].pause();
    this.simPlaying = false;
    this.stopSimTimer();
    this.emit();
  }

  toggle() {
    if (this.snapshot().isPlaying) this.pause();
    else void this.play();
  }

  seek(timeSec: number) {
    const clamped = Math.max(0, timeSec);
    const el = this.activeEl();
    if (el.src) {
      el.currentTime = Math.min(clamped, Number.isFinite(el.duration) ? el.duration : clamped);
    } else {
      this.simTime = Math.min(clamped, this.simDuration);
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

  private stopSimTimer() {
    if (this.synthTimer !== null) {
      window.clearInterval(this.synthTimer);
      this.synthTimer = null;
    }
  }
}

export const audioEngine = new MultiSlotAudioEngine();
