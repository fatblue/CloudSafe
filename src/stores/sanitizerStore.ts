import { create } from 'zustand';
import type { MatchCandidate, MappingEntry } from '../types/sanitizer';
import type { MaskingResult } from '../types/commands';
import * as api from '../types/commands';

interface SanitizerStore {
  candidates: MatchCandidate[];
  mapping: Record<string, MappingEntry>;
  maskedText: string | null;
  maskedOutputDir: string | null;
  maskedFiles: string[];
  hasExistingMask: boolean;
  scanning: boolean;
  applying: boolean;
  error: string | null;

  scan: (sessionId: string) => Promise<void>;
  updatePlaceholder: (original: string, newPlaceholder: string) => void;
  applyMasking: (sessionId: string) => Promise<string | null>;
  checkExistingMask: (sessionId: string) => Promise<void>;
  reset: () => void;
}

export const useSanitizerStore = create<SanitizerStore>((set) => ({
  candidates: [],
  mapping: {},
  maskedText: null,
  maskedOutputDir: null,
  maskedFiles: [],
  hasExistingMask: false,
  scanning: false,
  applying: false,
  error: null,

  scan: async (sessionId: string) => {
    set({ scanning: true, error: null, candidates: [], mapping: {} });
    try {
      const candidates = await api.scanSensitiveInfo(sessionId);
      const mapping: Record<string, MappingEntry> = {};
      for (let i = 0; i < candidates.length; i++) {
        const c = candidates[i];
        mapping[c.original] = {
          id: '',
          session_id: sessionId,
          original: c.original,
          placeholder: `[${c.replacement_prefix}_${i + 1}]`,
          category: c.category,
          confidence: c.confidence,
          source: c.source,
          user_modified: false,
        };
      }
      set({ candidates, mapping, scanning: false });
    } catch (err) {
      set({ error: String(err), scanning: false });
    }
  },

  updatePlaceholder: (original: string, newPlaceholder: string) => {
    set((state) => {
      const entry = state.mapping[original];
      if (!entry) return state;
      return {
        mapping: {
          ...state.mapping,
          [original]: { ...entry, placeholder: newPlaceholder, user_modified: true },
        },
      };
    });
  },

  applyMasking: async (sessionId: string) => {
    set({ applying: true, error: null });
    try {
      const result: MaskingResult = await api.applyMasking(sessionId);
      set({
        maskedText: result.text,
        maskedOutputDir: result.output_dir,
        maskedFiles: result.files,
        applying: false,
      });
      return result.text;
    } catch (err) {
      set({ error: String(err), applying: false });
      return null;
    }
  },

  checkExistingMask: async (sessionId: string) => {
    try {
      const files = await api.getMaskedFiles(sessionId);
      set({ hasExistingMask: files.length > 0 });
    } catch {
      set({ hasExistingMask: false });
    }
  },

  reset: () => {
    set({
      candidates: [],
      mapping: {},
      maskedText: null,
      maskedOutputDir: null,
      maskedFiles: [],
      hasExistingMask: false,
      scanning: false,
      applying: false,
      error: null,
    });
  },
}));
