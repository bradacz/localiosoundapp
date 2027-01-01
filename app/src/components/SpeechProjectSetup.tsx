import { useState } from 'react';
import type { SpeechProjectDetail } from '../types';

const languages = [
  ['cs', 'Čeština'], ['en', 'English'], ['de', 'Deutsch'], ['es', 'Español'],
  ['fr', 'Français'], ['pl', 'Polski'], ['sk', 'Slovenčina'],
];

export function useSpeechProjectSetup(cs: boolean, detail: SpeechProjectDetail | null) {
  const [source, setSource] = useState(cs ? 'cs' : 'en');
  const [target, setTarget] = useState(cs ? 'cs' : 'en');
  const [pending, setPending] = useState<{ id: string; version: string; confirm: (yes: boolean) => void } | null>(null);
  const languageFields = (
    <div className="grid grid-cols-2 gap-3 text-left text-xs text-[#9AA3B2]">
      {[
        { label: cs ? 'Zdrojový jazyk' : 'Source language', value: source, set: setSource },
        { label: cs ? 'Cílový jazyk' : 'Target language', value: target, set: setTarget },
      ].map(({ label, value, set }) => (
        <label key={label}>
          {label}
          <select className="mt-1 w-full rounded-lg bg-[#090A0D] border border-white/10 p-2 text-white"
            value={value} onChange={(e) => set(e.target.value)}>
            {languages.map(([code, name]) => <option key={code} value={code}>{name}</option>)}
          </select>
        </label>
      ))}
      <p className="col-span-2">{cs
        ? 'Pro cílový jazyk vyberte podporovaný hlas a model. Text se automaticky nepřekládá.'
        : 'Choose a compatible voice and model for the target language. Text is not translated automatically.'}</p>
    </div>
  );

  const replaceVersion = detail && (detail.chapters.length || detail.segments.length) ? detail.project.updated_at : null;
  const confirmReplacement = async () => {
    if (!detail || !replaceVersion) return true;
    return new Promise<boolean>((confirm) => {
      setPending({ id: detail.project.id, version: detail.project.updated_at, confirm });
    });
  };
  const close = (yes: boolean) => {
    pending?.confirm(yes);
    setPending(null);
  };
  const replacementDialog = pending && detail && pending.id === detail.project.id && (
    <div className="fixed inset-0 z-[60] bg-black/70 flex items-center justify-center p-4" onClick={() => close(false)}>
      <div role="alertdialog" aria-modal="true" aria-labelledby="replace-speech-title"
        className="w-full max-w-md rounded-xl border border-white/15 bg-[#111318] text-white text-sm p-5 space-y-4"
        onClick={(e) => e.stopPropagation()} onKeyDown={(e) => { if (e.key === 'Escape') close(false); }}>
        <h3 id="replace-speech-title" className="font-semibold">
          {cs ? 'Nahradit obsah projektu' : 'Replace project contents'} „{detail.project.title}“?
        </h3>
        <p className="text-[#D1D6E0]">{cs
          ? 'Přijdete o stávající texty, přiřazení hlasů a historii nahrávek. Chcete-li je zachovat, zrušte akci a založte nový projekt.'
          : 'Existing text, voice assignments and take history will be removed. To keep them, cancel and create a new project.'}</p>
        <div className="flex justify-end gap-3">
          <button type="button" autoFocus onClick={() => close(false)}>{cs ? 'Zrušit' : 'Cancel'}</button>
          <button type="button" disabled={pending.version !== detail.project.updated_at}
            className="px-3 py-2 rounded-lg bg-rose-600 disabled:opacity-40" onClick={() => close(true)}>
            {cs ? 'Nahradit obsah' : 'Replace contents'}
          </button>
        </div>
      </div>
    </div>
  );
  return { source, target, languageFields, confirmReplacement, replaceVersion, replacementDialog };
}
