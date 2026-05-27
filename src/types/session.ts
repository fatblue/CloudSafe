export interface Session {
  id: string;
  name: string;
  created_at: string;
  updated_at: string;
}

export interface SessionFile {
  id: string;
  session_id: string;
  source_path: string;
  original_path: string;
  original_hash: string;
  markdown_path: string | null;
  markdown_hash: string | null;
  conversion_status: 'Pending' | 'Converting' | 'Done' | 'Error';
  created_at: string;
}

export interface Turn {
  turn_index: number;
  user_message: string;
  ai_message: string;
}

export interface CaptureResult extends Turn {
  id: string;
  session_id: string;
  selected: boolean;
  created_at: string;
}
