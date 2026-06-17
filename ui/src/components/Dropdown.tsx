// Barrel re-export. Implementation lives in ./dropdown/* so each piece stays
// focused; external imports continue to resolve via "../components/Dropdown".
export type { DropdownOption } from "./dropdown/types";
export { Dropdown } from "./dropdown/Dropdown";
export { MultiSelect } from "./dropdown/MultiSelect";
