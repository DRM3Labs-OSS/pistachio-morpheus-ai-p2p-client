export interface DropdownOption {
  value: string;
  label: string;
  icon?: React.ReactNode;
  description?: string;
  badge?: string | number; // Small badge shown at end of option (e.g., stake count)
}
