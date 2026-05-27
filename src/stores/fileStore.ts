import { create } from 'zustand';
import type { SessionFile } from '../types/session';
import * as api from '../types/commands';

interface FileStore {
  buffer: string[];
  sessionFiles: SessionFile[];
  loading: boolean;
  error: string | null;

  addToBuffer: (paths: string[]) => void;
  removeFromBuffer: (path: string) => void;
  clearBuffer: () => void;

  addFilesToSession: (sessionId: string, filePaths: string[]) => Promise<void>;
  fetchSessionFiles: (sessionId: string) => Promise<void>;
  removeFile: (fileId: string) => Promise<void>;
  convertFiles: (sessionId: string) => Promise<void>;
  reset: () => void;
}

export const useFileStore = create<FileStore>((set, get) => ({
  buffer: [],
  sessionFiles: [],
  loading: false,
  error: null,

  addToBuffer: (paths: string[]) => {
    set((state) => ({
      buffer: [...new Set([...state.buffer, ...paths])],
    }));
  },

  removeFromBuffer: (path: string) => {
    set((state) => ({
      buffer: state.buffer.filter((p) => p !== path),
    }));
  },

  clearBuffer: () => set({ buffer: [] }),

  addFilesToSession: async (sessionId, filePaths) => {
    set({ loading: true, error: null });
    try {
      for (const path of filePaths) {
        await api.addFileToSession(sessionId, path);
      }
      set({ buffer: [], loading: false });
      await get().fetchSessionFiles(sessionId);
    } catch (err) {
      set({ error: String(err), loading: false });
    }
  },

  fetchSessionFiles: async (sessionId: string) => {
    set({ loading: true, error: null });
    try {
      const files = await api.getSessionFiles(sessionId);
      set({ sessionFiles: files, loading: false });
    } catch (err) {
      set({ error: String(err), loading: false });
    }
  },

  removeFile: async (fileId: string) => {
    set({ loading: true, error: null });
    try {
      await api.removeFile(fileId);
      set((state) => ({
        sessionFiles: state.sessionFiles.filter((f) => f.id !== fileId),
        loading: false,
      }));
    } catch (err) {
      set({ error: String(err), loading: false });
    }
  },

  convertFiles: async (sessionId: string) => {
    set({ loading: true, error: null });
    try {
      await api.convertSessionFiles(sessionId);
      await get().fetchSessionFiles(sessionId);
      set({ loading: false });
    } catch (err) {
      set({ error: String(err), loading: false });
    }
  },

  reset: () => set({ buffer: [], sessionFiles: [], loading: false, error: null }),
}));
