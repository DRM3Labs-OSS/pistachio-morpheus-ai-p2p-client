export interface ApiKey {
  id: string;
  key: string;
  name: string;
  group_id: string | null;
  group_name: string | null;
  notes: string | null;
  role: string;
  created_at: string;
  last_used_at: string | null;
  revoked_at: string | null;
}

export interface Group {
  id: string;
  name: string;
  notes: string | null;
  created_at: string;
  key_count: number;
}
