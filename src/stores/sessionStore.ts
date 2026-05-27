import { create } from 'zustand';
import type { Session } from '../types/session';
import * as api from '../types/commands';

interface SessionStore {
  sessions: Session[];
  currentSessionId: string | null;
  loading: boolean;
  error: string | null;
  fetchSessions: () => Promise<void>;
  createSession: (name: string) => Promise<string>;
  deleteSession: (id: string) => Promise<void>;
  selectSession: (id: string | null) => void;
}

export const useSessionStore = create<SessionStore>((set, get) => ({
  sessions: [],
  currentSessionId: null,
  loading: false,
  error: null,

  fetchSessions: async () => {
    set({ loading: true, error: null });
    try {
      const sessions = await api.listSessions();
      set({ sessions, loading: false });
    } catch (err) {
      set({ error: String(err), loading: false });
    }
  },

  createSession: async (name: string) => {
    const session = await api.createSession(name);
    await get().fetchSessions();
    return session.id;
  },

  deleteSession: async (id: string) => {
    await api.deleteSession(id);
    const { currentSessionId, selectSession } = get();
    if (currentSessionId === id) {
      selectSession(null);
    }
    await get().fetchSessions();
  },

  selectSession: (id: string | null) => {
    set({ currentSessionId: id });
  },
}));
