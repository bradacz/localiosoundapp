import React, { useEffect, useRef, useState } from 'react';

export type WaveformStyle = 'proq' | 'ribbon' | 'osc' | 'dual' | 'hairline';

export const WAVEFORM_STYLE_OPTIONS: {
  id: WaveformStyle;
  shortLabel: { cs: string; en: string };
  title: { cs: string; en: string };
}[] = [
  {
    id: 'proq',
    shortLabel: { cs: 'Horizon', en: 'Horizon' },
    title: {
      cs: 'A · FabFilter EQ Horizon (spodní křivka + gradient)',
      en: 'A · FabFilter EQ Horizon (bottom curve + gradient)',
    },
  },
  {
    id: 'ribbon',
    shortLabel: { cs: 'Ribbon', en: 'Ribbon' },
    title: {
      cs: 'B · EQ Ribbon (hladká symetrická linka + záře)',
      en: 'B · EQ Ribbon (smooth mirrored curve + glow)',
    },
  },
  {
    id: 'osc',
    shortLabel: { cs: 'Osc', en: 'Osc' },
    title: {
      cs: 'C · Precision Oscilloscope (jedna ostrá tenká linie)',
      en: 'C · Precision Oscilloscope (single crisp thin line)',
    },
  },
  {
    id: 'dual',
    shortLabel: { cs: 'Dual EQ', en: 'Dual EQ' },
    title: {
      cs: 'D · Dual-Band EQ (dvě tenké linky: energie + detaily)',
      en: 'D · Dual-Band EQ (two thin lines: energy + detail)',
    },
  },
  {
    id: 'hairline',
    shortLabel: { cs: 'Jehly', en: 'Hairline' },
    title: {
      cs: 'E · Micro-Hairline (1px EQ čárky + horní křivka)',
      en: 'E · Micro-Hairline (1px EQ needles + top curve)',
    },
  },
];

interface WaveformCanvasProps {
  peaksHex: string | null;
  progress?: number; // 0..1
  height?: number;
  highlightRange?: { startRatio: number; lengthRatio: number } | null;
  onSeek?: (ratio: number) => void;
  accentColor?: string;
  variant?: 'default' | 'imported' | 'voice';
  styleMode?: WaveformStyle;
}

interface Point {
  x: number;
  y: number;
}

function parsePeaks(hex: string | null): number[] {
  if (!hex || hex.length < 4) {
    return [];
  }
  const values: number[] = [];
  for (let i = 0; i + 1 < hex.length; i += 2) {
    const byte = parseInt(hex.slice(i, i + 2), 16);
    values.push(Number.isFinite(byte) ? Math.max(0.06, Math.min(1, byte / 255)) : 0.06);
  }
  return values;
}

function deriveDetailPeaks(peaks: number[]): number[] {
  const n = peaks.length;
  return peaks.map((v, i) => {
    const prev = peaks[Math.max(0, i - 1)];
    const next = peaks[Math.min(n - 1, i + 1)];
    const delta = Math.abs(v - (prev + next) * 0.5);
    const shimmer = 0.52 + 0.48 * Math.min(1, delta * 3.2 + 0.18 * Math.abs(Math.sin(i * 1.15 + 0.6)));
    return Math.max(0.05, Math.min(1, v * shimmer));
  });
}

function traceSmoothPath(ctx: CanvasRenderingContext2D, pts: Point[], moveToFirst = true) {
  if (pts.length < 2) return;
  if (moveToFirst) {
    ctx.beginPath();
    ctx.moveTo(pts[0].x, pts[0].y);
  }
  for (let i = 0; i < pts.length - 1; i++) {
    const p0 = pts[Math.max(0, i - 1)];
    const p1 = pts[i];
    const p2 = pts[i + 1];
    const p3 = pts[Math.min(pts.length - 1, i + 2)];
    const cp1x = p1.x + (p2.x - p0.x) / 6;
    const cp1y = p1.y + (p2.y - p0.y) / 6;
    const cp2x = p2.x - (p3.x - p1.x) / 6;
    const cp2y = p2.y - (p3.y - p1.y) / 6;
    ctx.bezierCurveTo(cp1x, cp1y, cp2x, cp2y, p2.x, p2.y);
  }
}

function traceRibbonPolygon(ctx: CanvasRenderingContext2D, topPts: Point[], botPts: Point[]) {
  if (topPts.length < 2 || botPts.length < 2) return;
  traceSmoothPath(ctx, topPts, true);
  const lastBot = botPts[botPts.length - 1];
  ctx.lineTo(lastBot.x, lastBot.y);
  const revBot = [...botPts].reverse();
  traceSmoothPath(ctx, revBot, false);
  ctx.closePath();
}

export const WaveformCanvas: React.FC<WaveformCanvasProps> = ({
  peaksHex,
  progress = 0,
  height = 46,
  highlightRange = null,
  onSeek,
  accentColor = '#FF5A36',
  variant = 'default',
  styleMode = 'ribbon',
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [hoverRatio, setHoverRatio] = useState<number | null>(null);
  const [widthPx, setWidthPx] = useState(0);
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
    setWidthPx(canvas.clientWidth || 360);
    if (typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        const w = Math.round(entry.contentRect.width);
        if (w > 0) setWidthPx(w);
      }
    });
    ro.observe(canvas);
    return () => ro.disconnect();
  }, []);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    const width = widthPx || canvas.clientWidth || 360;
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);

    const mid = height / 2;
    const baseY = height - 4;
    const isImported = variant === 'imported';
    const isVoice = variant === 'voice';
    const primary = isVoice
      ? isLight
        ? '#0F766E'
        : '#14B8A6'
      : isImported
        ? isLight
          ? '#0284C7'
          : '#38BDF8'
        : accentColor;
    const primaryAlt = isVoice
      ? isLight
        ? '#0D9488'
        : '#2DD4BF'
      : isImported
        ? isLight
          ? '#4F46E5'
          : '#818CF8'
        : '#FF8A3D';
    const secondaryLine = isVoice
      ? isLight
        ? '#0284C7'
        : '#38BDF8'
      : isImported
        ? isLight
          ? '#059669'
          : '#34D399'
        : isLight
          ? '#0284C7'
          : '#38BDF8';
    const coreFill = isVoice
      ? isLight
        ? 'rgba(15, 118, 110, 0.14)'
        : 'rgba(20, 184, 166, 0.18)'
      : isImported
        ? isLight
          ? 'rgba(2, 132, 199, 0.14)'
          : 'rgba(56, 189, 248, 0.16)'
        : isLight
          ? 'rgba(255, 90, 54, 0.14)'
        : 'rgba(255, 90, 54, 0.16)';
    const proqFillTop = isImported
      ? isLight
        ? 'rgba(2, 132, 199, 0.30)'
        : 'rgba(56, 189, 248, 0.32)'
      : isLight
        ? 'rgba(255, 90, 54, 0.28)'
        : 'rgba(255, 90, 54, 0.34)';
    const proqFillBot = isImported ? 'rgba(56, 189, 248, 0.01)' : 'rgba(255, 90, 54, 0.01)';
    const bottomLine = isImported
      ? isLight
        ? 'rgba(79, 70, 229, 0.45)'
        : 'rgba(129, 140, 248, 0.55)'
      : isLight
        ? 'rgba(234, 88, 12, 0.48)'
        : 'rgba(255, 138, 61, 0.55)';
    const needlePlayed = isImported
      ? isLight
        ? 'rgba(2, 132, 199, 0.52)'
        : 'rgba(56, 189, 248, 0.58)'
      : isLight
        ? 'rgba(255, 90, 54, 0.50)'
        : 'rgba(255, 90, 54, 0.55)';
    const rangeFill = isImported ? 'rgba(56, 189, 248, 0.15)' : 'rgba(255, 90, 54, 0.15)';
    const rangeStroke = isImported ? 'rgba(129, 140, 248, 0.82)' : 'rgba(255, 138, 61, 0.82)';
    const unplayedLine = isLight ? 'rgba(71, 85, 105, 0.36)' : 'rgba(154, 163, 178, 0.36)';
    const unplayedFill = isLight ? 'rgba(71, 85, 105, 0.08)' : 'rgba(154, 163, 178, 0.07)';
    const axisColor = isLight ? 'rgba(15, 23, 42, 0.09)' : 'rgba(255, 255, 255, 0.06)';
    const playheadColor = isLight ? '#111418' : '#FFFFFF';
    const hoverLineColor = isLight ? 'rgba(15, 23, 42, 0.24)' : 'rgba(255, 255, 255, 0.24)';

    // Background guide grid / axis
    ctx.strokeStyle = axisColor;
    ctx.lineWidth = 1;
    if (styleMode === 'proq') {
      [0.3, 0.65].forEach((r) => {
        const gy = baseY - r * (height - 10);
        ctx.beginPath();
        ctx.moveTo(0, gy);
        ctx.lineTo(width, gy);
        ctx.stroke();
      });
    } else if (styleMode === 'dual') {
      ctx.beginPath();
      ctx.moveTo(0, baseY);
      ctx.lineTo(width, baseY);
      ctx.stroke();
    } else {
      ctx.beginPath();
      ctx.moveTo(0, mid);
      ctx.lineTo(width, mid);
      ctx.stroke();
    }

    if (highlightRange) {
      const hx = highlightRange.startRatio * width;
      const hw = Math.max(8, highlightRange.lengthRatio * width);
      ctx.fillStyle = rangeFill;
      ctx.fillRect(hx, 0, hw, height);
      ctx.strokeStyle = rangeStroke;
      ctx.lineWidth = 1.25;
      ctx.strokeRect(hx + 0.625, 0.625, hw - 1.25, height - 1.25);
    }

    const peaks = parsePeaks(peaksHex);
    if (peaks.length < 2) {
      ctx.fillStyle = isLight ? 'rgba(71, 85, 105, 0.7)' : 'rgba(154, 163, 178, 0.65)';
      ctx.font = '10px ui-monospace, SFMono-Regular, Menlo, monospace';
      ctx.textAlign = 'center';
      ctx.fillText('No waveform data', width / 2, mid - 5);
      return;
    }

    const n = peaks.length;
    const clampedProgress = Math.max(0, Math.min(1, progress));
    const px = clampedProgress * width;

    const lineGrad = ctx.createLinearGradient(0, 0, width, 0);
    lineGrad.addColorStop(0, primary);
    lineGrad.addColorStop(1, primaryAlt);

    const drawClipped = (
      drawUnplayed: () => void,
      drawHighlighted: () => void,
      drawPlayed: () => void,
    ) => {
      ctx.save();
      ctx.beginPath();
      ctx.rect(px, 0, Math.max(0, width - px), height);
      ctx.clip();
      drawUnplayed();
      ctx.restore();

      if (highlightRange) {
        const hx = highlightRange.startRatio * width;
        const hw = Math.max(8, highlightRange.lengthRatio * width);
        ctx.save();
        ctx.beginPath();
        ctx.rect(hx, 0, hw, height);
        ctx.clip();
        drawHighlighted();
        ctx.restore();
      }

      if (px > 0) {
        ctx.save();
        ctx.beginPath();
        ctx.rect(0, 0, px, height);
        ctx.clip();
        drawPlayed();
        ctx.restore();
      }
    };

    if (styleMode === 'proq') {
      const pts: Point[] = peaks.map((v, i) => ({
        x: (i / (n - 1)) * width,
        y: baseY - v * (height - 10),
      }));
      const renderProq = (mode: 'unplayed' | 'highlight' | 'played') => {
        traceSmoothPath(ctx, pts);
        ctx.lineTo(width, baseY);
        ctx.lineTo(0, baseY);
        ctx.closePath();
        if (mode === 'played') {
          const g = ctx.createLinearGradient(0, 4, 0, baseY);
          g.addColorStop(0, proqFillTop);
          g.addColorStop(1, proqFillBot);
          ctx.fillStyle = g;
        } else if (mode === 'highlight') {
          ctx.fillStyle = coreFill;
        } else {
          ctx.fillStyle = unplayedFill;
        }
        ctx.fill();

        traceSmoothPath(ctx, pts);
        ctx.strokeStyle =
          mode === 'played' ? lineGrad : mode === 'highlight' ? rangeStroke : unplayedLine;
        ctx.lineWidth = mode === 'played' ? 1.8 : mode === 'highlight' ? 1.5 : 1.25;
        if (mode === 'played') {
          ctx.shadowColor = primary;
          ctx.shadowBlur = 6;
        }
        ctx.stroke();
        ctx.shadowBlur = 0;
      };
      drawClipped(
        () => renderProq('unplayed'),
        () => renderProq('highlight'),
        () => renderProq('played'),
      );
    } else if (styleMode === 'osc') {
      const pts: Point[] = peaks.map((v, i) => {
        const sign = i % 2 === 0 ? -1 : 1;
        return { x: (i / (n - 1)) * width, y: mid + sign * v * (mid - 4) };
      });
      const renderOsc = (mode: 'unplayed' | 'highlight' | 'played') => {
        traceSmoothPath(ctx, pts);
        ctx.strokeStyle =
          mode === 'played' ? lineGrad : mode === 'highlight' ? rangeStroke : unplayedLine;
        ctx.lineWidth = mode === 'played' ? 1.55 : mode === 'highlight' ? 1.35 : 1.1;
        if (mode === 'played') {
          ctx.shadowColor = primary;
          ctx.shadowBlur = 5;
        }
        ctx.stroke();
        ctx.shadowBlur = 0;
      };
      drawClipped(
        () => renderOsc('unplayed'),
        () => renderOsc('highlight'),
        () => renderOsc('played'),
      );
    } else if (styleMode === 'dual') {
      const detail = deriveDetailPeaks(peaks);
      const mainPts: Point[] = peaks.map((v, i) => ({
        x: (i / (n - 1)) * width,
        y: baseY - v * (height - 10),
      }));
      const secPts: Point[] = detail.map((v, i) => ({
        x: (i / (n - 1)) * width,
        y: baseY - v * (height - 13),
      }));
      const renderDual = (mode: 'unplayed' | 'highlight' | 'played') => {
        traceSmoothPath(ctx, secPts);
        ctx.strokeStyle =
          mode === 'played' ? secondaryLine : mode === 'highlight' ? bottomLine : unplayedLine;
        ctx.lineWidth = mode === 'played' ? 1.25 : 0.9;
        ctx.globalAlpha = mode === 'played' ? 0.85 : 0.55;
        ctx.stroke();
        ctx.globalAlpha = 1;

        traceSmoothPath(ctx, mainPts);
        ctx.strokeStyle =
          mode === 'played' ? lineGrad : mode === 'highlight' ? rangeStroke : unplayedLine;
        ctx.lineWidth = mode === 'played' ? 1.75 : mode === 'highlight' ? 1.45 : 1.15;
        if (mode === 'played') {
          ctx.shadowColor = primary;
          ctx.shadowBlur = 5;
        }
        ctx.stroke();
        ctx.shadowBlur = 0;
      };
      drawClipped(
        () => renderDual('unplayed'),
        () => renderDual('highlight'),
        () => renderDual('played'),
      );
    } else if (styleMode === 'hairline') {
      const topPts: Point[] = [];
      for (let i = 0; i < n; i++) {
        const x = (i / (n - 1)) * width;
        const amp = peaks[i] * (mid - 4);
        topPts.push({ x, y: mid - amp });
        const inRange =
          highlightRange &&
          i / (n - 1) >= highlightRange.startRatio &&
          i / (n - 1) <= highlightRange.startRatio + highlightRange.lengthRatio;
        const played = x <= px;
        ctx.strokeStyle = played ? needlePlayed : inRange ? bottomLine : unplayedLine;
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(x, mid - amp);
        ctx.lineTo(x, mid + amp * 0.7);
        ctx.stroke();
      }
      drawClipped(
        () => {
          traceSmoothPath(ctx, topPts);
          ctx.strokeStyle = unplayedLine;
          ctx.lineWidth = 1.05;
          ctx.stroke();
        },
        () => {
          traceSmoothPath(ctx, topPts);
          ctx.strokeStyle = rangeStroke;
          ctx.lineWidth = 1.35;
          ctx.stroke();
        },
        () => {
          traceSmoothPath(ctx, topPts);
          ctx.strokeStyle = lineGrad;
          ctx.lineWidth = 1.6;
          ctx.shadowColor = primary;
          ctx.shadowBlur = 4;
          ctx.stroke();
          ctx.shadowBlur = 0;
        },
      );
    } else {
      // Style B · EQ Ribbon (default)
      const topPts: Point[] = peaks.map((v, i) => ({
        x: (i / (n - 1)) * width,
        y: mid - v * (mid - 4),
      }));
      const botPts: Point[] = peaks.map((v, i) => ({
        x: (i / (n - 1)) * width,
        y: mid + v * (mid - 4) * 0.72,
      }));
      const renderRibbon = (mode: 'unplayed' | 'highlight' | 'played') => {
        traceRibbonPolygon(ctx, topPts, botPts);
        ctx.fillStyle = mode === 'unplayed' ? unplayedFill : coreFill;
        ctx.fill();

        traceSmoothPath(ctx, topPts);
        ctx.strokeStyle =
          mode === 'played' ? lineGrad : mode === 'highlight' ? rangeStroke : unplayedLine;
        ctx.lineWidth = mode === 'played' ? 1.7 : mode === 'highlight' ? 1.5 : 1.15;
        if (mode === 'played') {
          ctx.shadowColor = primary;
          ctx.shadowBlur = 5;
        }
        ctx.stroke();
        ctx.shadowBlur = 0;

        traceSmoothPath(ctx, botPts);
        ctx.strokeStyle = mode === 'unplayed' ? unplayedLine : bottomLine;
        ctx.lineWidth = mode === 'played' ? 1.0 : 0.95;
        ctx.stroke();
      };
      drawClipped(
        () => renderRibbon('unplayed'),
        () => renderRibbon('highlight'),
        () => renderRibbon('played'),
      );
    }

    // Hover scrub hairline
    if (onSeek && hoverRatio !== null) {
      const hx = hoverRatio * width;
      ctx.strokeStyle = hoverLineColor;
      ctx.lineWidth = 1;
      ctx.setLineDash([2, 2]);
      ctx.beginPath();
      ctx.moveTo(hx, 2);
      ctx.lineTo(hx, height - 2);
      ctx.stroke();
      ctx.setLineDash([]);
    }

    // Playhead needle + curve dot
    if (clampedProgress > 0 && clampedProgress <= 1) {
      ctx.strokeStyle = playheadColor;
      ctx.lineWidth = 1.25;
      ctx.beginPath();
      ctx.moveTo(px, 2);
      ctx.lineTo(px, height - 2);
      ctx.stroke();

      const fIdx = clampedProgress * (n - 1);
      const i0 = Math.floor(fIdx);
      const i1 = Math.min(n - 1, i0 + 1);
      const frac = fIdx - i0;
      const interpAmp = peaks[i0] * (1 - frac) + peaks[i1] * frac;
      const dotY =
        styleMode === 'proq' || styleMode === 'dual'
          ? baseY - interpAmp * (height - 10)
          : styleMode === 'osc'
            ? mid + (Math.round(fIdx) % 2 === 0 ? -1 : 1) * interpAmp * (mid - 4)
            : mid - interpAmp * (mid - 4);

      ctx.fillStyle = primary;
      ctx.beginPath();
      ctx.arc(px, dotY, 3, 0, Math.PI * 2);
      ctx.fill();
      ctx.strokeStyle = playheadColor;
      ctx.lineWidth = 1;
      ctx.stroke();
    }
  }, [
    peaksHex,
    progress,
    height,
    highlightRange,
    accentColor,
    variant,
    styleMode,
    isLight,
    hoverRatio,
    widthPx,
    onSeek,
  ]);

  const ratioFromEvent = (e: React.MouseEvent<HTMLCanvasElement>): number | null => {
    const rect = e.currentTarget.getBoundingClientRect();
    if (rect.width <= 0) return null;
    return Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
  };

  const handleClick = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!onSeek) return;
    const ratio = ratioFromEvent(e);
    if (ratio !== null) onSeek(ratio);
  };

  const handleMouseMove = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (!onSeek) return;
    setHoverRatio(ratioFromEvent(e));
  };

  const handleMouseLeave = () => {
    if (hoverRatio !== null) setHoverRatio(null);
  };

  return (
    <canvas
      ref={canvasRef}
      style={{ height }}
      onClick={handleClick}
      onMouseMove={handleMouseMove}
      onMouseLeave={handleMouseLeave}
      className={`w-full block rounded ${onSeek ? 'cursor-pointer' : ''}`}
    />
  );
};
