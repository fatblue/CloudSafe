import { create } from 'zustand';
import type { CaptureResult, Turn } from '../types/session';
import * as api from '../types/commands';

interface ResultStore {
  turns: CaptureResult[];
  finalMaskedText: string | null;
  finalUnmaskedText: string | null;
  loading: boolean;
  error: string | null;

  saveCaptureResults: (sessionId: string, turns: Turn[]) => Promise<void>;
  fetchResults: (sessionId: string) => Promise<void>;
  toggleTurnSelection: (turnId: string) => Promise<void>;
  selectAll: (sessionId: string, turns: CaptureResult[]) => Promise<void>;
  deselectAll: (sessionId: string, turns: CaptureResult[]) => Promise<void>;
  generateFinal: (sessionId: string, masked: boolean) => Promise<string | null>;
  reverseMask: (sessionId: string) => Promise<string | null>;
  reset: () => void;
}

export const useResultStore = create<ResultStore>((set, get) => ({
  turns: [],
  finalMaskedText: null,
  finalUnmaskedText: null,
  loading: false,
  error: null,

  saveCaptureResults: async (sessionId: string, turns: Turn[]) => {
    set({ loading: true, error: null });
    try {
      await api.saveCaptureResults(sessionId, turns);
      await get().fetchResults(sessionId);
      set({ loading: false });
    } catch (err) {
      set({ error: String(err), loading: false });
    }
  },

  fetchResults: async (sessionId: string) => {
    set({ loading: true, error: null });
    try {
      const turns = await api.getCaptureResults(sessionId);
      set({ turns, loading: false });
    } catch (err) {
      set({ error: String(err), loading: false });
    }
  },

  toggleTurnSelection: async (turnId: string) => {
    const turn = get().turns.find((t) => t.id === turnId);
    if (!turn) return;
    const newSelected = !turn.selected;
    set((state) => ({
      turns: state.turns.map((t) =>
        t.id === turnId ? { ...t, selected: newSelected } : t,
      ),
    }));
    try {
      await api.updateTurnSelection(turnId, newSelected);
    } catch (err) {
      set({ error: String(err) });
    }
  },

  selectAll: async (_sessionId: string, turns: CaptureResult[]) => {
    set((state) => ({
      turns: state.turns.map((t) => ({ ...t, selected: true })),
    }));
    for (const t of turns) {
      await api.updateTurnSelection(t.id, true).catch(() => {});
    }
  },

  deselectAll: async (_sessionId: string, turns: CaptureResult[]) => {
    set((state) => ({
      turns: state.turns.map((t) => ({ ...t, selected: false })),
    }));
    for (const t of turns) {
      await api.updateTurnSelection(t.id, false).catch(() => {});
    }
  },

  generateFinal: async (sessionId: string, masked: boolean) => {
    set({ loading: true, error: null });
    try {
      const text = await api.generateFinalOutput(sessionId, masked);
      set((state) => ({
        finalMaskedText: masked ? text : state.finalMaskedText,
        loading: false,
      }));
      return text;
    } catch (err) {
      set({ error: String(err), loading: false });
      return null;
    }
  },

  reverseMask: async (sessionId: string) => {
    set({ loading: true, error: null });
    try {
      const text = await api.reverseMasking(sessionId);
      set({ finalUnmaskedText: text, loading: false });
      return text;
    } catch (err) {
      set({ error: String(err), loading: false });
      return null;
    }
  },

  reset: () => {
    set({
      turns: [],
      finalMaskedText: null,
      finalUnmaskedText: null,
      loading: false,
      error: null,
    });
  },
}));
