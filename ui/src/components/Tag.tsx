import { type ReactNode } from "react";

type TagVariant = "solid" | "outline" | "accent" | "ghost";
type TagSize = "sm" | "md";
type DotStatus = "healthy" | "warning" | "error" | "neutral";

interface TagProps {
  variant?: TagVariant;
  size?: TagSize;
  children: ReactNode;
  className?: string;
  title?: string;
}

const variantStyles: Record<TagVariant, string> = {
  solid: "bg-stone-700/80 text-stone-300 border-stone-600",
  outline: "bg-transparent text-stone-400 border-stone-600",
  accent: "bg-violet-900/50 text-violet-300 border-violet-700/50",
  ghost: "bg-transparent text-stone-500 border-transparent",
};

const sizeStyles: Record<TagSize, string> = {
  sm: "px-1.5 py-0.5 text-xs",
  md: "px-2.5 py-1 text-xs",
};

export function Tag({
  variant = "solid",
  size = "md",
  children,
  className = "",
  title,
}: TagProps) {
  return (
    <span
      className={`inline-flex items-center font-medium rounded border ${variantStyles[variant]} ${sizeStyles[size]} ${className}`}
      title={title}
    >
      {children}
    </span>
  );
}

// StatusDot - small, understated status indicator
interface StatusDotProps {
  status: DotStatus;
  size?: "sm" | "md";
  pulse?: boolean;
  className?: string;
}

const dotColors: Record<DotStatus, string> = {
  healthy: "bg-emerald-500",
  warning: "bg-amber-500",
  error: "bg-red-500",
  neutral: "bg-stone-500",
};

const dotSizes: Record<"sm" | "md", string> = {
  sm: "w-1.5 h-1.5",
  md: "w-2 h-2",
};

export function StatusDot({
  status,
  size = "md",
  pulse = false,
  className = "",
}: StatusDotProps) {
  return (
    <span
      className={`inline-block rounded-full ${dotColors[status]} ${dotSizes[size]} ${pulse ? "animate-pulse" : ""} ${className}`}
    />
  );
}

// StatusLabel - dot with text label
interface StatusLabelProps {
  status: DotStatus;
  label?: string;
  size?: "sm" | "md";
}

const defaultLabels: Record<DotStatus, string> = {
  healthy: "Healthy",
  warning: "Warning",
  error: "Error",
  neutral: "Unknown",
};

export function StatusLabel({ status, label, size = "md" }: StatusLabelProps) {
  return (
    <span className="inline-flex items-center gap-1.5">
      <StatusDot status={status} size={size} />
      <span className="text-stone-400 text-xs">
        {label ?? defaultLabels[status]}
      </span>
    </span>
  );
}
