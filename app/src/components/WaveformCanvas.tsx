import React, { useEffect, useRef, useState } from 'react';

interface WaveformCanvasProps {
  peaksHex: string | null;
  progress?: number; // 0..1
  height?: number;
  highlightRange?: { startRatio: number; lengthRatio: number } | null;
  onSeek?: (ratio: number) => void;
  accentColor?: string;
}

function parsePeaks(hex: string | null, fallbackCount = 64): number[] {
  if (!hex || hex.length < 4) {
    return Array.from({ length: fallbackCount }, (_, i) =>
      Math.max(0.12, Math.abs(Math.sin(i * 0.39) * Math.cos(i * 0.08)) * 0.85 + 0.1),
    );
  }
  const values: number[] = [];
  for (let i = 0; i + 1 < hex.length; i += 2) {
    const byte = parseInt(hex.slice(i, i + 2), 16);
    values.push(Number.isFinite(byte) ? Math.max(0.08, byte / 255) : 0.2);
  }
  return values.length > 0 ? values : [0.3, 0.5, 0.4];
}

export const WaveformCanvas: React.FC<WaveformCanvasProps> = ({
  peaksHex,
  progress = 0,
  height = 46,
  highlightRange = null,
  onSeek,
  accentColor = '#FF5A36',
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [isLight, setIsLight] = useState(
    () => typeof document !== 'undefined' && document.documentElement.dataset.theme === 'light',
  );

  useEffect(() => {
    const root = document.documentElement;
    const sync = () => setIsLight(root.dataset.theme === 'light');
    sync();
    const obs = new MutationObserver(sync);
    obs.observe(root, { attributes: true, attributeFilter: ['data-theme'] });
    return () => obs.disconnect();
  }, []);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    const width = canvas.clientWidth || 360;
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);

    if (highlightRange) {
      const hx = highlightRange.startRatio * width;
      const hw = Math.max(8, highlightRange.lengthRatio * width);
      ctx.fillStyle = 'rgba(255, 90, 54, 0.16)';
      ctx.fillRect(hx, 0, hw, height);
      ctx.strokeStyle = 'rgba(255, 138, 61, 0.85)';
      ctx.lineWidth = 1.5;
      ctx.strokeRect(hx + 0.75, 0.75, hw - 1.5, height - 1.5);
    }

    const peaks = parsePeaks(peaksHex);
    const gap = 2;
    const barW = Math.max(2, (width - gap * (peaks.length - 1)) / peaks.length);
    const mid = height / 2;

    for (let i = 0; i < peaks.length; i++) {
      const ratio = i / peaks.length;
      const x = i * (barW + gap);
      const amp = Math.max(3, peaks[i] * (height - 8));
      const inRange =
        highlightRange &&
        ratio >= highlightRange.startRatio &&
        ratio <= highlightRange.startRatio + highlightRange.lengthRatio;
      const played = ratio <= progress;

      if (played) ctx.fillStyle = accentColor;
      else if (inRange) ctx.fillStyle = 'rgba(255, 138, 61, 0.72)';
      else ctx.fillStyle = isLight ? 'rgba(71, 85, 105, 0.30)' : 'rgba(154, 163, 178, 0.34)';

      ctx.beginPath();
      ctx.roundRect(x, mid - amp / 2, barW, amp, 1.5);
      ctx.fill();
    }

    if (progress > 0 && progress <= 1) {
      const px = progress * width;
      ctx.strokeStyle = isLight ? '#111418' : '#FFFFFF';
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.moveTo(px, 0);
      ctx.lineTo(px, height);
      ctx.stroke();
    }
  }, [peaksHex, progress, height, highlightRange, accentColor, isLight]);

  const handleClick = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!onSeek) return;
    const rect = e.currentTarget.getBoundingClientRect();
    if (rect.width <= 0) return;
    onSeek(Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width)));
  };

  return (
    <canvas
      ref={canvasRef}
      style={{ height }}
      onClick={handleClick}
      className="w-full block rounded cursor-pointer"
    />
  );
};
