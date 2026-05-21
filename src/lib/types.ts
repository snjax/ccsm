export type Project = {
  path: string;
  encoded_name: string;
  cwd: string | null;
  sessions: SessionMeta[];
};

export type SessionMeta = {
  id: string | null;
  file_path: string;
  title: string;
  cwd: string | null;
  started_at: string | null;
  updated_at: string | null;
  message_count: number;
};

export type SessionRender = {
  html: string;
  section_count: number;
  full: boolean;
};

export type SessionMatch = {
  session: SessionMeta;
  project_path: string;
  project_encoded_name: string;
  matched_field: 'project_name' | 'path' | 'content';
  snippet: string | null;
};
