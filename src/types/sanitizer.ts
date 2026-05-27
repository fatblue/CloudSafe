export interface MatchCandidate {
  start: number;
  end: number;
  original: string;
  category: string;
  confidence: number;
  source: string;
  replacement_prefix: string;
}

export interface MappingEntry {
  id: string;
  session_id: string;
  original: string;
  placeholder: string;
  category: string;
  confidence: number;
  source: string;
  user_modified: boolean;
}

export interface ValidationResult {
  valid: boolean;
  conflicts: Array<{
    placeholder: string;
    existing_original: string;
    new_original: string;
  }>;
}

export interface ScanResult {
  candidates: MatchCandidate[];
  mapper: Record<string, string>;
}
