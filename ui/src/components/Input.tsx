interface InputProps extends React.InputHTMLAttributes<HTMLInputElement> {
  label?: string;
  error?: string;
  helperText?: string;
}

export function Input({
  label,
  error,
  helperText,
  className = "",
  ...props
}: InputProps) {
  return (
    <div className="space-y-1.5">
      {label && (
        <label className="block text-sm font-medium text-stone-300">
          {label}
        </label>
      )}
      <input
        className={`w-full px-3 py-2 bg-stone-800/90 border rounded-md text-white text-sm placeholder-stone-500 transition-all duration-150 focus:outline-none focus:border-green-500/60 focus:ring-2 focus:ring-green-500/20 ${
          error ? "border-red-500" : "border-stone-700/80"
        } ${className}`}
        {...props}
      />
      {helperText && !error && (
        <p className="text-xs text-stone-400">{helperText}</p>
      )}
      {error && <p className="text-xs text-red-400">{error}</p>}
    </div>
  );
}

import { StyledSelect } from "./StyledSelect";

interface SelectProps {
  label?: string;
  error?: string;
  options: Array<{ value: string; label: string }>;
  value?: string;
  onChange?: (value: string) => void;
  className?: string;
  disabled?: boolean;
}

export function Select({
  label,
  error,
  options,
  value = "",
  onChange,
  className = "",
  disabled,
}: SelectProps) {
  return (
    <div className="space-y-1.5">
      {label && (
        <label className="block text-sm font-medium text-stone-300">
          {label}
        </label>
      )}
      <StyledSelect
        value={value}
        onChange={onChange ?? (() => {})}
        options={options}
        className={className}
        disabled={disabled}
      />
      {error && <p className="text-xs text-red-400">{error}</p>}
    </div>
  );
}

interface TextareaProps extends React.TextareaHTMLAttributes<HTMLTextAreaElement> {
  label?: string;
  error?: string;
}

export function Textarea({
  label,
  error,
  className = "",
  ...props
}: TextareaProps) {
  return (
    <div className="space-y-1.5">
      {label && (
        <label className="block text-sm font-medium text-stone-300">
          {label}
        </label>
      )}
      <textarea
        className={`w-full px-3 py-2 bg-stone-800/90 border rounded-md text-white text-sm placeholder-stone-500 transition-all duration-150 focus:outline-none focus:border-green-500/60 focus:ring-2 focus:ring-green-500/20 resize-none ${
          error ? "border-red-500" : "border-stone-700/80"
        } ${className}`}
        {...props}
      />
      {error && <p className="text-xs text-red-400">{error}</p>}
    </div>
  );
}
