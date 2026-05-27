import { invoke } from '@tauri-apps/api/core';
import type { Session, SessionFile, CaptureResult, Turn } from './session';
import type { MatchCandidate, MappingEntry, ValidationResult } from './sanitizer';

// Session commands
export const createSession = (name: string) => invoke<Session>('create_session', { name });
export const deleteSession = (sessionId: string) => invoke<void>('delete_session', { sessionId });
export const listSessions = () => invoke<Session[]>('list_sessions');
export const getSession = (sessionId: string) => invoke<Session>('get_session', { sessionId });

// File commands
export const addFileToSession = (sessionId: string, filePath: string) =>
  invoke<SessionFile>('add_file_to_session', { sessionId, filePath });
export const removeFile = (fileId: string) => invoke<void>('remove_file', { fileId });
export const getSessionFiles = (sessionId: string) =>
  invoke<SessionFile[]>('get_session_files', { sessionId });
export const convertSessionFiles = (sessionId: string) =>
  invoke<void>('convert_session_files', { sessionId });

// Sanitizer commands
export const scanSensitiveInfo = (sessionId: string) =>
  invoke<MatchCandidate[]>('scan_sensitive_info', { sessionId });
export const validateMapping = (sessionId: string, entries: MappingEntry[]) =>
  invoke<ValidationResult>('validate_mapping', { sessionId, entries });
export interface MaskingResult {
  text: string;
  output_dir: string;
  files: string[];
}
export const applyMasking = (sessionId: string) =>
  invoke<MaskingResult>('apply_masking', { sessionId });

// Masked file review commands
export interface MaskedFileInfo {
  file_id: string;
  original_name: string;
  masked_name: string;
  masked_path: string;
  original_path: string;
}
export const getMaskedFiles = (sessionId: string) =>
  invoke<MaskedFileInfo[]>('get_masked_files', { sessionId });
export const readMaskedFile = (path: string) =>
  invoke<string>('read_masked_file', { path });
export const addSensitiveWord = (sessionId: string, text: string, category: string) =>
  invoke<MaskingResult>('add_sensitive_word', { sessionId, text, category });
export const removePlaceholder = (sessionId: string, placeholder: string) =>
  invoke<MaskingResult>('remove_placeholder', { sessionId, placeholder });

// Capture result commands
export const saveCaptureResults = (sessionId: string, turns: Turn[]) =>
  invoke<void>('save_capture_results', { sessionId, turns });
export const getCaptureResults = (sessionId: string) =>
  invoke<CaptureResult[]>('get_capture_results', { sessionId });
export const updateTurnSelection = (turnId: string, selected: boolean) =>
  invoke<void>('update_turn_selection', { turnId, selected });
export const generateFinalOutput = (sessionId: string, masked: boolean) =>
  invoke<string>('generate_final_output', { sessionId, masked });
export const reverseMasking = (sessionId: string) =>
  invoke<string>('reverse_masking', { sessionId });

// Import & Restore commands
export interface RestoreResult {
  text: string;
  mapping_count: number;
}
export const restoreReport = (sessionId: string, text: string) =>
  invoke<RestoreResult>('restore_report', { sessionId, text });
export const saveRestored = (sessionId: string, text: string) =>
  invoke<string>('save_restored', { sessionId, text });

// Model commands
export interface ModelStatus {
  available: boolean;
  model_dir: string;
  files: string[];
}

export const getModelStatus = () => invoke<ModelStatus>('get_model_status');
export const downloadModel = () => invoke<string>('download_model');

// Environment
export const resetEnvironment = () => invoke<void>('reset_environment');
export const openFile = (path: string) => invoke<void>('open_file', { path });
